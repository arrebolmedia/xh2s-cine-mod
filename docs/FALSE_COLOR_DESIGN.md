# False color X-H2S 7.30 — diseño de la escala (independiente de la vía)

Mapea el luma del live-view a colores de advertencia de exposición. No toca la imagen
grabada: es overlay de monitor.

## Escala de luma
- Live-view Y = 8-bit **range limitado** (16..235). HW zebra usa luma de **10 bits** (64..940).
- IRE → y10 (limitado): `y10 = 64 + IRE/100 * 876`  (IRE 0 = 64, IRE 100 = 940).

## Bandas (estilo Blackmagic/ARRI, las útiles para video de boda)
| Zona | IRE | y10 | Color | Para qué |
|------|-----|-----|-------|----------|
| Clip altas | ≥99 | ≥931 | **Rojo** | Luces quemadas (vestido, cielo) |
| Casi-clip | 94–99 | 887–931 | **Amarillo** | Un paso antes de quemar |
| Piel clara (key) | 52–56 | 520–554 | **Rosa** | Exposición de rostro caucásico |
| Gris medio 18% | 38–42 | 397–432 | **Verde** | Punto de exposición neutra |
| Casi-negro | 2–8 | 82–134 | **Azul** | Sombras al borde de perder |
| Clip bajas | <2 | <82 | **Morado** | Negro aplastado |
| resto | — | — | sin color (imagen normal) | — |

## Dos implementaciones (según lo que confirme el RE en curso)

### A. HW-zonas (MVP, barato) — bloque zebra/highlight por plano picture
- Cada grupo picture tiene: 1 banda (min_y10/max_y10 en +0x38) + 2 colores de reemplazo (+0x3c/+0x40).
- Con ~4 grupos picture por banco → **~4 zonas** (o hasta 8 colores si se usan los 2 por grupo).
- Prioridad de zonas para el MVP (las 4 que más sirven):
  1. **Rojo** clip altas (y10 ≥ 931)
  2. **Amarillo** casi-clip (887–931)
  3. **Verde** gris medio (397–432)
  4. **Azul** casi-negro (82–134)
- Colores de reemplazo en YCbCr 10-bit (rango limitado):
  - Rojo:    Y≈250  Cb≈410  Cr≈960
  - Amarillo:Y≈900  Cb≈44   Cr≈560
  - Verde:   Y≈650  Cb≈170  Cr≈100
  - Azul:    Y≈280  Cb≈960  Cr≈410
  (valores a afinar contra el compositor real; se validan en emulador por PNG.)
- Ventaja: acelerado por HW, sin barrido CPU, riesgo bajo. Límite: pocas zonas, bandas duras.

### B. OSD-SW (full-band, rico) — LUT luma→color en el plano OSD (BGRA8888)
- Cada frame: leer plano Y del live-view (4:2:2, Y en bytes alternos), indexar una LUT de 256
  entradas → escribir BGRA en el plano OSD, por bloque (p.ej. 2×2 o 4×4) para ahorrar.
- Da la escala completa de 6 bandas (arriba). Más cómputo; presupuesto a medir vs waveform (~25ms).
- Ventaja: escala IRE completa y configurable. Costo: barrido por CPU cada frame.

## Validación en emulador (ambas vías)
`fujimod-emulator open --camera <xh2s 7.30> --picture rampa_luma.bmp --frame-dir /tmp/fc`
→ comparar el PNG del monitor con el mapa esperado. Una rampa de luma 0→100% prueba todas las bandas.

## Nota de alcance
El MVP razonable es **A (HW-zonas, 4 zonas)**: funcional, barato, validable ya. B queda como
extensión si se quiere la escala IRE completa.
