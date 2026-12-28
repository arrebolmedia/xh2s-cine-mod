# X-H2S 7.49 — Spec de parches AF (Fix 1 + Fix 2)

Objetivo: replicar en la X-H2S los dos fixes de AF del X-S20 (subir mediciones ~15→24/seg).
Base de análisis: decompilación pública (ocf-archive) del firmware **7.49**.
Mapeo: stream_00 base VA `0x1421000`; stream_01 base VA `0x2cca000`; file_off = VA − base.

> ⚠️ Sin verificar en hardware. El emulador openfugaku NO modela el foco, así que
> ningún fix de AF se puede validar por emulación: solo en cámara real, con riesgo de brick.
> No hay aún vehículo de inyección para 7.49 (CINE/FujiMod son 7.30).

---

## Fix 2 — Timing del último comando cámara→lente (36→32 ms)  ✅ LOCALIZADO Y VERIFICADO

Toda la lógica vive en la función **`0x1701a10`** (stream_00, módulo lenscom).

Deadline (confirmado por desensamblado independiente):
```
0x17024a0  mov w21,#0x8ca0     ; 36000 us
0x17024a4  sub w21,w21,w0      ; margen = 36000 - transcurrido
0x17024ac  ldr w0,[x0,#0x238]  ; bandera global 0x2394238
0x17024c0  mov w0,#0x8ca0      ; 36000 us
0x17024c4  sub w0,w0,w1        ; margen2 = 36000 - transcurrido2
0x17024c8  cmp w0,w21
0x17024dc  str w1,[x0,#0x238]  ; latch de la bandera de decisión 0x2394238
```

### Parche recomendado (Opción 1 — mínima, = fix del X-S20): 3 sitios MOVZ #36000→#32000
| VA | file_off | reg | word viejo | word nuevo | bytes LE |
|----|----------|-----|-----------|-----------|----------|
| 0x17021fc | 0x2e11fc | w21 | 0x52919415 | 0x528fa015 | 15 a0 8f 52 |
| 0x17024a0 | 0x2e14a0 | w21 | 0x52919415 | 0x528fa015 | 15 a0 8f 52 |
| 0x17024c0 | 0x2e14c0 | w0  | 0x52919400 | 0x528fa000 | 00 a0 8f 52 |

Copia parcheada verificada: `stream_00_fix2_opt1.bin` (diff = exactamente esas 3 palabras).

### Opción 2 (NO recomendada): encoger toda la ventana a 32 ms
Requiere además tocar los `cmp #0x8c9f` (0x1702374, 0x1702868), los `msub #36000`
(0x1702394, 0x1702888), el wrap-add +36000 (0x17023a0) y **recalcular la magia de
división** (0x7482296b / asr #46 = ÷36000 → ÷32000). Invasivo y propenso a error.

### ⚠️ Efecto end-to-end NO cerrado en estático (corrección tras trazado del consumidor)
- Las globales `0x2394238`/`0x2394234` son **latches de muestreo** internos a `0x1701a10`
  (único punto de acceso en todo el binario), **no** una bandera de decisión que lea un
  transmisor. La premisa "quién lee la bandera → transmite" queda **refutada**: nadie la lee fuera.
- El resultado del margen se **consume localmente** y se propaga por campos de la struct de
  contexto `0x2394000` (0x14/0x18/0x1c/0x48/0x120/schedulers 0x98…0xd8/posiciones 0x92/0x94/0x96),
  no por esas globales.
- El write físico al lente está tras un **callback indirecto** (`blr x2`) en la tarea `0x1708e54`;
  `0x1703cd8` es un formateador/logger, no el bus. `0x17ba9c8(0x8a3b)` es lectura de registro por
  ID (plausible contador de cuadro, no probado).
- **Conclusión:** la codificación del parche está verificada y `0x1701a10` es el único sitio con
  la matemática de 36000; pero probar que adelantar a 32000 realmente adelanta el comando al lente
  necesita **Ghidra** (análisis de toda la familia `0x16f_/0x171_/0x172_` sobre la struct
  `0x2394000`), el **emulador** (tiene `emulator-parts-lens`), o **trazado en cámara**.

---

## Fix 1 — Dejar de descartar la medición cuando el lente se movió  ✅ GATE LOCALIZADO Y VERIFICADO

El descarte está en el **productor** (bucle de tarea AF `FUN_03447dec`, handler msg `0x17dd`),
NO en el consumidor (`0x03448ba0` solo compensa). Desensamblado verificado:

```
0x3448500  cmp  w1,#2                ; estado lente/AF (_DAT_04b16a88+0x169a0)
0x3448504  b.eq 0x3448520            ; estado==2 -> evalúa descarte ; !=2 -> conserva
  ... gate: contador DAT_04b16a28==0, modo (+4)∈{0,7} ...
0x34485c4  b.le 0x3448508            ; |defocus| <= reg(0x10ba1)*100 -> CONSERVA
0x34485c8  b    0x344854c            ; si no -> DESCARTA
0x3448578  str w4,[x2,#0x1c]         ; punto[1..5].valido = 2  (invalida)  ← única escritura
0x3448584  str w3,[x0,#0x38]         ; punto[1..5].campo   = 0x800         ← única escritura
```
Las dos `str` del loop son las ÚNICAS escrituras directas de invalidación al buffer global
`_DAT_04b16a98`. Al cumplirse el gate, tira los puntos 1–5 y fuerza el contador de consumo a 6.

### Parche recomendado: NOP de 1 instrucción
| VA | file_off | word viejo | word nuevo | bytes LE |
|----|----------|-----------|-----------|----------|
| 0x3448504 | 0x77e504 | 0x540000e0 (`b.eq 0x3448520`) | 0xd503201f (`nop`) | 1f 20 03 d5 |

Con estado==2 ya no salta a la evaluación de descarte: cae a `0x3448508`, el mismo punto al
que van las otras ramas "conservar" (`cbnz` y `b.le`). Resultado: nunca descarta.
Copia parcheada verificada: `stream_01_fix1.bin` (diff = 4 bytes exactos en 0x77e504).

Alternativas: `b.le 0x34485c4`→salto incondicional (conserva aun con defocus grande), o NOP
de las dos `str` (0x77e578, 0x77e584). El NOP en 0x77e504 es el más limpio.

### ⚠️ Caveat honesto (importante)
- **Mecánica confirmada** por dos análisis independientes: éste es el único sitio que escribe
  invalidaciones al buffer AF, gateado por estado de lente==2.
- **NO está probado estáticamente que "estado 2" == "lente físicamente en movimiento"**, ni que
  este gate explique exactamente el 23–27% por-cuadro (un primer análisis lo leyó como un
  rechazo raro de arranque de servo; éste como el descarte real). La frecuencia depende de cada
  cuánto se resetea el contador `DAT_04b16a28` a 0, que no se ve estáticamente.
- El **emulador NO lo resuelve** (no modela AF/paf). El 23–27% es **verificable solo en cámara**.
- Un segundo análisis independiente confirmó que el **cálculo de fase es HW/DSP** (etapa `recbfCalcPhase`,
  bloque ISP `0x06023000`, no ARM) y que **no hay otro rate-gate más simple en ARM**: `0x77e504` es la
  única palanca de descarte ARM parcheable.
- Dato de fase crudo (correlación PDAF en `+0x11cac`) viene del sensor/DSP fuera del ARM; pero
  la DECISIÓN de descarte está entera en este binario y es parcheable aquí.
