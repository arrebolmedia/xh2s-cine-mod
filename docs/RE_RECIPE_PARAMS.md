# RE — Parámetros de develop (recipe `reccf` / RIFP) para sim personalizada · X-H2S 7.30

Convención: **V** = VERIFICADO (conteo/campo del firmware 7.30 decodificado); **I** = INFERIDO.
Ningún rango viene de la UI estándar de Fuji salvo lo marcado **I**.

## Anclas del método (V)
- **id→nombre de ajuste:** dispatcher debug `cmp w0,#id; b.eq stub` (stub = `adrp/add` al literal `UI_SETP_*`),
  arranca ~`0x146bxxx` en stream_00. **3396 ids** decodificados; cross-check exacto contra 8 anclas conocidas (260, 261,
  262, 263, 2086, 1601, 2090, 2207) → MATCH.
- **Tabla Setp `0x1ef1aa8`:** indexada por **id·8**; entrada `{u32 ptr, u32 0}`. `ptr` → lista de registros de **0x10 B**
  `{u32 value, u32 0x7ffffffe, u32 label/idx, u32 display_order}`, terminada en `value==0x0000ffff`.
  **nº de registros = nº de opciones.** `display_order` = **valor mostrado ×10** (de ahí el paso exacto).
- **Setters develop:** 18 literales `reccfSetDevelopPara*` en stream_01 (base VA 0x2cca000) @ `0x373ad90..0x373afe8`.
  Cuerpo de FilmSimulation @`0x31796d0`: bloque `reccf` en **job+0x200**, dispatch de 23 halfwords @`0x373acb0`.

## Tabla maestra

| Param | UI_SETP (id) | niveles | rango | paso | setter | reccf off | V/I |
|---|---|---|---|---|---|---|---|
| Film Simulation (base) | FILM_SIM (1677) | **24 activos + 2 ranuras RESERVADAS** (`0x7ffffffe`, pos 7 y 20) | enum | — | FilmSimulation @`0x31796d0` | **job+0x1d** (código); +0x19 flag mono | V |
| Grain – roughness | GRAIN (262) | 3 | Off/Weak/Strong | — | GrainEffect `0x373ae20` | job+0x200 blk | V |
| Grain – size | GRAIN_SIZE (263) | 2 | Small/Large | — | GrainEffect `0x373ae20` | — | V |
| Color Chrome Effect | SHADOWING (265) | 3 | Off/Weak/Strong | — | ColorChromeEffect `0x373ae60` | — | V |
| Color Chrome FX Blue | BLUE_EFFECT (266) | 3 | Off/Weak/Strong | — | ColorChromeEffectBlue `0x373ae88` | — | V |
| White Balance (modo) | WB (1525) | 14 presets | Auto/K/presets | — | prop WB | — | V (count) |
| WB Shift R-Cian | WB_TUNING_R (1726) | 19 | −9…+9 | 1 | WBShift `0x373ae40` | job+0x11 | V |
| WB Shift B-Ámbar | WB_TUNING_B (1756) | 19 | −9…+9 | 1 | WBShift `0x373ae40` | job+0x11 | V |
| WB Kelvin | WB_KELVIN (1527) | continuo (dígitos) | 2500–10000 K | — | prop WB | — | V(null); rango **I** |
| Dynamic Range (foto) | DRANGE (1701) | 6 {Auto,100,200,400,800,+1 oculto} | % | — | DynamicRange `0x373adb0` | **job+0x15** (0x64/0xc8/0x190/0x320) | V |
| Dynamic Range (video) | DRANGE_MOVIE (1710) | 4 {Auto,100,200,400} | % | — | DynamicRange `0x373adb0` | job+0x15 | V |
| DR Priority | WIDEDRANGE (1711) | 5 | Off/Auto/Weak/Strong/(+?) | — | WideDynamicRange `0x373add0` | — | count V; etiquetas **I** |
| Highlight Tone | HIGHLIGHT (1720) | 13 | −2.0…+4.0 | 0.5 | HighLightTone `0x373aeb8` | — | V (idx curva 0x4..0x10) |
| Shadow Tone | SHADOW (1722) | 13 | −2.0…+4.0 | 0.5 | ShadowTone `0x373aee0` | — | V (idx curva 0x4..0x10) |
| Color (saturación) | STILLCOLOR (1714) | 9 | −4…+4 | 1 | Color `0x373af00` | — | V |
| Sharpness | SHARPNESS (1716) | 9 | −4…+4 | 1 | Sharpness `0x373af20` | — | V |
| High ISO NR | NR (1539) | 9 | −4…+4 | 1 | NoiseReduction `0x373af40` | — | V |
| Clarity | CLARITY (1541) | 11 (+1 ranura oculta → 12) | −5…+5 | 1 | Clarity `0x373afc8` | — | V |
| Smooth Skin Effect | SMOOTH_SKIN (267) | 3 | Off/Weak/Strong | — | SmoothSkinEffect `0x373afe8` | — | V |
| Monochromatic Warm-Cool | BLACK_TONE (1697) | 37 | −18…+18 | 1 | BlackTone `0x373af88` | — | V (solo mono/ACROS) |
| Monochromatic Magenta-Green | BLACK_TONE_RG (1699) | 37 | −18…+18 | 1 | GmTone `0x373afa8` | — | V (solo mono/ACROS) |
| Color Space | COLOR_SPACE (260) | 2 | sRGB/AdobeRGB | — | ColorSpace `0x373af68` | — | V |
| Tone Curve (control único) | — | **no existe** | — | — | — | — | V (negativo): la curva = par (Highlight,Shadow) |

## Registros reservados de FILM_SIM — VERIFICADO: placeholders inertes
Descriptor de FILM_SIM (1677) @`0x1a783e8` (file_off `0x6573E8`). Los **2 registros reservados** son **rec7 y rec20** con
**los 4 campos = `0x7ffffffe`** (marcador UILIB "none/skip"): el constructor de lista los **omite** (no dibujan fila, no
seleccionables); caen en los huecos de enum 8 y 20 (sims de otros cuerpos/futuras). **NO son "rellenables para que
funcionen solos":** ni el setter (`0x31796d0`) ni el mapper (`0x324f9a8`) tienen caso para `0x7ffffffe`; el valor en
`[x20+0x395c]` es el índice interno (1..22), nunca `0x7ffffffe`. Activar uno = el **MISMO** trabajo que cualquier sim
nueva. (Hipótesis "rellenables sin más" DESCARTADA.)

Distinto de los **Custom Settings C1–C7** ("Edit/Save Custom Setting"): ranuras que el usuario guarda de forma nativa
(base-sim + params IQ), pero que **NO** pueden llevar una LUT 3D propia — solo params sobre una sim existente. ⇒ una sim
con **LUT propia** requiere inyección a nivel de develop (no cabe en C1–C7). Verificación en curso.

## Estructura job `reccf` (base = job+0x200) — V parcial
- **+0x11** = WB (±). **+0x15** = Dynamic Range % (0x64/0xc8/0x190/0x320). **+0x19** = flag color/mono.
  **+0x1d** = **código interno de film-sim** (Classic Chrome = `0xb`; mapa 1,3,2,0xa,6,8,7,9,5,4,0xb…0x14).
- Offsets individuales de grain/color/sharp/NR/clarity/tone/mono/chrome **no aislados** (setters localizados por su
  literal; cuerpos no desensamblados uno a uno). Recuperable, no bloqueante.

## Foto ↔ Video
Los pares `*_MOVIE` (FILM_SIM_MOVIE 1680, HIGHLIGHT_MOVIE 1721, SHADOW_MOVIE 1723, DRANGE_MOVIE 1710, WB_MOVIE 1526,
STILLCOLOR_MOVIE 1715…) **comparten el MISMO ptr de descriptor** que su versión foto ⇒ rango/niveles idénticos en video;
solo cambia el id de ajuste.

## Highlight/Shadow y las 34 curvas
- Paso 0.5 **V** (`display_order` 40,35,…,−20 ⇒ +4.0…−2.0). 13 posiciones/eje, −2.0…+4.0.
- `label` (idx de selector de curva) corre **0x4..0x10** en ambos ejes → ambos tiran del mismo banco de 13 curvas.
- Lista de 34 curvas (0x4c B c/u; recta neutra = id 16) documentada en el emulador (`imaging_colour.rs:43-57`). El
  **recorte exacto de 13 por eje dentro de las 34 es I** (requiere volcar `0x4224/0x4264/0x42a4` en cámara o revelado
  disparado).

## No confirmado (honesto)
Rango WB Kelvin (continuo, 2500–10000 K = **I**); etiquetas DR Priority (**I**); 6ª ranura DRANGE foto (oculta);
offsets job de params no-filmsim; recorte exacto de curvas HL/SH por eje.

Scripts reproducibles (scratchpad, solo lectura): `idname.py`(+`idname.json`), `levels.py`, `records.py`.
