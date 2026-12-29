# Color Chrome en VIDEO — diseño de inyección

**Objetivo (decisión de Tony):** que Color Chrome quede disponible en **video** (hoy es stills-only).
Es **gate de software**, no tope de hardware.

Convención: **VERIFICADO** = con VA/offset/disasm/SHA; **INFERIDO** = razonado sin cita directa.

## Qué es el efecto (VERIFICADO como op de color)
Color Chrome = bloque `selective_colour` **SELECTIVE_FILM1**, 42 words de 4 B desde
**`0xffd08100`** (develop params base `0xffd02000` + offset `0x6100`). Es **luma-only**: densifica
colores ya saturados, sin tocar neutros ni pieles.

**VERIFICADO en firmware 7.31:** los 42 registros `0xffd08100..0xffd081a4` son un set MMIO real,
enumerados en la tabla maestra de defaults en **VA `0x36cbb00`** (descriptores de 24 B en s00
`0x1bfd9a8`: 1+1+6+6+12+12+3+1 = 42 words). No es una abstracción del emulador.

⚠️ **El payload de [`../mod/color_chrome_video_regs.json`](../mod/color_chrome_video_regs.json) es el
MODELO DEL EMULADOR, no bytes de firmware.** `datafind` de esas 42 words en los streams = 0 matches.
Sirve de plantilla (normal + strong), pero el payload REAL hay que **capturarlo de un disparo still
con CC on** (dump RIFP de `0xffd08100`) antes de bakearlo. Strong (modelo) = nodos 0,3,4,5 escalados
256→512 (primary 14/20/22/24 → `0x06360000`; secondary 26/32/34/36 → `0x011e0100`).

## Por qué hoy NO está en video (VERIFICADO 7.31 — corrige la versión previa)
La ruta de video **SÍ programa** la ventana `selective_colour` cada cuadro — pero a **neutro (0)**:
`recmvbkfrm.c 0x318c430` → wrapper recif `0x30faf58` → `recfRecifProcess 0x3114e90` /
`recfRecifReszProcess 0x311510c` → **`develop_regs_init 0x3029d44`**, que recorre la tabla maestra
`0x36cbb00` y escribe los 42 regs vía HAL `reg_write 0x5de10`. La ventana es **compartida y viva** en
la ruta de movie, **no still-only**.

La ausencia de CC en video es **puro gate de software**: ningún código on-disk emite valores
**NO-cero** en la ruta de movie. El packer no-cero (SELECTIVE_FILM1) vive **off-disk** y lo dispara
solo el productor still **`0x31793f8`** (op-id 0x1d; 3 callers, todos reccf still/RAW; en ninguna
tabla de punteros → el movie no lo alcanza ni indirecto). Los campos de contexto CC (ctx+0x3ebc
Effect, +0x3ec0 Blue) los escribe una sola rutina `0x3176dd0`, con 6 callers todos still/RAW/SV.

*(Correcciones de anclas vs. versión previa: still NO es `0x3179358` (cola de jump-table) sino
**`0x31793f8`**; `recmvrReccRoute` = **`0x3185fec`** (no 0x3185f4c, que es media función); build de
params de movie = **`0x318a468`** (no 0x318a3c8).)*

## Veredicto RE (workflow adversarial 2026-12-28) — Opción A, confianza MEDIA
El juez resolvió la pregunta que bloqueaba A: **el pipeline de movie SÍ honra la ventana `0xffd08100`**
(la programa a neutro cada cuadro con la misma tabla maestra + reg_write que usa still). Un
investigador concluyó "still-only" por error — escaneó construcción inmediata/adrp/movk/ldr-literal de
la dirección (0 hits, correcto) pero la dirección es **table-driven** (`ldr w0,[x19],#8`), invisible a
ese método; el juez lo refutó volcando los bytes de la tabla y trazando las call-edges.

### A) Inyección nativa (PRIMARIA)
1. **Hook DESPUÉS del flush** (el flush resetea selective a 0; escribir antes se pisa). Sitio limpio
   específico de movie: `recmvbkfrm.c 0x318e338`, justo tras `bl 0x30faf58`, antes del pixel-apply.
2. **Qué escribir:** loop de 42 entradas espejo de `develop_regs_init` (addr `0xffd08100..0x081a4`,
   `bl 0x5de10`) con el payload CC real en vez de 0; dos intensidades (weak/strong) según el ajuste.
3. **Gate en id 265:** `ldrb` en `0x2944a80 + bank*0x12768 + 0x1165a` (Effect; +0x1165b = Blue), como
   los getters stock `0x15d5658/0x15d5710`. Si ≥1 → escribe weak/strong; si 0 → deja el neutro.
4. **Menú:** NO hace falta ítem nuevo — id 265/266 es ajuste **compartido foto+video** (enums
   `0x1a8bf48`/`0x1a75198`, 3 niveles, **sin twin *_MOVIE**), así que el ítem Color Chrome actual
   maneja video automáticamente. Un on/off SOLO-video requeriría añadir un `UI_SETP_SHADOWING_MOVIE`.

### B) Bake en 3D LUT de movie (FALLBACK, si el banco muestra que la etapa selective no se consume)
- Work-area fija 1 MiB en `0x7fd00000` (getter `0x3180244`; el `0x373be60` del doc viejo era solo el
  string de nombre "recmvGet3DLUTParamWorkArea"). Se puebla con 4 cubos RIFP (loop `cmp w20,#4`, stride
  `0xb640`, 12-bit RGB) desde el banco DAT por el chokepoint único `0x169b750` (count `[0x1f6c3a8]`=4,
  base `0x1f3eaa8`).
- Inyección: hookear `0x169b750` para devolver un cubo con CC bakeado (**un parche cubre still Y
  movie**) o sobre-escribir los slots de `0x7fd00000` tras el builder `0x3240988` y antes del consumo ISP.
- Trade-off: el pixel-apply de B está **confirmado vivo en 4K/6K** (menor riesgo en ese eje), pero es
  un cubo RGB ~18³ **compartido entre sims** (bake global salvo que se localice el selector de índice
  de cubo) y **menos selectivo** que el CC luma-only nativo.

## Qué falta (banco/cámara — off-disk, no decidible en estático)
- **EL riesgo decisivo de A:** confirmar que la **etapa de píxel** selective se ejecuta/consume en modo
  **record 4K/6K**. Que la ventana se programe cada cuadro es evidencia necesaria (el engine la lee)
  pero NO prueba que la op selective corra en movie (el enable de la etapa es off-disk/silicio).
  Prueba: escribir valores no-cero en 4K y observar el cuadro.
- **Payload auténtico:** capturar las 42 words de un still-CC real (el JSON es el modelo del emulador).
- **Orden de escritura:** confirmar que el write post-flush en `0x318e338` cae antes del pixel-apply del
  cuadro (emulador `imaging_movie.rs`, off-disk).
- **Caveat FHD:** en FHD (modos YC) no hay develop RIFP de color → ambas vías son **solo 4K/6K**.
- **Entrega:** vía SD (FJMODP01 + payload en RAM al boot); el DAT no se toca.
