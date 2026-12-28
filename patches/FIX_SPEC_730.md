# X-H2S 7.30 — Spec de parches AF (Fix 1 + Fix 2), re-derivado y verificado

Objetivo: mod limpio sobre **7.30** (cámara de Tony en 7.30; vehículo/emulador abiertos
soportan 7.30). Solo los dos fixes de AF, sin nada de fujimodcine/CINE.

- DAT 7.30: `FWUP0027.DAT`, sha256 `87c566c1…b13f731b`, 110,302,568 B (de los archivos de Tony;
  Fujifilm ya solo sirve 7.31).
- Streams method4 (XOR 0xff + LZ) decodificados y verificados contra `catalog/.../7.30/xp5-boot/streams.toml`:
  - stream_00 (OS, lenscom): dat_off 0x300274, VA base **0x1421000**, sha `a32a90b7…` ✅
  - stream_01 (app, tarea AF): dat_off 0x840274, VA base **0x2cca000**, sha `86c8c9f0…` ✅

> ⚠️ Lo que está verificado es la **codificación y ubicación** de los parches sobre 7.30.
> El **efecto de AF** NO es validable en emulador (openfugaku no modela foco) ni quedó cerrado
> en estático. Solo se prueba el arranque; el efecto real = cámara/Ghidra.
>
> ⚠️⚠️ **CAVEAT FUERTE sobre Fix 1 (re-mapa de AF, ver docs/RE_AF.md):** el NOP vive en el handler de
> medición AF (msg 0x17dd, VA 0x3448360). **La polaridad del `b.eq` contradice la etiqueta "no descartar":**
> en este sitio, el NOP podría **forzar la ruta de descarte** (lo opuesto a lo que sugiere el nombre).
> NO asumir que Fix 1 "mejora el AF" — eso sería atribución sin evidencia. Confirmar en cámara/Ghidra
> antes de cualquier release.

---

## Fix 2 — Timing 36→32 ms (stream_00)  ✅ offsets IDÉNTICOS a 7.31

La función lenscom es byte-idéntica entre 7.30 y 7.31 en estos sitios.

| VA | file_off (stream_00) | reg | word viejo | word nuevo | bytes LE nuevos |
|----|----------------------|-----|-----------|-----------|-----------------|
| 0x17021fc | 0x2e11fc | w21 | 0x52919415 | 0x528fa015 | 15 a0 8f 52 |
| 0x17024a0 | 0x2e14a0 | w21 | 0x52919415 | 0x528fa015 | 15 a0 8f 52 |
| 0x17024c0 | 0x2e14c0 | w0  | 0x52919400 | 0x528fa000 | 00 a0 8f 52 |

movz #0x8ca0 (36000) → movz #0x7d00 (32000). Copia: `fw730_streams/stream_00_fixed.bin`
(diff = exactamente esas 3 palabras). sha parcheado `28fd18d0…`.

## Fix 1 — No descartar la medición tras mover el lente (stream_01)  ✅ gate CORRIÓ vs 7.31

El stream app cambió entre versiones: el gate está en **otro offset** que en 7.31 (era 0x77e504).
Re-localizado por firma estructural (ancla única `mov x5,#0x2cc; mov w4,#2; mov w3,#0x800` del
loop de invalidación), función idéntica instrucción por instrucción a la referencia 7.31.

| VA | file_off (stream_01) | word viejo | word nuevo | bytes LE |
|----|----------------------|-----------|-----------|----------|
| 0x3448360 | 0x77e360 | 0x540000e0 (`b.eq 0x344837c`) | 0xd503201f (`nop`) | 1f 20 03 d5 |

Copia: `fw730_streams/stream_01_fixed.bin` (diff = ese 1 word). sha parcheado `9a356f38…`.

---

## Estado del vehículo (abierto)
- Boot 7.30 validado en el emulador openfugaku (Unicorn) → live-view Movie mode completo. ✅
- Loader SD-boot-v2 XP5 (`sd-boot-v2-xp5-loader.generated.bin`, 40888 B) e intérprete de parches
  `FJMODP01` son open source (repo justjake/fujimod). El mod CINE (AF.part) es cerrado; no se usa.

## Pendiente
1. Construir la tarjeta: hornear los streams parcheados en una imagen 7.30 vía el intérprete
   FJMODP01 + loader abiertos (mapeo stream-decodificado → archivos de tarjeta).
2. Boot-validar la imagen PARCHEADA en el emulador (confirmar que los parches no rompen el arranque).
3. Prueba en cámara real (riesgo de brick; único modo de validar el efecto de AF).
