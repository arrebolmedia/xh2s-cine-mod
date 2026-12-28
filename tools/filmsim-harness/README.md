# filmsim-harness

Prototipa una **film simulation NUESTRA** sobre el **modelo de color puro** del
emulador openfugaku (`justjake/fujimod`), **sin cámara y sin bootear firmware**.

La idea de uso: "tomar una foto" (meter un paisaje/retrato), revelarla con la
sim BASE (PROVIA) y con la NUESTRA, y comparar el antes/después lado a lado.

## Qué hace

1. **Carga una foto** real como escena sRGB (PNG 8-bit).
2. **"Toma la foto"**: re-mosaica la escena al patrón **X-Trans** con la MISMA
   función del emulador (`xtrans::mosaic_line_cfa` + `Response::mosaic_lut`) y
   arma un `xtrans::Raw`. Es la vía fiel: cada sitio del sensor conserva solo su
   canal R/G/B según el CFA (re-mosaico, **no** captura de un sensor físico).
3. Construye la `ColourPath` **BASE** = plantilla PROVIA (bandas de luma del
   firmware, `imaging_colour.rs:59-73`) + matriz YCbCr BT.601.
4. Construye **NUESTRA sim**: BASE + más saturación (matriz de croma `0x5234`) +
   curva de tono con más contraste; y una variante con **LUT 3D teal-orange**.
5. Revela cada una con `develop_422_line` → YCbCr 4:2:2 → RGB → PNG.

Salidas (en `out/`):

- `foto_base.png` — sim BASE (PROVIA)
- `foto_custom_sat_curve.png` — NUESTRA sim por registros (croma + curva)
- `foto_custom_lut.png` — NUESTRA sim por LUT 3D

## Requisito: checkout del emulador al lado (solo lectura)

El harness usa los crates del emulador como **path dependency** (no copia su
código). El checkout debe existir en:

```
../../../fuji/openfugaku-tools        (relativo a este crate)
```

Es decir `/home/user/fuji/openfugaku-tools` con la estructura por defecto.
**La ruta puede variar**: si tu checkout está en otro sitio, ajusta las dos
líneas `path = ...` de `Cargo.toml` y, si hace falta, la ruta por defecto de la
foto en `default_scene()` de `src/main.rs`.

> `Cargo.lock` se sembró desde el `Cargo.lock` del emulador para fijar las MISMAS
> versiones que usa su CI (resolver fresco rompía la compilación de un crate
> transitivo). Si cambias el checkout, puede que necesites volver a copiarlo.

## Uso

```bash
cargo run --release                 # usa la foto por defecto del emulador
cargo run --release -- --input /ruta/a/tu/foto.png
```

- La foto por defecto es el *default-scene* del emulador (paisaje "Elogio del
  Horizonte, Gijón", X70), en `apps/web/src/engine/assets/default-scene.png`.
- Se reescala a ≤ 1024 px de ancho y se recorta a múltiplo de 6 (tile X-Trans).
- Entrada: **PNG 8-bit** (RGB/RGBA/gris). Para JPG, conviértelo a PNG antes.

## Cómo se define "nuestra sim" (dónde iterar)

Todo vive en `src/main.rs`:

- **Por registros** — `custom_sat_curve_words()`:
  - saturación: factor `k` sobre la matriz de croma `0x5234/0x5238`
    (diagonal `m00=m11=k`, unidad `0x400`).
  - contraste: `contrast_s_curve(amount)` escribe las 3 curvas de tono
    (`CURVES = [0x4224, 0x4264, 0x42a4]`), switch `0x4200` bit 16. Para un
    *color-shift* por canal, usa curvas distintas por `CURVES[]`.
  - la plantilla PROVIA base está en `provia_template_words()` (gains, BT.601 y
    las bandas de luma `0x5258`).
- **Por LUT 3D** — `teal_orange()` + `teal_orange_lut_bytes()`: genera un
  `FilmLut` (17³, layout de 8 bancos 12-bit) y se adjunta con `.with_lut(...)`.
  Toca `k` (fuerza del split teal/orange) y `sat`.

Los empaquetadores de "words" (`set_matrix`, `set_curve`, `set_luma_bands`)
replican el layout exacto que leen los decodificadores de `ColourPath::from_words`.

## Límite (importante)

Este harness valida **COLOR**: demosaico, matriz de color/YCbCr, curvas de tono,
matriz de croma, bandas de luma y LUT 3D. **No** modela grano, reducción de
ruido, sharpening ni Clarity.

## No toca el firmware ni el repo ajeno

Solo lee los crates del emulador vía path-dependency. No modifica ni redistribuye
código de terceros. Las salidas y `target/` están en el `.gitignore` del repo.
