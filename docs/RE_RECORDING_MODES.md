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

## 120fps sin recorte → probable TOPE DE HARDWARE
- Mecanismo (VERIFICADO): fps = line-length × frame-length al clock del sensor. Las filas de
  120000 mfps **siempre** usan line-length corto (6606/4468/6952 clk); el line-length máximo
  (53764 clk) solo alcanza ~18-40 fps → compromiso de ancho de banda de lectura.
- Pipeline (INFERIDO): ancho completo a 120p ≈ **2.6 Gpix/s** (~2× el modo full-width más rápido
  embarcado, 4K60 ~1.33 Gpix/s). El recorte 1.29× de los modos 120/240 reduce el área justo para
  caber bajo ese techo. El encoder no es el límite (ya hace 4K120 en recorte).
- El **emulador no puede arbitrar** esto: no modela el fast-readout ("Its fast readout is not
  decoded"); pixel_clock_hz es parámetro libre. El veredicto sale del driver del sensor, no del emulador.
- **Pendiente para cerrar:** decodificar el registro de modo de lectura (reg 0x01) y la ventana
  física por cada fila de 120000 mfps → distinguir recorte vs binning de ancho completo.
