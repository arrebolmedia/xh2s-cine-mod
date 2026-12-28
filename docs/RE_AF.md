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
  - ctx->[0x3468]+0x149a0 = ESTADO AF (gated contra ==2).
  - slot de medición: +0x2e = defocus signed-16; stride 0x2cc; +0x1c/+0x38 campos de invalidación por slot.
- Umbral de aceptación de defocus: param **0x10ba1** ×100 vs |defocus|.
- Invalidación/hold tras mover la lente: contador en **ctx+0x3408**.
- Ajustes AF por el dispatcher GET/SET por ID (0x14535ec / 0x14535c4).

## ⚠️ CAVEAT sobre Fix1 (el parche núcleo del mod limpio)
- Fix1 = NOP en **VA 0x3448360** (file_off 0x77e360): el `b.eq` que enrutaba STATE==2 al bloque de
  evaluación de medición / invalidación post-move.
- **La polaridad del branch CONTRADICE la etiqueta "no descartar":** el NOP, en este sitio, **fuerza la
  ruta de descarte**, lo opuesto a lo que sugiere el nombre. El efecto real sobre el AF **NO es demostrable
  estáticamente** y el emulador no valida foco.
- **Acción:** confirmar en cámara (o en Ghidra con más contexto) ANTES de shippear. No dar por bueno que
  Fix1 "mejora el AF" solo por el nombre — eso sería atribución sin evidencia.

### Conflicto de polaridad con un reporte externo (DATO, no verificación)
- **Fuente:** video de YouTube de `edvardrants`, "Fujifilm autofocus is getting fixed, but not by Fuji".
  Es el relato de un creador sobre mods de terceros; **no es verificación nuestra** y no se toma como tal.
- **Lo que describe el video, y cómo cuadra con nuestra RE:**
  - *Fix2 (timing):* "la cámara manda el último comando a los 36 de 42 ms del frame; adelantarlo a 32 ms
    hace que la respuesta entre en el frame; pasa de ~15 a 24 mediciones/s en 24fps." **Coincide exacto**
    con nuestro Fix2 (`MOVZ #36000→#32000` en stream_00; 42 ms = 1/24 s). Corroboración limpia.
  - *Fix1 (medición):* "la cámara ya TIENE la medición y la TIRA porque el lente se movió en ese frame;
    el fix hace que **NO la tire**." Ubicación coincide con nuestro sitio (STATE==2 = lente en movimiento).
- **EL CONFLICTO:** el video describe Fix1 como *evitar* el descarte, pero nuestra lectura estática dice que
  el NOP en 0x3448360 **fuerza** la ruta de descarte (ver arriba). Una de dos: (a) nuestra polaridad está
  invertida (mala lectura del destino del `b.eq` / layout del bloque), o (b) la narración del video
  simplifica el flujo real. **Sin resolver**: exige trazar el flujo de control (desensamblado) y/o prueba
  empírica en cámara. Hasta entonces, el efecto de Fix1 queda INCIERTO en ambas direcciones.

## Nota de herramientas
- `tools/verify_fix1.py` y `tools/find_fix1.py` **reescritos para 7.30** (verificación de bytes, sin capstone): gate en file_off 0x77e360 (VA 0x3448360), ancla `mov x5,#0x2cc;mov w4,#2;mov w3,#0x800` única en 0x77e3b8, gate = ancla−0x58.

## Dónde actuaría un mod de AF
El task 0x3447c48 + el context 0x4b13620 son el punto de entrada. Palancas plausibles (a validar en cámara):
umbral de defocus (0x10ba1), contador de hold (ctx+0x3408), y el gating de estado. Cualquier cambio de
comportamiento de AF debe verificarse en cámara: ningún método estático ni el emulador lo prueban.
