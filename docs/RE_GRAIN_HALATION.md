# RE — Grano selectivo por luma y Halation (X-H2S 7.30)

Ambas tocan la **imagen revelada** (pipeline develop/RIFP), no overlay de monitor. El emulador
**no modela grano/ruido** (`imaging_colour.rs:136`), así que el EFECTO solo se valida en cámara;
la matemática de color (tinte, bandas) sí se razona parcialmente contra el modelo de develop.

## Pipeline de develop (VERIFICADO)
- Tabla de procesos **recbf** en stream_01 0x3732bf8 (filas stride 0x40, campo code en +0x14).
  128+ etapas: SHARW (sharpen), CNVYC/POSTYC (ConvertToYC/PostYC), MIXYC, Clarity CL*, AdvFilter AF*.
  **Ninguna etapa de grano/ruido** en la lista.
- Grano de fábrica = **parámetro de develop**: `reccfSetDevelopParaGrainEffect` VA 0x373ae20,
  `reccfGetDevelopParaModeGrain` VA 0x373b0e8 (hermano de FilmSimulation/Sharpness/ColorChrome),
  aplicado por el bloque **RIFP por hardware**. Ajustes: UI_SETP_GRAIN=262, _SETTING=261, _SIZE=263,
  RAW_DEV_GRAIN=2353. **No** hay grano en la ruta de video (recmv*; solo recmvbkTimeNoiseReduction).
- Mapa de luminancia por pixel: `recbfClarityCreateLuminanceMap` VA 0x3518252 (CLYMAP E125).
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

## Pendiente de RE (hooks)
- Halation: desensamblar worker Clarity 0x3117db4 + recfResizeClarity; punto de inyección de tinte + blend.
- Grano: confirmar si recbfPostYC es SW (loop por-pixel sobre YCbCr 4:2:2) o wrapper HW, vía el
  dispatcher que consume code +0x14 (0x06010600 → ConvertToYC/PostYC; 0x0602b500 → ClarityLumMap).
