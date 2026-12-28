# RE — Modos de grabación (X-H2S 7.30): 4K open-gate y 120fps sin recorte

No hay una "tabla de modos" monolítica: el firmware compone el modo en runtime desde varias
tablas separadas. Mapeo VA→offset anclado en recbf (stream_01 0x3732bf8).

## Tablas relevantes (VERIFICADO)
- **Drive/timing del sensor** — stream_01 0x3a25d80 (filas 32 B): line-length (clk), frame-length
  (líneas), fps (milli-fps). Llega hasta 480000 mfps (480 fps).
- **Lista de frame-rates** seleccionables — stream_01 0x3725340 (20000…320000 mfps).
- **Tamaños de imagen still** — stream_01 0x3745a40: L = **6240×4160 3:2** (open-gate área completa), 6240×3512 16:9.
- **Geometría de lectura de área completa** — stream_01 0x37806b0: activo 6240×4160 sobre ráster 6300×4308.
- **Buffers de salida 4K** — stream_01 0x3aee0f8 (3840×2160, 16:9).
- **Timings HDMI/CEA** — stream_00 ~0x1cb6d00..0x1cb9500 (4K 24/25/30/50/60, DCI; entradas 120/240…).
- **Rejilla de capacidad del reescalador** — stream_00 0x1f3f0b0: incluye **3840×2560 (4K 3:2)**.

## 4K open-gate → probable GATE DE SOFTWARE (~30p)
- La parte difícil (lectura de área completa 6240×4160 3:2) **ya existe y corre** — es el mismo
  readout del 6.2K open-gate.
- El scaler soporta explícitamente **3840×2560 (3:2)** (0x1f3f0b0). Un 4K 3:2 sería un reescalado
  RESZ de esa misma lectura + una entrada en la tabla de modos + perfil de códec. **Sin cuello nuevo**.
- Evidencia del gate: 3840×2560 aparece **solo** en la rejilla del scaler, no como modo de grabación
  ofrecido (ausente de 0x3aee0f8 / HDMI). Ausencia = no listado → lado software.
- Límite heredado: el fps del propio open-gate (la cadena ya sostiene 6.2K 3:2 ~30p, carga mayor que un 4K-3:2).
- **Pendiente:** confirmar throughput de ISP-resize y encoder a esa geometría/fps.

## 120fps sin recorte → TOPE DE HARDWARE (VERIFICADO, cerrado)
- La ventana activa del modo alta-velocidad es **4824×2716** — recorte horizontal real **1.29×**
  (6240/4824=1.29), no las 6240 columnas del open-gate/6.2K. VERIFICADO en la tabla de ventanas por
  modo stream_01 VA **0x37806b0** (records 40B, 5º subrect = área activa; consumidor 0x3296bd0 confirma
  stride 0x28 con índice = w21; selección mode→0x3ad89d0[+4]→ventana; el escritor del command-block del
  sensor 0x343fd8c vuelca frame/line-length en +0x194/+0x198 desde el estado de modo vivo 0x3022ebc).
- **Ancho de banda** (aritmética verificada sobre la geometría de ventana × fps estándar):
  - 120p recorte real: 4824×2716×120 = **1.57 Gpix/s**.
  - 6.2K60 (full-width más rápido embarcado): 6240×3512×60 = **1.32 Gpix/s**.
  - Hipotético 6.2K full-width @120p = **2.63 Gpix/s** (+67% sobre el recorte-120p, +100% sobre 6.2K60);
    open-gate @120p = 3.12 Gpix/s.
  El recorte 1.29× quita píxeles en proporción 1.29²≈1.67 — justo para duplicar fps bajo un techo de
  lectura de ~1.5 Gpix/s. Firma de **tope de ancho de banda de lectura**, no de un límite arbitrario.
- El **emulador no arbitra** (no decodifica el fast-readout; pixel_clock_hz libre). El veredicto sale
  de la geometría del driver, no del emulador.
- **Matiz "software":** existe internamente una ruta de **FOV completo por binning 2:1** (ventanas de
  3120 columnas = 6240/2, mismo X) que daría un 120p de ángulo completo pero más **blando**; Fuji no la
  expone como modo 120p. Eso sería decisión de producto, no imposibilidad física. El 120p a resolución
  **plena** sí es tope-HW.
- Corrección de rigor: las etiquetas de columnas de la tabla DRIVE 0x3a25d80 (f1=line-length, "53764
  máx", etc.) de un análisis previo **NO se sostienen** (u[1] no es monótono con fps); el veredicto NO
  depende de ellas — sale de la geometría de ventana (0x37806b0) × fps.
