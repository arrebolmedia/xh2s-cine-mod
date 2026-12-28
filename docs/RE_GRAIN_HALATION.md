# RE — Grano selectivo por luma y Halation (X-H2S 7.30)

Ambas tocan la **imagen revelada** (pipeline develop/RIFP), no overlay de monitor. El emulador
**no modela grano/ruido** (`imaging_colour.rs:136`), así que el EFECTO solo se valida en cámara;
la matemática de color (tinte, bandas) sí se razona parcialmente contra el modelo de develop.

## Pipeline de develop (VERIFICADO)
- Tabla de procesos **recbf** en stream_01 0x3732bf8 (filas stride 0x40, campo code en +0x14).
  128+ etapas: SHARW (sharpen), CNVYC/POSTYC (ConvertToYC/PostYC), MIXYC, Clarity CL*, AdvFilter AF*.
  **Ninguna etapa de grano/ruido** en la lista.
- Grano de fábrica = **parámetro de develop** (hermano de FilmSimulation/Sharpness/ColorChrome),
  aplicado por el bloque **RIFP por hardware**. Símbolos `reccfSetDevelopParaGrainEffect` /
  `reccfGetDevelopParaModeGrain`. **Corrección verificada esta sesión:** las VAs `0x373ae20` / `0x373b0e8`
  son los **literales del NOMBRE del símbolo** (strings en stream_01), NO los cuerpos de función.
  Ajustes UI: UI_SETP_GRAIN=262, _SETTING=261, _SIZE=263, RAW_DEV_GRAIN=2353 →
  **roughness Off/Weak/Strong × size Small/Big** (= los params reales del Grain Effect de Fuji).
  **No** hay grano en la ruta de video (recmv*; solo recmvbkTimeNoiseReduction).
- Mapa de luminancia por pixel: `recbfClarityCreateLuminanceMap` (CLYMAP E125). (VA `0x3518252` = string del nombre del símbolo, no el cuerpo.)
  Registros develop RIFP base 0xffd02000; luma bands 0xffd07258; luma low-pass 0xffd07100 bit8.

## Halation (foto) → FACTIBLE-FIRMWARE (la más realista)
- El firmware **ya tiene** la maquinaria: cadena **Clarity** = mapa de luminancia (E124) →
  blur piramidal (ReszShrink/MixExpand) → SynthesisFilter → MIX (composición con pesos), con una
  **LUT de intensidad** ya armada (`recfClarityStill`) y área de buffer dedicada (`recfGetMemAreaClarity`).
- Camino mínimo: aislar altas luces con el mapa de luminancia → teñir rojo/naranja en croma del
  plano de baja frecuencia → componer con MIX → escalar por la LUT (= **selector de intensidad casi gratis**).
- Riesgo medio: añadir stage de tinte + pase de composite + item de menú.
- Anclas para el hook: worker Clarity VA 0x3117db4, recfResizeClarity.
- **Video:** tope-HW (Clarity es solo-foto; no hay hook en la ruta de película; multi-pase a rate de grabación no demostrado).

## Grano selectivo por luma (foto) → FACTIBLE-CON-RESERVAS
- No existe primitiva de ruido/dither en los registros del develop (solo un low-pass de luma, lo
  contrario del grano). Dos rutas:
  - **R1:** si el stage de grano HW expusiera un campo de ponderación por banda de luma → cambio
    trivial de parámetro. **No se halló tal campo** (indeterminado sin volcado de registros en cámara).
  - **R2 (recomendada):** desactivar el grano HW y añadir una **etapa recbf CPU nueva** (tipo
    recbfPostYC) que sume una textura de ruido con amplitud **modulada por luma**. El gate "solo
    altas/medios, no sombras" es trivial (máscara por banda de Y, estilo luma bands 0xffd07258).
- Reservas: hay que **autorar la textura de grano**; el efecto **solo se valida en cámara**.
- **Video:** tope-HW (grano no está en la ruta de video; pase CPU por-pixel a 4K/6K no cabe).

## Diseño de implementación (foto) — RESUELTO

### Corrección de arquitectura (VERIFICADO)
- El worker de Clarity `0x3117db4` **no es CPU**: arma un bloque HW de 0x28 B y lanza la receta
  **RIFP `0x06024000`** con la LUT de intensidad (Clarity_buf+0x400). Opera **solo el plano LUMA**.
  Entradas CPU: `recfClarityStill 0x030f2164` (construye la LUT de 256 B) y el worker.
- La tabla **recbf (0x3732bc8, stride 0x40) es un MANIFIESTO de perfilado** (149 filas): el campo
  CODE +0x14 **no enruta a funciones** (0 construcciones del literal 0x06010600, sin switch code→funcptr).
  → **No** se agrega una etapa metiendo una fila (solo crea una etiqueta de profiling).

### Mecánica común a halation y grano (elegante): pasada CPU sobre el YC422 en DRAM
- Enganche: orquestador **`0x03163c74`**, justo tras el `ret` de `recfClarityStill` (**`0x03163d80`**).
  Ahí la CPU tiene el buffer YCbCr 4:2:2 accesible (el worker HW hace submit+wait bloqueante, timeout −1)
  y el resultado difuminado de Clarity queda en `ctx+0x2ea0`. Gate de modo develop en `ctx+0x3ee0`.
- Requiere **cache clean/flush** del rango DRAM antes de que la siguiente etapa HW lo lea.

### Halation (foto)
- Pasada `HAL(ctx)` que recorre el plano **croma** (un par Cb/Cr por cada 2 px, PairLaw verificado) y
  lo tiñe hacia rojo/naranja, ponderado por la **luma difuminada de Clarity (ctx+0x2ea0) = máscara de bloom**.
- Intensidad: develop-param nuevo `halation_strength` (paralelo al 0x0002101d de Clarity, leído en 0x030f21a4);
  reusa el constructor de LUT de `recfClarityStill` (plateau/rampa/pendiente). [param id = INFERIDO]
- Para generar bloom con Clarity OFF: parchear el gate `0x03163cdc` (cbz) y usar blur = max(clarity, H). [INFERIDO]

### Grano selectivo por luma (foto)
- Pasada `recfGrainStill` como post-step del develop, tras ConvertToYC/PostYC (code 0x06010600), antes del
  empaquetado. Modelo a copiar: el orquestador Clarity 0x03163c74 (recfClarityStill → post-steps 0x030f96a8/0x030f200c).
- Opera **solo el plano Y** (8-bit); croma intacta. Lee geometría del descriptor (dims +0xc/+0x20/+0x24/+0x28).
- **Tile de ruido autorado** (no existe textura reutilizable; el grano de fábrica lo genera el RIFP): blue-noise
  int8 media cero, potencia de dos (p.ej. 128×128 = 16 KB).
- Curva **amplitud-vs-luma** = molde de la LUT de 256 B de `recfClarityStill` (strength firmado + develop-param).
  El "solo altas/medios, no sombras" **es** esa curva (gate por Y).
- Coexistencia: desactivar el grano HW de fábrica (`reccfSetDevelopParaGrainEffect 0x373ae20`) para no sumar dos.

### Reservas (honestas)
- El **punto exacto de registro** de la pasada post-step es **INFERIDO** (el modelo copiado sí está verificado).
- El **efecto solo se valida en cámara** (el emulador no modela grano ni Clarity); la matemática de color
  (tinte Cb/Cr, bandas) se razona contra `imaging_colour.rs` (chroma matrix 0xffd07234/38, luma bands 0xffd07258).
