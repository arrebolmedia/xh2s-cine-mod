#!/usr/bin/env python3
"""decode_raf.py -- decodes a Fujifilm X-Trans RAF to a raw-mosaic buffer that
the Rust harness develops (modo FIDELIDAD, camino 1: mosaico CRUDO real).

NO cocina la imagen: entrega el MOSAICO X-Trans de 14 bits tal cual
(`raw.raw_image_visible`), más los metadatos que el harness necesita para
construir su propia tabla de niveles lineales (black/white/WB) y alinear la
fase del CFA. El demosaico y el "revelado" los hace el emulador en Rust.

Uso:
    python3 -I decode_raf.py <entrada.raf> <salida.rafmosaic>

Formato de <salida.rafmosaic> (todo little-endian):
    offset  tipo      campo
    0       4 bytes   magic  b"RAFM"
    4       u32       version (=2)
    8       u32       width   (muestras por línea, múltiplo de 6)
    12      u32       height  (líneas, múltiplo de 6)
    16      u32       phase_y (fase del tile X-Trans de la muestra (0,0))
    20      u32       phase_x
    24      u32       black   (nivel de negro, uniforme por canal)
    28      u32       white   (nivel de blanco / saturación)
    32      f32       wb_r    (multiplicador WB rojo, verde=1)
    36      f32       wb_g    (=1.0)
    40      f32       wb_b    (multiplicador WB azul)
    44      f32       suggested_ev (auto-exposición sugerida; el harness puede
                                     sobreescribir con --ev)
    48      u32       flip    (orientación dcraw/libraw: 0,3,5,6 — el harness la
                               aplica al RGB revelado, no al mosaico)
    52..    u16[]     width*height muestras del mosaico, fila por fila, LE.

Ejecuta este script con `python3 -I` (dato no confiable aislado).
"""
import sys
import numpy as np
import rawpy

# Emulator XTRANS constant, mirrored from crates/emulator-imaging/src/xtrans.rs
# (0=R, 1=G, 2=B). Only used to DETECT the CFA phase; the develop uses the
# Rust-side copy of this same constant via xtrans::Cfa::XTrans.
XTRANS = np.array([
    [0, 2, 1, 2, 0, 1],
    [1, 1, 0, 1, 1, 2],
    [1, 1, 2, 1, 1, 0],
    [2, 0, 1, 0, 2, 1],
    [1, 1, 2, 1, 1, 0],
    [1, 1, 0, 1, 1, 2],
], dtype=np.uint8)


def detect_phase(raw_colors):
    """(phase_y, phase_x) so that XTRANS[(y+py)%6][(x+px)%6] == raw_colors[y][x].

    Maps libraw's 2nd green (index 3) onto green (1); the emulator has one green.
    """
    rc = np.where(raw_colors == 3, 1, raw_colors).astype(np.uint8)
    tile = rc[:6, :6]
    best = None
    for py in range(6):
        for px in range(6):
            emu = np.array(
                [[XTRANS[(y + py) % 6][(x + px) % 6] for x in range(6)] for y in range(6)],
                dtype=np.uint8,
            )
            if np.array_equal(emu, tile):
                # Confirm over the whole frame, not just the first tile.
                H, W = rc.shape
                ys, xs = np.meshgrid(np.arange(H), np.arange(W), indexing="ij")
                if (XTRANS[(ys + py) % 6, (xs + px) % 6] == rc).all():
                    best = (py, px)
                    break
        if best:
            break
    return best


def main():
    if len(sys.argv) != 3:
        sys.exit(f"uso: python3 -I {sys.argv[0]} <entrada.raf> <salida.rafmosaic>")
    in_path, out_path = sys.argv[1], sys.argv[2]

    with rawpy.imread(in_path) as raw:
        # Copias forzadas: rawpy libera los buffers al cerrar el `with`, y una
        # vista (np.asarray) quedaría colgando -> use-after-free / segfault.
        pattern = np.array(raw.raw_pattern, copy=True)
        if pattern.shape != (6, 6):
            sys.exit(f"raw_pattern {pattern.shape} no es X-Trans 6x6 -- aborto")
        mosaic = np.array(raw.raw_image_visible, dtype=np.uint16, copy=True)
        colors = np.array(raw.raw_colors_visible, copy=True)
        black_per_ch = list(raw.black_level_per_channel)
        white = int(raw.white_level)
        cam_wb = list(raw.camera_whitebalance)  # [R, G, B, G2]
        flip = int(raw.sizes.flip)

    phase = detect_phase(colors)
    if phase is None:
        sys.exit("no se encontró una fase que alinee el CFA del RAF con XTRANS "
                 "del emulador -- este RAF usa otra orientación X-Trans; usa el "
                 "camino 2 (fallback de RGB lineal re-mosaicado)")
    phase_y, phase_x = phase

    # El negro es uniforme en este cuerpo (todos 1024); tomo el máximo por si
    # variara, para no dejar pedestal negativo.
    black = int(max(black_per_ch))

    # WB as-shot con verde de referencia. cam_wb = [R, G, B, G2].
    g = float(cam_wb[1]) if cam_wb[1] else 1.0
    wb_r = float(cam_wb[0]) / g
    wb_g = 1.0
    wb_b = float(cam_wb[2]) / g

    H, W = mosaic.shape
    # Recorta a múltiplo de 6 (tile X-Trans) desde (0,0): preserva la fase.
    W6, H6 = (W // 6) * 6, (H // 6) * 6
    mosaic = np.ascontiguousarray(mosaic[:H6, :W6])

    # Auto-exposición sugerida: lleva el percentil alto del verde (canal de
    # referencia, wb=1) a ~0.9 del rango lineal. Es solo una SUGERENCIA; el
    # harness Rust decide con --ev.
    gmask = np.where(colors[:H6, :W6] == 3, 1, colors[:H6, :W6]) == 1
    gvals = mosaic[gmask].astype(np.float64)
    gnorm = np.clip((gvals - black) / (white - black), 0.0, 1.0)
    p = float(np.percentile(gnorm, 99.8))
    suggested_ev = 1.0 if p <= 0 else min(max(0.9 / p, 1.0), 8.0)

    # Diagnóstico para el operador (va a stderr, no al buffer).
    print(f"[decode_raf] {W6}x{H6} phase=({phase_y},{phase_x}) black={black} "
          f"white={white} wb=({wb_r:.4f},{wb_g:.4f},{wb_b:.4f}) flip={flip}", file=sys.stderr)
    print(f"[decode_raf] green p99.8 norm={p:.4f} -> suggested_ev={suggested_ev:.3f}",
          file=sys.stderr)

    header = b"RAFM"
    header += np.array([2, W6, H6, phase_y, phase_x, black, white], dtype="<u4").tobytes()
    header += np.array([wb_r, wb_g, wb_b, suggested_ev], dtype="<f4").tobytes()
    header += np.array([flip], dtype="<u4").tobytes()

    with open(out_path, "wb") as f:
        f.write(header)
        f.write(mosaic.astype("<u2").tobytes())
    print(f"[decode_raf] escrito {out_path} ({48 + mosaic.size * 2} bytes)", file=sys.stderr)


if __name__ == "__main__":
    main()
