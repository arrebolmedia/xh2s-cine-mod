# RE — Subsistema AF (X-H2S 7.30)

Interés central del mod ("CINE AF"). Todo en stream_01 (app, VA base 0x2cca000) salvo nota. Solo lectura.

## Mapa (VERIFICADO)
- **af_task_main @ VA 0x3447c48** — pump ThreadX; bloquea en cola/mailbox **0x65** (recv vía 0x17eeee8),
  despacha por códigos de 16 bits 0x17d0–0x17e0:
  - 0x17d0/0x17d1 snapshot de estado → ctx+0x34a8; 0x17d4→0x34480fc; 0x17d7→0x34481a8;
    0x17d8 (state=3 → ctx+0x33e8); 0x17d9→0x3448190; **0x17dd→0x3448324 (MEDICIÓN/defocus — aquí vive Fix1)**;
    0x17df→0x3448428; 0x17e0→callback en ctx+0x3488.
- **AF context — base VA 0x4b13620** (x19). Campos clave:
  - +0x3408 contador de descarte/hold de 1 byte (p.ej. =6 para soltar N cuadros).
  - +0x3460/+0x3468/+0x3478/+0x3488 sub-struct y punteros de handler.
  - ctx->[0x3468]+**0x169a0** = ESTADO AF (gated contra ==2). **Corrección:** es 0x169a0
    (`add x1,x0,#0x14,lsl#12` + `ldr w1,[x1,#0x29a0]` = 0x14000+0x29a0), **no** 0x149a0. Es un enum de
    **fase de servo {0,1,2,4,5}** (escrito por una única función ~0x3457a00 desde el paquete de resultado);
    ==2 = **fase de medición activa**, no un flag "lente en movimiento".
  - slot de medición (stride 0x2cc, base = ctx->[0x3478]): **+0x2c = valor que consume el agregador**;
    +0x2e = defocus signed-16 (lo lee el predicado del handler); +0x1c/+0x38 = flags de validez
    (`+0x1c<=1` = válido; la invalidación escribe +0x1c=2 y +0x38=0x800, y **no** toca +0x2e).
- Umbral de **plausibilidad** de defocus (NO de "aceptación/consumo"): param **0x10ba1** ×100 vs |defocus|.
- **Consumo real de la medición (pub/sub, desacoplado del gate):** el handler publica **msg 0x17e6** →
  **FN_E 0x344e734** → agregador **FN_AGG 0x344bcb4**, que descarta todo slot con `+0x1c>1` y lee la
  medición en **+0x2c**; el productor (0x344b930) publica slots frescos con +0x1c=0.
- Invalidación/hold tras medición implausible: contador en **ctx+0x3408** (=6) + invalidación de slots.
- Ajustes AF por el dispatcher GET/SET por ID (0x14535ec / 0x14535c4).

## ✅ Fix1 — polaridad CORREGIDA (mecanismo = conservar; efecto neto = solo cámara)
- Fix1 = NOP en **VA 0x3448360** (file_off 0x77e360): el `b.eq` que enruta STATE==2 a la sub-rama de
  evaluación de medición / invalidación.
- **Polaridad (VERIFICADO; panel adversarial 2027-01, 9 agentes sobre el binario):** la lectura anterior
  ("el NOP fuerza el descarte") estaba **INVERTIDA**. El bloque de invalidación vive **DENTRO** de la rama
  STATE==2 que el NOP **se salta**; el fall-through (0x3448364) solo hace hold++ y sale. Por tanto el NOP
  **elimina** la invalidación (mecanismo = *conservar* mediciones), **no** la fuerza.
- **`0x34483f4` NO "acepta/consume" la medición:** es solo un **predicado de plausibilidad** (`ldrsh +0x2e`,
  |defocus| vs param 0x10ba1×100, sin store ni forward) que enruta a salir o a invalidar. El consumo real
  es el agregador FN_AGG 0x344bcb4 (vía msg 0x17e6), desacoplado del gate.
- **Detalles verificados:** el loop de invalidación corre **5 iteraciones (slots 1..5; el slot 0 nunca se
  invalida)**, escribe +0x1c=2 y +0x38=0x800, y **no** toca +0x2e.
- **Efecto neto sobre el AF = NO decidible en estático** (2/3 jueces; el tercero lo da como "conserva" pero
  admite que la valencia es dinámica). La invalidación que el NOP quita es un **filtro de outliers**
  (|defocus| grande / fase equivocada): conservar esas mediciones puede **subir** mediciones/s (encaja con
  el dato público 15.9→20.1, descartes 23-27%→0) **o** meter hunting/overshoot. El emulador no modela foco.
- **Acción:** el NOP es boot-safe y está bien puesto — **dejarlo como está, NO re-apuntarlo**. NO afirmar que
  "Fix1 mejora el AF": eso solo lo decide una **prueba A/B en cámara** (Fix1 solo, sujeto en movimiento).
- **Residual estático:** queda sin cerrar del todo si los flags invalidados llegan al selector (un juez lo
  confirma vía SLOT=*(ctx+0x3478); otro no pudo). No cambia la recomendación.

### Reporte externo (DATO, no verificación) — conflicto RESUELTO
- **Fuente:** video de YouTube de `edvardrants`, "Fujifilm autofocus is getting fixed, but not by Fuji".
  Relato de un creador sobre mods de terceros; **no es verificación nuestra**.
- *Fix1 (medición):* el video dice "la cámara ya TIENE la medición y la TIRA porque el lente se movió; el
  fix hace que **NO la tire**." **Cuadra con la polaridad ya corregida:** mecanismo del NOP = *conservar*
  (no tirar). El *conflicto* anterior (creíamos que el NOP forzaba el descarte) era por nuestra lectura
  invertida; ya resuelto a favor de la dirección del video. El *efecto neto* sigue siendo solo-cámara.
- *Fix2 (timing):* el video lo describe como ajuste de timing (36→32 ms). **REFUTADO:** ese `MOVZ
  #36000→#32000` **no** es timing — 36000 = **360.00° en centigrados** de la tarea `levelsens` (nivel
  electrónico), probado 3 formas (módulo-36000 por recíproco 0x7482296b; wrap +36000 si <0; reflexiones
  360−ángulo de atan2 sobre acelerómetro de 3 ejes). Parchearlo corrompería el horizonte, no el AF. Ver
  `patches/FIX_SPEC_730.md` y `mod/patches.json` (fix2_timing = refuted). **No shippear.**

## Nota de herramientas
- `tools/verify_fix1.py` y `tools/find_fix1.py` **reescritos para 7.30** (verificación de bytes, sin capstone): gate en file_off 0x77e360 (VA 0x3448360), ancla `mov x5,#0x2cc;mov w4,#2;mov w3,#0x800` única en 0x77e3b8, gate = ancla−0x58.

## Dónde actuaría un mod de AF
El task 0x3447c48 + el context 0x4b13620 son el punto de entrada. Palancas plausibles (a validar en cámara):
umbral de defocus (0x10ba1), contador de hold (ctx+0x3408), y el gating de estado. Cualquier cambio de
comportamiento de AF debe verificarse en cámara: ningún método estático ni el emulador lo prueban.
