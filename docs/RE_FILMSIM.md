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

## Representación/almacenamiento de las sims (Frente A) — RE EN CURSO
Volvió stub en la 1ª pasada; re-corriendo con reintento robusto. (Cómo se define cada sim: tabla de parámetros
por-sim vs LUT; enum/IDs; estructura de datos; formato exacto para una sim nueva.)

## Color Chrome en video (Frente B) — RE EN CURSO
Volvió stub en la 1ª pasada; re-corriendo. (¿ColorChrome wired en la ruta de video o gate de UI? costo en 4K/6K;
gate-SW vs tope-HW.)
