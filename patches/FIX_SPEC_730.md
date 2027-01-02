# X-H2S 7.30 — Spec de parches AF — Fix 1 (AF gate, polaridad corregida) · Fix 2 REFUTADO (no es AF)

Objetivo: mod limpio sobre **7.30** (cámara de Tony en 7.30; vehículo/emulador abiertos
soportan 7.30). Sin nada de fujimodcine/CINE. **Nota:** solo **Fix 1** resultó ser un fix de AF;
**Fix 2 fue REFUTADO** (es el ángulo del nivel electrónico, no timing de AF — ver abajo).

- DAT 7.30: `FWUP0027.DAT`, sha256 `87c566c1…b13f731b`, 110,302,568 B (de los archivos de Tony;
  Fujifilm ya solo sirve 7.31).
- Streams method4 (XOR 0xff + LZ) decodificados y verificados contra `catalog/.../7.30/xp5-boot/streams.toml`:
  - stream_00 (OS, lenscom): dat_off 0x300274, VA base **0x1421000**, sha `a32a90b7…` ✅
  - stream_01 (app, tarea AF): dat_off 0x840274, VA base **0x2cca000**, sha `86c8c9f0…` ✅

> ⚠️ Lo que está verificado es la **codificación y ubicación** de los parches sobre 7.30.
> El **efecto de AF de Fix 1** NO es validable en emulador (no modela foco) ni quedó cerrado en estático.
> Solo se prueba el arranque; el efecto real = cámara.
>
> ✅ **Fix 1 — polaridad CORREGIDA (panel adversarial 2027-01, ver docs/RE_AF.md):** la lectura vieja
> ("el NOP fuerza el descarte") estaba **INVERTIDA**. El bloque de invalidación está DENTRO de la rama
> STATE==2 que el NOP se salta → el NOP **elimina** la invalidación (mecanismo = *conservar* mediciones).
> `0x34483f4` es un predicado de plausibilidad (sin store), no un consumidor. El efecto neto sobre el AF
> sigue siendo **solo-cámara** (la invalidación es un filtro de outliers: conservar puede ayudar o meter
> hunting). Dejar el NOP como está; **no** re-apuntarlo. NO afirmar "mejora el AF" sin A/B en cámara.
>
> ❌ **Fix 2 — REFUTADO (NO es un fix de AF):** `MOVZ #36000→#32000` toca el ángulo del **nivel
> electrónico** (`levelsens`), no el timing de AF. 36000 = 360.00° en centigrados. **No aplicar.**
> Registro conservado abajo solo para no repetir la mala atribución.

---

## Fix 2 — ❌ REFUTADO: NO es timing de AF, es el ángulo del nivel electrónico (stream_00)

**NO APLICAR.** 36000 (0x8ca0) = **360.00° en centigrados**, el módulo de wrap del ángulo del nivel
electrónico (tarea `levelsens`, string VA 0x1c2f4c0), no un valor de timing. Probado 3 formas: módulo-36000
por recíproco 0x7482296b + asr #46; `if(ángulo<0) ángulo+=36000`; reflexiones `360−ángulo` de atan2 sobre un
acelerómetro de 3 ejes. Exactamente **5** sitios movz #36000, todos en ese código de ángulo; ninguno toca un
timer. Parchear 36000→32000 corrompería el horizonte del nivel, **no** cambiaría el AF. El byte-flip de abajo
queda **solo como registro** de la mala atribución (NO montar).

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

**Mecanismo (corregido, ver docs/RE_AF.md):** el NOP **elimina** la invalidación de la rama STATE==2
(estado = `*(ctx->[0x3468]+`**`0x169a0`**`)`; loop de invalidación = **5 iteraciones, slots 1..5, slot 0
intacto**). `0x34483f4` es un predicado de plausibilidad, **no** un consumidor de medición. El byte/sitio es
correcto y boot-safe; **dejarlo como está, no re-apuntar**. Efecto neto en AF = **solo-cámara** (A/B Fix 1 solo).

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
