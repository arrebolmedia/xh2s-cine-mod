# look-preview — prototipo del LOOK (grano + halation) sobre foto

**Qué es:** post-proceso sobre una imagen YA revelada (PNG), para **decidir la estética**
de grano y halation. **No** es la implementación on-camera; es el prototipo del look.
La etapa on-camera (filtrado espacial inyectado por el mod en la ruta de foto) va aparte;
ver `docs/RE_GRAIN_HALATION.md`. El emulador valida la mecánica del grano autocontenido;
el halation debe calcular su propio blur (Clarity no está modelado).

## Uso
```bash
python3 -I halation_grain.py <foto.png> <outdir> <prefijo>      # 3 niveles halation + grano + combos
python3 -I gamma_sheet.py    <foto.png> <outdir>                # gama de 12 (halation+grano juntos)
python3 -I grain_grid.py     <foto.png> <outdir>               # rejilla grano: tamaño x cantidad
```
(Las salidas van a `out/`-style dirs; `.gitignore` excluye imágenes — no se versionan fotos de personas.)

## Set del mod — ELEGIDO (decisiones de Tony)

### Halation (por CONTORNO, no bloom global)
Método: máscara de altas luces → blur de dos escalas → **bleed = halo · (1 − máscara_suave)**
(el halo solo se derrama FUERA de la fuente brillante = anillo en el contorno) → tinte rojo/naranja
`(1.0, 0.26, 0.10)` → screen + aditivo. El rojo nace del borde brillo/oscuro, no lava las altas luces.
- **3 niveles elegidos** (sutil): L02 strength **0.55**, L03 **0.79**, L04 **1.04**; `thr_lo≈0.57`.

### Grano
Amplitud modulada por luma: `amp = (shadow_floor + (1−shadow_floor)·smoothstep(0.06,0.30,Y)) · mid`.
- **Sombras:** un pelín (`shadow_floor = 0.13`), no cero ni cargado.
- **Tamaños:** **Small** (coarse 1.0) y **Med** (1.8). *Big descartado (muy cargado).*
- **Niveles de cantidad (nuestros):** **suave 0.030 / medio 0.040 / fuerte 0.050**, cada uno en Small y Med.

Más flexible que el Grain Effect de fábrica de Fuji (roughness Off/Weak/Strong × size Small/Big).
