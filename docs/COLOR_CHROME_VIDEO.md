# Color Chrome en VIDEO — diseño de inyección

**Objetivo (decisión de Tony):** que Color Chrome quede disponible en **video** (hoy es stills-only).
Es **gate de software**, no tope de hardware.

Convención: **VERIFICADO** = con VA/offset/disasm/SHA; **INFERIDO** = razonado sin cita directa.

## Qué es el efecto (VERIFICADO como op de color)
Color Chrome = bloque `selective_colour` **SELECTIVE_FILM1**, 42 words de 4 B desde
**`0xffd08100`** (develop params base `0xffd02000` + offset `0x6100`). Es **luma-only**: densifica
colores ya saturados, sin tocar neutros ni pieles. Trazado de openfugaku
(`crates/emulator-xp5-imaging`) y validado como op de color en el harness (ver renders puente/niña).

El payload exacto (normal y strong) está en
[`../mod/color_chrome_video_regs.json`](../mod/color_chrome_video_regs.json) — 42 words con su
offset y VA. **Strong** = nodos 0,3,4,5 escalados 256→512 (primary words 14/20/22/24 → `0x06360000`;
secondary 26/32/34/36 → `0x011e0100`).

## Por qué hoy NO está en video (VERIFICADO)
- Still **sí** lo cablea: `0x3179358` ← reccfUsbRaw/reccurfrm.
- La ruta de video `recmvrReccRoute 0x3185f4c` → **`0x318a3c8`** (build de params de movie, PPFP/IIFP)
  usa **su propio 3D LUT** y **no invoca** `selective_colour`. Confirmado en la captura del menú:
  en Movie, la pestaña I.Q. no expone Color Chrome.

## Vías de inyección (a cerrar por RE — Ghidra)
- **A) Extender el build de params de movie (`0x318a3c8`)** para escribir los 42 words en `0xffd08100`
  como hace still. INFERIDO: verificar en banco que el pipeline de movie respeta `selective_colour`.
- **B) Bakear el efecto en el 3D LUT de movie** si A no se respeta. Más pesado, sin depender del gate.
- **Caveat:** en FHD (modos YC) no hay develop RIFP de color → cambio mayor. **4K/6K** es la vía realista.

## Qué está hecho aquí vs qué falta
- **Hecho (este entorno):** efecto validado como op de color; **payload de registros** listo
  (`mod/color_chrome_video_regs.json`, normal + strong); este diseño.
- **Falta (Ghidra local, bloqueado aquí):** localizar el punto de escritura en la ruta de video
  (A o B), inyectar el bloque, y **verificar en banco/cámara** que Color Chrome aparece en 4K/6K.
- **Entrega:** vía SD (FJMODP01 + payload en RAM al boot); el DAT 7.30 no se toca. Ítem de menú
  **Color Chrome · Video** (on/off, default off) — pendiente de la RE del menú.
