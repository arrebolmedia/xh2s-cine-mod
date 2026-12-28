# Tablero de desarrollo — X-H2S CINE Mod 7.30

Convención: **VERIFICADO** = con VA/offset/disasm/SHA; **INFERIDO** = razonado sin cita directa.

## 1. Mod limpio (parches de bytes) — parches VERIFICADOS, falta tarjeta
- **Fix 2 (timing 36→32 ms, stream_00):** 3 sitios, idénticos a 7.31.
  - file_off 0x2e11fc, 0x2e14a0: `15 94 91 52` → `15 a0 8f 52`
  - file_off 0x2e14c0: `00 94 91 52` → `00 a0 8f 52`
- **Fix 1 (gate de descarte, stream_01):** el gate se movió vs 7.31 (era 0x77e504).
  - file_off 0x77e360 (VA 0x3448360): `e0 00 00 54` (`b.eq`) → `1f 20 03 d5` (`nop`)
- Detalle y verificación byte a byte en [`../patches/FIX_SPEC_730.md`](../patches/FIX_SPEC_730.md).
- **Pendiente:** hornear streams parcheados en imagen 7.30 vía FJMODP01 + loader SD-boot y
  boot-validar la imagen PARCHEADA (hasta ahora solo boot-validado el 7.30 **stock**).

## 2. False color — diseño listo (ver RE_FALSE_COLOR)
- Vía **HW-zebra**: solo **1 banda de luma** a pantalla completa (= highlight/zebra clásico), o
  hasta **4 zonas espaciales** disjuntas por banco. **No** da un false color multi-banda full-frame.
- Vía **OSD-SW**: única ruta para el espectro IRE completo (LUT luma→color por pixel en el plano OSD).
- Banco objetivo del monitor trasero (LCD 900×600): **bank1 = 0xff9a0000**.

## 3. Shutter angle — hooks principales RESUELTOS (ver RE_SHUTTER_ANGLE)
- **Hook fps→SS: resuelto.** Enganche en 0x1654a10 (proveedor del target de SS); guardas MANUAL+FLICKERLESS off.
- **Dispatch de ajustes: resuelto** (reusable para toda función de ajustes): jump tables por (id-1),
  GET 0x14535ec / SET 0x14535c4.
- **Pendiente:** hook de display (toggle velocidad↔ángulo) — quedó stub, re-correr.

## 4. Modos de grabación (ver RE_RECORDING_MODES)
- **4K open-gate:** probable **gate de software** (~30p). La lectura de área completa ya existe.
- **120fps sin recorte:** **tope de HW (VERIFICADO)**. La ventana del modo rápido es 4824×2716 (recorte
  1.29×); 120p full-width = 2.63 Gpix/s vs techo de lectura ~1.5 Gpix/s. Existe una ruta de FOV completo
  por binning 2:1 (más blanda) que Fuji no expone — eso sería decisión de producto, no imposibilidad.

## 5. Grano / halation foto (ver RE_GRAIN_HALATION) — DISEÑO RESUELTO
- Mecánica común (elegante): **pasada CPU sobre el buffer YC422 en DRAM**, enganchada en el orquestador
  `0x03163c74` tras el `ret` de `recfClarityStill` (`0x03163d80`).
- **Halation foto:** pasada de croma teñida hacia rojo/naranja, ponderada por la luma difuminada de
  Clarity (ctx+0x2ea0) como máscara de bloom; intensidad reusa la LUT de `recfClarityStill`.
- **Grano selectivo foto:** pasada sobre plano Y con tile blue-noise autorado, amplitud por curva de luma
  (gate "solo altas/medios") = molde de la LUT de 256 B de `recfClarityStill`.
- Reservas: punto de registro INFERIDO; efecto solo validable en cámara; cache flush del rango DRAM.
- Ambas en **video:** tope-HW (Clarity solo-foto; rate de grabación).

## Pendientes de RE (volvieron stub, re-correr)
- Re-mapa del subsistema **AF** (pistas previas: af_task_main 0x3447c48, AF context 0x4b13620).
- Decodificar streams **kernel/lazy-app** (tablas de propiedades indexadas por ID).
