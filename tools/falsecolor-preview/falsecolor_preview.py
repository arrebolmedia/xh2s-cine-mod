# -*- coding: utf-8 -*-
"""
falsecolor_preview.py  --  Vista previa VISUAL del false color IRE (FRENTE 2).
Proyecto: X-H2S cine-mod. NO toca firmware; es diseno + preview con Pillow.

Uso:
    python3 -I falsecolor_preview.py                 # rampa + foto por defecto
    python3 -I falsecolor_preview.py --input foto.jpg
    python3 -I falsecolor_preview.py --smooth        # variante suave
    python3 -I falsecolor_preview.py --no-photo      # solo carta de prueba

Salidas (PNG) en ./out/ :
    01_testchart_original.png      carta de prueba (rampa+parches)
    02_testchart_falsecolor.png    carta con false color
    03_testchart_sidebyside.png    carta: original | false color
    04_palette_legend.png          leyenda de bandas IRE
    10_photo_original.png          foto real (si hay)
    11_photo_falsecolor.png        foto con false color
    12_photo_sidebyside.png        foto: original | false color

Nota -I: el modo aislado quita el directorio del script de sys.path, por eso se
reinyecta explicitamente abajo para poder importar ire_lut (fuente de la paleta).
"""
import os
import sys
import argparse

# -I quita el dir del script de sys.path; lo reinyectamos a proposito.
_HERE = os.path.dirname(os.path.abspath(__file__))
if _HERE not in sys.path:
    sys.path.insert(0, _HERE)

from PIL import Image, ImageDraw, ImageFont  # noqa: E402
import ire_lut  # noqa: E402

OUT_DIR = os.path.join(_HERE, "out")

# Foto por defecto: el default-scene del emulador openfugaku, si hay un checkout al lado.
# Se prueban rutas RELATIVAS (no se hardcodea ninguna ruta absoluta de maquina); si no
# existe ninguna, el script corre igual solo con la carta de prueba (ver --no-photo).
_SCENE_REL = "apps/web/src/engine/assets/default-scene.png"
DEFAULT_PHOTO = next(
    (p for p in (
        os.path.join(_HERE, "..", "..", "..", "fuji", "openfugaku-tools", _SCENE_REL),
        os.path.join(_HERE, "..", "..", "..", "openfugaku-tools", _SCENE_REL),
        os.path.join(_HERE, "..", "..", "..", "fujimod", _SCENE_REL),
    ) if os.path.exists(p)),
    None,
)

# Luma Rec.709 (coeficientes BT.709, lo normal en monitores de camara modernos).
LUMA_R, LUMA_G, LUMA_B = 0.2126, 0.7152, 0.0722


def _font(size):
    """Fuente TTF si existe, si no la bitmap por defecto de PIL."""
    for p in (
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ):
        if os.path.exists(p):
            try:
                return ImageFont.truetype(p, size)
            except Exception:
                pass
    return ImageFont.load_default()


def build_luma_lut8(lut1024):
    """
    Precalcula una tabla 0..255 (luma 8-bit) -> (R,G,B) muestreando la LUT de
    1024 entradas. Asi la aplicacion a imagenes de 8-bit es un simple lookup.
    """
    table = []
    for y8 in range(256):
        cv10 = int(round(y8 / 255.0 * 1023.0))
        table.append(lut1024[cv10])
    return table


def apply_falsecolor(img_rgb, luma_lut8):
    """Aplica false color: calcula luma 8-bit por pixel y la mapea a color."""
    img = img_rgb.convert("RGB")
    # Luma BT.709 por pixel (PIL 'L' usa Rec.601; aqui usamos 709 a mano).
    r, g, b = img.split()
    px_r = r.tobytes()
    px_g = g.tobytes()
    px_b = b.tobytes()
    n = len(px_r)
    out = bytearray(n * 3)
    # tabla luma: para cada combinacion seria caro; calculamos por pixel (claro y correcto).
    lut = luma_lut8
    for i in range(n):
        y = (px_r[i] * 2126 + px_g[i] * 7152 + px_b[i] * 722) // 10000
        if y > 255:
            y = 255
        cr, cg, cb = lut[y]
        j = i * 3
        out[j] = cr
        out[j + 1] = cg
        out[j + 2] = cb
    return Image.frombytes("RGB", img.size, bytes(out))


def make_testchart(width=1024, height=360):
    """
    Carta de prueba: rampa de luma 0->100 IRE (izq->der) arriba, y una fila de
    parches abajo: negro, 18% gris, gris 50%, blanco, y 3 tonos de piel.
    Devuelve (imagen_RGB, lista_de_etiquetas_para_leyenda_de_rampa).
    """
    img = Image.new("RGB", (width, height), (0, 0, 0))
    d = ImageDraw.Draw(img)
    ramp_h = int(height * 0.62)

    # --- Rampa horizontal de luma (gris neutro 0..255) ---
    for x in range(width):
        y8 = int(round(x / (width - 1) * 255))
        d.line([(x, 0), (x, ramp_h)], fill=(y8, y8, y8))

    # marcas IRE en la rampa
    f = _font(14)
    for ire in (0, 18, 38, 42, 52, 56, 70, 90, 95, 99, 100):
        x = int(round(ire / 100.0 * (width - 1)))
        d.line([(x, 0), (x, 10)], fill=(255, 0, 0))
        d.line([(x, ramp_h - 10), (x, ramp_h)], fill=(255, 0, 0))
        d.text((min(x + 2, width - 26), ramp_h - 16), str(ire), fill=(255, 64, 64), font=f)

    # --- Fila de parches ---
    # 18% gris en luz lineal ~ 46/255 en gamma 2.2; aqui usamos el valor
    # perceptual que un monitor marca como "18% gris" ~ IRE 40 -> ~102/255.
    # Damos ambos: parche IRE40 (lo que el false color debe pintar verde) y 18%-lineal.
    patches = [
        ("negro",        (  0,   0,   0)),
        ("18% (IRE40)",  (102, 102, 102)),
        ("18% lineal",   ( 46,  46,  46)),
        ("gris 50%",     (128, 128, 128)),
        ("blanco",       (255, 255, 255)),
        ("piel clara",   (242, 207, 185)),  # highlight de piel ~ IRE ~70+
        ("piel media",   (214, 160, 130)),  # piel caucasica media ~ IRE ~55
        ("piel oscura",  (120,  82,  62)),  # piel oscura ~ IRE ~30-35
    ]
    pw = width // len(patches)
    py0 = ramp_h + 6
    for i, (name, rgb) in enumerate(patches):
        x0 = i * pw
        d.rectangle([x0, py0, x0 + pw - 2, height - 1], fill=rgb)
        d.text((x0 + 4, py0 + 4), name, fill=(0, 0, 0) if sum(rgb) > 360 else (255, 255, 255), font=_font(12))
    return img


def make_legend(lut_json_bands, width=1024, row_h=30):
    """Leyenda vertical de las bandas IRE con su color y rango."""
    bands = lut_json_bands
    h = row_h * len(bands) + 16
    img = Image.new("RGB", (width, h), (20, 20, 20))
    d = ImageDraw.Draw(img)
    f = _font(15)
    sw = 120  # ancho del swatch
    for i, b in enumerate(bands):
        lo, hi, rgb, lbl = b
        y0 = 8 + i * row_h
        d.rectangle([8, y0, 8 + sw, y0 + row_h - 6], fill=tuple(rgb))
        txt = "IRE %5.1f - %5.1f   %-34s  RGB(%d,%d,%d)" % (lo, hi, lbl, rgb[0], rgb[1], rgb[2])
        d.text((8 + sw + 12, y0 + 4), txt, fill=(230, 230, 230), font=f)
    return img


def side_by_side(a, b, gap=12, label_a="ORIGINAL", label_b="FALSE COLOR"):
    """Compone dos imagenes del mismo tamano lado a lado con etiquetas."""
    assert a.size == b.size
    w, h = a.size
    labH = 26
    canvas = Image.new("RGB", (w * 2 + gap, h + labH), (16, 16, 16))
    canvas.paste(a, (0, labH))
    canvas.paste(b, (w + gap, labH))
    d = ImageDraw.Draw(canvas)
    f = _font(16)
    d.text((6, 4), label_a, fill=(230, 230, 230), font=f)
    d.text((w + gap + 6, 4), label_b, fill=(230, 230, 230), font=f)
    return canvas


def main():
    ap = argparse.ArgumentParser(description="Preview false color IRE (X-H2S cine-mod).")
    ap.add_argument("--input", default=None, help="foto real a procesar (por defecto default-scene).")
    ap.add_argument("--no-photo", action="store_true", help="omitir la foto real.")
    ap.add_argument("--smooth", action="store_true", help="usar variante suave de la paleta.")
    ap.add_argument("--arri", action="store_true",
                    help="paleta ARRI (6 dianas + resto en grises) en vez del espectro continuo.")
    args = ap.parse_args()

    os.makedirs(OUT_DIR, exist_ok=True)

    palette = "arri" if args.arri else "cine"
    pfx = "arri_" if args.arri else ""
    bands = ire_lut.ARRI_BANDS if args.arri else ire_lut.BANDS
    lut1024 = ire_lut.build_lut(nbits=10, smooth=args.smooth, legal_range=False, palette=palette)
    luma_lut8 = build_luma_lut8(lut1024)
    written = []

    # --- Carta de prueba ---
    chart = make_testchart()
    chart_fc = apply_falsecolor(chart, luma_lut8)
    p1 = os.path.join(OUT_DIR, pfx + "01_testchart_original.png")
    p2 = os.path.join(OUT_DIR, pfx + "02_testchart_falsecolor.png")
    p3 = os.path.join(OUT_DIR, pfx + "03_testchart_sidebyside.png")
    chart.save(p1)
    chart_fc.save(p2)
    side_by_side(chart, chart_fc).save(p3)
    written += [p1, p2, p3]

    # --- Leyenda de paleta ---
    p4 = os.path.join(OUT_DIR, pfx + "04_palette_legend.png")
    make_legend(bands).save(p4)
    written.append(p4)

    # --- Foto real ---
    photo_path = args.input or DEFAULT_PHOTO
    if not args.no_photo and photo_path and os.path.exists(photo_path):
        photo = Image.open(photo_path).convert("RGB")
        # reescalar a ancho comodo para preview si es enorme
        maxw = 1024
        if photo.width > maxw:
            nh = int(photo.height * maxw / photo.width)
            photo = photo.resize((maxw, nh), Image.LANCZOS)
        photo_fc = apply_falsecolor(photo, luma_lut8)
        p10 = os.path.join(OUT_DIR, pfx + "10_photo_original.png")
        p11 = os.path.join(OUT_DIR, pfx + "11_photo_falsecolor.png")
        p12 = os.path.join(OUT_DIR, pfx + "12_photo_sidebyside.png")
        photo.save(p10)
        photo_fc.save(p11)
        side_by_side(photo, photo_fc).save(p12)
        written += [p10, p11, p12]
        print("foto usada:", photo_path)
    else:
        print("sin foto real (no existe o --no-photo):", photo_path)

    # --- export JSON de la LUT ---
    pj = os.path.join(OUT_DIR, "ire_lut.json")
    with open(pj, "w") as f:
        f.write(ire_lut.to_json(10))
    written.append(pj)

    print("variante:", "suave" if args.smooth else "dura")
    print("PNG/JSON escritos:")
    for w in written:
        print("  ", w)


if __name__ == "__main__":
    main()
