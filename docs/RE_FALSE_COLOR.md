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

## Vía OSD-SW (full-band) — VIABLE, única ruta al espectro continuo
- Plano OSD del LCDC premultiplicado (bank1), compositor verificado (cfg/timing/capas/commit,
  snapshot/flush shadow↔HW, banco por ctx[0], primitivas MMIO).
- Plan: por frame, leer plano Y del live-view → LUT luma→color (256 entradas) → escribir BGRA/ABGR
  por bloque en el plano OSD. Presupuesto de CPU a medir (≈ waveform).
- **Aviso de rigor:** las 3 "anclas de handlers OSD" previas (0x148f5e4, 0x148f698, 0x1465148)
  resultaron ser **thunks de tabla de nombres de depuración**, NO código de dibujo. La ruta real
  es el grupo de registros del plano OSD (+0x50.., +0x1d8/+0x1e0) del compositor LCDC.

## Recomendación
- **MVP sólido:** highlight-alert de 1 banda vía HW-zebra (clipping en rojo) — barato, validable en emulador.
- **False color completo (IRE):** vía OSD-SW — es la única que da el gradiente real; más CPU.
- Validación: emulador renderiza el display (`fujimod-emulator open … --frame-dir`), revisar PNG del banco.
