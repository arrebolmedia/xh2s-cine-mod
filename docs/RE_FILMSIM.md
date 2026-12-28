# RE — Film simulations propias + Color Chrome en video (X-H2S 7.30)

Clase: **imagen revelada** (parámetros `reccf` del develop RIFP). El emulador openfugaku **sí modela la
ruta de color** del develop, así que el *look* de color es prototipable sin cámara (no así grano/NR/sharpening/Clarity).

## Vía de prototipado en el emulador (VERIFICADO — Frente C)

El modelo de color del develop RIFP vive en `crates/emulator-xp5-imaging/src/imaging_colour.rs` y es **puro y
sin boot**:

- `ColourPath::from_words(word)` + builders (`.with_group13/.with_bilinear/.with_chroma_ratio/.with_shading/`
  `.with_luma_filter/.with_extra_colour/.with_selective_colour/.with_gain_row/.with_lut`) construye el camino de
  color. `word` es un `Fn(u64)->u32` sobre offsets relativos a `0xffd02000` — la representación de registro de la
  cámara. Inyectar una sim = construir un mapa de words. (imaging_colour.rs:1601, builders :1665-1719.)
- Offsets de registro (consts): `GAINS 0x4168`, `GAIN_ROW 0x4008`, `SWITCHES 0x4200` (bit8 matriz, bit16 curva),
  `MATRIX 0x4204`, `STEPS 0x421c`, `CURVES [0x4224,0x4264,0x42a4]`, `YC_SWITCHES 0x5100`, `YCBCR 0x5200`,
  `CHROMA 0x5234`, `LUMA_BANDS 0x5258`. (imaging_colour.rs:541-555.)
- **Revelado**: `develop_422_line(raw, path, levels, y, width, column)` es pública y PURA — desarrolla una línea
  empaquetada 4:2:2 (Y0 Y1 Cb Cr por par). Entradas: un `xtrans::Raw` (`Raw::new` sobre bytes arbitrarios) y
  niveles de `linear_levels(Response::xt5(ev))`. No requiere firmware ni boot. (imaging_colour.rs:1909/1880/1904.)
- **LUT 3D (FilmLut)** = la inyección de *look* más potente: cubo 17³ de nodos RGB de 12 bits + 2 matrices Q10.
  `FilmLut::from_table_bytes(bytes, to_rgb, to_ycbcr)` + `path.with_lut(Some(lut))`, sin pasar por registros.
  (imaging_colour.rs:474/511/1716.)

Fidelidad (VERIFICADO): el emulador valida **color** a ±1.6–2.6 niveles Y / ≤3.6 Cb/Cr contra una X-T50 real.
**No** modela: reducción de ruido, sharpening, grano de película, el redondeo 4:2:2 por etapa, ni el microdetalle
del sensor (~1.4×). Clarity no es etapa de color (no está). (imaging_colour.rs:133-139.)

Herramienta existente y hueco:
- El patrón "words custom + RAW de prueba + revelar + comparar" **ya funciona**, pero solo en `#[cfg(test)]`
  (imaging_still.rs: `card_raw_line` :3881, test :4164-4192). **No hay sub-comando** para revelar una sim custom.
- El CLI `fujimod-emulator open --camera CAMERA --picture SPEC` revela, pero bootea el firmware real → solo las
  sims que el firmware ya trae. `XT5_RIFP_CAPTURE=DIR` vuelca por corrida RIFP los words de color de cada sim
  stock (`rifp-N.json`), su input (`rifp-N-input.bin`) y output 4:2:2 (`rifp-N-output.bin`) → **plantilla editable**
  de Provia/Velvia/etc. (imaging_still.rs:1004-1058.)
- No hay herramienta Python de revelado en el repo (los `film_demosaic.py`/`color_chrome.c` citados en comentarios
  fueron scripts offline del RE, ausentes). El harness de prototipado debe ser **Rust** (un `example`/`#[test]`
  nuevo usando las funciones `pub`) o el CLI con cámara.

### Pipeline de una sim propia (sin cámara)
1. **Imagen de prueba** → un `xtrans::Raw`: (a) reusar un `rifp-N-input.bin` capturado de la cámara, o (b)
   sintetizar un buffer (parches/rampas de color).
2. **Partir de una plantilla**: capturar los words de una sim stock cercana con `XT5_RIFP_CAPTURE`.
3. **Editar** la matriz/curvas/chroma/luma-bands — o cargar un **LUT 3D** propio con `FilmLut::from_table_bytes`.
4. **Revelar** con `develop_422_line` y **comparar** salidas (assert/diff) entre configuraciones.
5. Validar el **color** en emulador; grano/NR/sharpening/Clarity → solo en cámara.

### Relevante para ColorChrome en video (confianza: likely)
En 4K los frames se revelan por el **mismo** develop still RIFP (RAW develop inline → RESZ; imaging_movie.rs:2-9,
:86), de modo que las etapas `selective_colour`/`extra_colour` (= color chrome) del still serían el mismo código
que el emulador ya ejecuta para 4K. La factibilidad real en firmware la cierra el Frente B.

## Representación/almacenamiento de las sims (Frente A — VERIFICADO)
Una sim **no es un solo blob**: es un juego de datos por-etapa que el *packer* RIFP selecciona, más un código
interno y su despacho. Tres capas:

1. **Identidad / enum.** El valor de film sim es un byte con enum propio del firmware. Mapeo ID→nombre
   (verificado en `fuji-ptp/src/backup/xt5.rs:328`): 1 PROVIA, 2 Astia, 4 Velvia, 6 Sepia, 9 Mono, 10/11/12
   Mono+R/Ye/G, 13/14 PRO Neg Std/Hi, 15 Classic Chrome, 16 Classic Neg, 17 Nostalgic Neg, 18 ETERNA,
   19 ETERNA BB, 21 ACROS, 22/23/24 ACROS+R/Ye/G, 25 REALA ACE. PTP `FilmSimulation=0xd001`, `…Tune=0xd002`.
   Strings de recurso UI en stream_00 (`MSG_TITLE_FSGUIDANCE_*` ~0x5d65a0, `ICO_MENU_FILMNAMEBG_*` ~0x5e4a90).
2. **Setter (trazado).** `reccfSetDevelopParaFilmSimulation` (stream_01 VA `0x31796d0`) lee el ajuste en
   `[x20+0x395c]`, `cmp #0x16`, despacha por tabla de 23 halfwords en `0x373acb0`, y **solo escribe un código
   interno** en la develop-job (`x19+0x200`, campos +0x15/+0x19/+0x1d/…). **Aquí no carga LUT ni matriz.**
3. **Datos por-sim (aguas abajo).** El packer arma el bloque HW (0xf70 bytes) y lo escribe a los registros RIFP
   (base `0xffd02000`), con offsets exactos en `imaging_colour.rs`:
   - Matriz de color `0x4204` (9 coef 13-bit, unity 0x400).
   - Matriz de croma/saturación `0x5234` (2×2 13-bit; CERO para monocromo).
   - Bandas de luma `0x5258` (4 bounds 1B + 5 pares shift Q8 / gain Q8).
   - Curvas tonales `0x4224/0x4264/0x42a4` (de una lista firmware de 34 curvas de 0x4c bytes).
   - Switches `0x4200` / YC `0x5100`; YCbCr `0x5200`.
   - **Banco de cubos 3D — SÍ está en el flash/DAT** (corrección VERIFICADA esta sesión; supersede la conclusión previa
     de "residente en RAM / no en flash", que era el modelo X-T5/emulador). Banco real de xh2s-730: VA **`0x1f3eaa8`**
     (file_off **`0xB1DAA8`**), stride `0xb640`, **count=4** (global `[0x1f6c3a8]`, file_off `0xB4B3A8`, init 4). Los 4
     cubos decodifican como nodos 12-bit válidos (0 overflow, node(0,0,0)=0, rampas monótonas) → almacenados verbatim en
     el DAT. El ancla vieja `0x1d1dd88` sí era una tabla de onda (eso aplica al modelo X-T5, no a xh2s). **No** hace falta
     volcar RAM de cámara ni disparar un revelado para tener los cubos.
   - **El cubo NO se elige por código de sim** (VERIFICADO). El build (`0x32408a4`) carga los 4 cubos en bucle fijo
     (w20=0..3) vía el proveedor `0x169b750`; el código de sim solo alimenta las **matrices** (`0x3240534`). Lo que
     diferencia a cada sim = matriz + curvas + croma + luma-bands (ruta de registros `0xffd02000`), **no** un cubo por
     sim. Los 4 cubos son casi con certeza las variantes de **Color Chrome** (Off/Weak/Strong + Blue) compartidas por
     todas las sims (INFERIDO fuerte). No existe tabla código→offset-de-cubo por film-sim.
   - **Inyección de cubo propio (SD→RAM, DAT intacto) — chokepoint VERIFICADO:** `0x169b750` (s00, file_off `0x27A750`)
     es el ÚNICO lector del banco (`adrp 0x1f6c000 +0x3a8`=count; `adrp 0x1f3e000 +0xaa8`=base; `madd idx·0xb640`).
     Parche: reserva RAM del loader con los 4 cubos originales + nuestro 5º; reescribir los inmediatos adrp/add → arena,
     count 4→5 (`0xB4B3A8`) y el bound `cmp w20,#4` @`0x3240a2c` (file_off `0x576A2C`) → #5. Bytes verificables; DAT intacto.
   - **Hueco honesto:** como el cubo no es por-sim, meter un 5º no lo liga solo a nuestra sim. Para que SOLO la nuestra lo
     use: (i) localizar el selector runtime de índice de cubo (Color-Chrome) a tiempo de píxel y gatearlo a nuestro
     código; o (ii) forzar en nuestra sim Color-Chrome ON + matrices identidad (look = puro cubo). El selector runtime NO
     quedó localizado — siguiente paso. Alternativa: ruta first-set por puntero (`0xffd08000`), verificar si xh2s la usa
     en vivo. **Degradación:** un código de sim nuevo sin poblar no crashea (default ≈Provia); poblar = descriptor 1677 +
     dispatch `0x373acb0` + mapper `0x3778c64` + rama de matrices `0x3240534` + UI.
   - Formato de LUT (verificado contra `FilmLut::from_table_bytes`, imaging_colour.rs:474-507): 8 parity-banks × 729 nodos × 8B = `0xb640` por LUT; `bank=((b&1)<<2)|((g&1)<<1)|(r&1)`, `index=(b>>1)*81+(g>>1)*9+(r>>1)`, `w0=out_r|out_g<<16`, `w1=out_b`, 12-bit.
   - Film-sim → código interno de develop (setter `reccfSetDevelopParaFilmSimulation` @VA 0x31796d0, dispatch 23 halfwords @0x373acb0): **Classic Chrome = enum 13 → código 0xb** (escribe en job +0x1d). Mapa: 0→1,1→3,2→1,3→2,5→0xa,7→6,8→8,9→7,10→9,11→5,12→4,13→0xb,14→0xc,15→0xe,16→0xd,17→0xf…22→0x14.

### Cómo añadir una sim PROPIA
- **Código/enum:** ID nuevo (hueco PTP, p.ej. 20 o >25) + entrada en la tabla de despacho `0x373acb0` + caso en
  `0x31796d0` que escriba el código interno + strings UI.
- **Datos de color** (lo que lee el packer, vía `imaging_colour.rs`): matriz de color + matriz de croma + bandas
  de luma + una curva tonal. Opcional: selective-colour (`0xffd08100`) y/o un LUT 3D nuevo.
- **MVP sin LUT:** matriz de croma + bandas de luma + curva tonal + matriz de color → el emulador reproduce el
  *look* (error medio Y 1.6–2.6/255). **Validar en el emulador XP5 antes de tocar firmware.**
- Pendiente para cierre total: (a) la rutina job-code→índice de tabla por-film, (b) el índice type→film del banco
  de 8 LUTs, (c) la correspondencia del enum interno `[x20+0x395c]` (huecos idx 2/4/6) con los IDs PTP.

## Color Chrome en video (Frente B — VERIFICADO) — VEREDICTO: gate de SOFTWARE
- **Qué es:** parámetro escalar de 3 niveles (Off/Weak/Strong, PTP `0xd029`; Blue `0xd030`). En el pipeline se
  realiza como etapa **selective_colour** (`0xffd08100`) / extra_colour (`0xffd07100` bit14) — una operación de
  **punto por píxel** sobre el par 4:2:2 (baja la luma según la croma; croma sin cambio). **Barata, no espacial.**
  Lo caro/espacial es el **grano**, no el color chrome.
- **Por qué no está en video (gate de pipeline, no HW):** el único productor del parámetro (`0x3179358`) se
  invoca **solo desde el camino still/RAW** (`reccfUsbRawGetDevelopParameter 0x3136528`, reccurfrm
  `0x3137028/0x3137368`). La ruta de grabación de video (`recmvrReccRoute 0x3185f4c` → `0x318a3c8`: RECC_RESZ,
  CREATE_VDC_IN_RAW, PPFP, IIFP) **no** llama a ese constructor; arma sus propios params + un **3D LUT**
  (`recmvGet3DLUTParamWorkArea 0x373be60`). El ajuste se guarda como `BKUP_STILLCOLOR_CHROME` (solo foto).
- **Sin tope de HW:** en 4K/6K el frame ya se revela por el **mismo RIFP** (`CREATE_VDC_IN_RAW`/`RECC_RESZ`); no
  hay evidencia de límite de throughput contra la etapa de croma.
- **Cómo habilitarlo (INFERIDO — verificar en banco):** en 4K/6K, extender el build de params de movie
  (`0x318a3c8` PPFP/IIFP) para que lea el ajuste Color Chrome y emita los registros de selective_colour/
  extra_colour como hace el still; **o** bakearlo en el 3D LUT de movie si su generador se amplía. En FHD (modos
  YC) el frame llega al encoder ya como YC sin develop RIFP de color → requeriría enrutar por un paso develop/
  3D-LUT YC (cambio mayor).
- Reserva de rigor: verificado el gate de pipeline y que el operador es barato; la **vía concreta de inyección**
  (y si el LUT de movie ya podría portar color chrome) es inferida.
