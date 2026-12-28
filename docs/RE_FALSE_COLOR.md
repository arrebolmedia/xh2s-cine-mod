# RE — False color (X-H2S 7.30)

Overlay de monitor (no toca imagen grabada). Resultado decisivo: **la vía HW-zebra NO alcanza
un false color multi-banda full-frame**; para el espectro IRE completo se necesita la vía OSD-SW.

## Bancos de display (VERIFICADO)
- Dos bancos LCDC del XP5 = los **dos paneles internos**, no hay "banco HDMI":
  - **bank0 = 0xff990000** (display channel 0)
  - **bank1 = 0xff9a0000** (display channel 1)
- **Monitor trasero (LCD, 900×600, 3:2)** se dibuja en **bank1**. (Refuta el "bank1=HDMI" previo.)
- HDMI es un transmisor aparte en **0xffd22000** (fuera del modelo de registros del display).

## Bloque HW zebra/highlight — por PLANO picture (VERIFICADO)
Cada uno de los 4 grupos picture por banco tiene su propio bloque (base de grupo G):
- **G+0x30** ctrl = `(pitch<<16) | mode`; mode bits1:0 → 0=off, 1=zebra «/», 2=zebra «\\», 3=solid.
- **G+0x38** range = `min_y10 | (max_y10<<16)` (luma 10-bit cada uno).
- **G+0x3c** color1, **G+0x40** color2 — YCbCr 10-bit empaquetado `(Cr10<<20)|(Cb10<<10)|Y10`.
- Habilitación del grupo: reg **+0x08**, bits 12/8/4/0 (grupo 0/1/2/3).
- Verificado contra `framebuffer-xp5/src/lib.rs:153-178` (decode_zebra) y `framebuffer/src/raster.rs:55-110`.

### Límite duro (VERIFICADO): composición OPACA
Los planos picture se componen en orden 0..3 y cada pixel se **sobre-escribe** a opacidad plena.
Apilar planos full-screen **no acumula** bandas de luma — el de encima tapa al de abajo
(`raster.rs:511-525`). Por eso:
- 1 plano full-screen = **1 banda** de luma + 1-2 colores (zebra/highlight clásico).
- Hasta **4 zonas espaciales** disjuntas por banco (4 grupos con work-rect separados).
- **Un false color por rangos de luma (8-10 colores IRE) NO es alcanzable** solo con el zebra HW.

## Camino de programación en firmware (VERIFICADO)
- Imagen-espejo de registros en RAM: `image = 0x29b9320 + bank*0x10f0` (getter 0x1751c6c).
- **COMMIT** vuelca la imagen a HW: flush bank0 0x1759300.., bank1 0x1757f00.. (helper escritura 0x5de10).
- **Ojo:** el commit **cruza color1/color2** (reg G+0x3c ⇐ image G+0x40 y viceversa).
- La capa UI/propiedad es plumbing: `UI_SETP_MOVIE_ZEBRA_SETTING` 0x147656c, +level 0x1476578,
  setter común 0x1472230. Las propiedades (eModeZebra 0x1bddf00, uwModeZebraLevel 0x1bddf20) se
  leen por ID, no por global directo.

### No localizado (honesto)
La fórmula exacta `uwModeZebraLevel → min_y10/max_y10` y la selección de los 2 colores de
reemplazo **no** se localizaron (fluyen por el gestor de propiedades por-ID; 0 xrefs directos).

## Vía OSD-SW (full-band) — camino de escritura RE-resuelto (decisión: IRE completo)

### Formato del plano OSD (VERIFICADO)
- **ABGR8888 PREMULTIPLICADO** (no BGRA-straight). El X-H2S sobreescribe el default del emulador:
  `catalog/bodies/xh2s/body.json:16` → `"converted_osd":"abgr8888_premultiplied"`; enum en
  `framebuffer-xp5/src/lib.rs:9-21`, mapeo a (PixelOrder::Abgr, Alpha::Premultiplied) en :15-20.
- Blending premult: `framebuffer/src/raster.rs:325-335` (`out.rgb = src.rgb + dst*(255-a)/255`).
  **Alpha 255 = overlay opaco que reemplaza el pixel del live-view** → false color sólido.

### Mapa de registros del plano OSD (VERIFICADO) — `framebuffer-xp5/src/lib.rs:297-346`
- Compositor bank1 = 0xff9a0000; dos planos OSD, enables en **+0x08** bit20 (OSD0) / bit16 (OSD1).
- Base de grupo: **bank1 OSD0 = +0x58**, OSD1 = +0x1e4 (bank0: +0x50 / +0x1e0). Dentro del grupo (base `a`):
  - `a+0x00` address_high (bits0..2, DMA 35-bit) · `a+0x04` address_low (buffer primario)
  - `a+0x10` ctrl (bits16..17 formato/flip) · `a+0x14` stride (20 bits)
  - `a+0x18` dims fuente · `a+0x1c` origen work · `a+0x20` dims work · `a+0x24` ratio Q12
- Geometría LCD trasero 900×600 (`emulator-xp5-display/src/display.rs:764`) → **stride 3600 B, buffer ~2.06 MiB**.
- En el emulador el OSD del X-H2S va por el transporte **converter X6OSD** (header 32B, magic `X6OSD\0\x01\0`,
  `emulator_codec.rs`), no framebuffer lineal, porque `xh2s-730/run.json` no fija `raw_format`.

### Camino en firmware (VERIFICADO por disasm, stream_00 base 0x1421000)
- Helpers MMIO: **store 0x5de10** (x0=addr, w1=val), **load 0x5de38**. Imagen-espejo `0x29b9320 + bank*0x10f0` (getter 0x1751c6c).
- **SNAPSHOT** (HW→shadow) ~0x1750560: lee OSD 0x50-0x84 (0x1750590) y 0x1d8-0x1ec (0x1750690) a shadow `x21+0x8e8`.
- **FLUSH** (shadow→HW) bank1: OSD0 en 0x1757d20, OSD1 (+0x1e4) en 0x1757e00; selector de banco en w28 (0x1757d0c).
- **COMMIT picture** 0x1757f00 (bank0 = 0x1759300) vuelca 0x380..0x5e4. Confirma literalmente la nota RE `+0x50.., +0x1d8/+0x1e0`.

### Hook por frame
- El commit 0x1757f00 **no tiene xrefs `bl`** (escaneo full): se invoca como **callback nativo category2, 1×/frame**
  en sync/back-porch (`display.rs:410-421`). Ese es el punto de sincronía.
- **Fuente del luma:** picture-plane packed 4:2:2 (Y en bytes pares) o NV12 (`framebuffer-xp5/src/lib.rs:76-112`).
- **Pendiente honesto:** falta fijar a un único VA el *productor* que llena el buffer OSD (en HW lo alimenta el
  convertidor method-4, `emulator-devices/src/lz_osd.rs`). Candidato: ruta de commit ~0x1757c00-0x1757f00 o el relleno previo.

### Presupuesto
- 900×600 = 540k px; pasada LUT luma→ABGR = 540k lecturas Y + 540k escrituras (4B) ≈ 2.16 MB/frame.
- Full-res ≈ 25 ms; a 30 fps (33.3 ms) es ajustado → **submuestreo 2×2/4×4** (×4/×16 menos) o media resolución.

## Paleta IRE + preview (HECHO) — `tools/falsecolor-preview/`
- 13 bandas duras estilo monitor de cine (ref. ARRI), espectro continuo 0→100%+; LUT de 1024 entradas (luma 10-bit),
  variantes dura y suave, full-range y legal-range (CV64..940). Fuente: `ire_lut.py`; export `ire_lut.json`.
- Bordes/colores: morado 0-2.5 / violeta 2.5-8 / azul 8-20 / cian 20-38 / verde(18%) 38-42 / gris 42-52 /
  rosa(piel) 52-56 / gris 56-70 / rosa-claro 70-73 / gris-claro 73-90 / amarillo 90-95 / naranja 95-99 / rojo 99-100%+.
- Tuneo: editar la lista `BANDS` en `ire_lut.py` y `python3 -I falsecolor_preview.py` (regenera JSON + PNG).

## Recomendación / estado
- **Decisión del usuario: False color IRE completo** (vía OSD-SW) — RE del camino de escritura resuelto; paleta+preview hechos.
- **Siguiente:** harness Rust (estilo `tools/filmsim-harness/`) que compone la foto (picture-plane) con un `Plane` OSD
  ABGR+Premultiplied vía la LUT usando `framebuffer::raster::composite_snapshot` → PNG antes/después, **sin bootear firmware**.
  Luego on-camera: hook en la cadena de commit (fijar el VA del productor OSD) + **toggle de menú** `False Color: On/Off`.
- Validación: emulador renderiza bank1 (`fujimod-emulator open … --frame-dir`), revisar PNG del banco.
