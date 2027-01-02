# Tablero de desarrollo — X-H2S CINE Mod 7.30

Convención: **VERIFICADO** = con VA/offset/disasm/SHA; **INFERIDO** = razonado sin cita directa.

## Requisito de arquitectura — integración en menú
**Cada función del mod debe tener su entrada en el menú con on/off (o selección) para el usuario final.**
No se extrae ni replica código de mods cerrados (fujimodcine); el mecanismo de menú se RE-ea del propio firmware
y del cargador abierto **FJMODP01** (`openfugaku/mod_loader.rs`). RE del mecanismo en curso (ver RE_MENU, pendiente):
sistema de menú/ajustes del firmware + cómo un mod FJMODP01 inyecta un toggle. Caso shutter: ítem "Shutter Display:
Speed / Angle" que activa/desactiva el hook del readout `0x54e88`.

## Requisito — todo en la SD; el DAT 7.30 NO se toca
Decisión del usuario: el mod vive **entero en la tarjeta SD** (cargador FJMODP01 + lista de parches + payload) y se
aplica **en RAM al bootear**, verificando los bytes originales. **No** se modifica el DAT 7.30 (FWUP0027.DAT) ni la
flash de la cámara. Los file-offsets (file_off = VA − base) son solo la **referencia** para localizar dónde parchear la
imagen en ejecución — no implican reescribir el DAT; este solo sirve de copia de referencia para RE. Corolario: el color
de las sims propias va por **parámetros de develop (override)** = puro parche de registros/código en RAM, no inyección
de LUT en el banco de RAM.

## 1. Mod limpio (parches de bytes) — parches VERIFICADOS, falta tarjeta
- **Fix 2 (timing 36→32 ms): ❌ REFUTADO — NO es AF.** Ese `MOVZ #36000→#32000` toca el ángulo del
  **nivel electrónico** (`levelsens`): 36000 = 360.00° en centigrados, no timing (panel adversarial 2027-01
  + `patches.json fix2_timing=refuted`). No aplicar. Byte-flip descartado conservado solo como registro.
- **Fix 1 (gate, stream_01):** el gate se movió vs 7.31 (era 0x77e504).
  - file_off 0x77e360 (VA 0x3448360): `e0 00 00 54` (`b.eq`) → `1f 20 03 d5` (`nop`)
  - ✅ **Polaridad CORREGIDA (ver RE_AF):** la lectura vieja ("el NOP fuerza el descarte") estaba INVERTIDA.
    El bloque de invalidación está DENTRO de la rama STATE==2 que el NOP se salta → el NOP **elimina** la
    invalidación (mecanismo = *conservar*). `0x34483f4` = predicado de plausibilidad, no consumidor. El
    **efecto neto en AF = solo-cámara** (filtro de outliers: puede ayudar o meter hunting). Dejar el NOP como
    está, no re-apuntar. No afirmar que "mejora el AF" sin A/B en cámara.
- Detalle y verificación byte a byte en [`../patches/FIX_SPEC_730.md`](../patches/FIX_SPEC_730.md).
- **Pendiente:** empaquetar la lista de parches en la SD y aplicarla **en RAM al boot** vía FJMODP01 + loader SD-boot;
  boot-validar la imagen **parcheada en RAM** (hasta ahora solo boot-validado el 7.30 **stock**). El DAT no se reescribe.

## 2. False color — diseño listo (ver RE_FALSE_COLOR)
- Vía **HW-zebra**: solo **1 banda de luma** a pantalla completa (= highlight/zebra clásico), o
  hasta **4 zonas espaciales** disjuntas por banco. **No** da un false color multi-banda full-frame.
- Vía **OSD-SW**: única ruta para el espectro IRE completo (LUT luma→color por pixel en el plano OSD).
- Banco objetivo del monitor trasero (LCD 900×600): **bank1 = 0xff9a0000**.

## 3. Shutter angle — RESUELTO + DEMOSTRADO EN EMULADOR (ver RE_SHUTTER_ANGLE)
- **Demo visual VERIFICADA** en el LCD principal (foto-M): readout `S.S. 60` → `S.S. 180` con el trampolín
  (1/60@30p=180°); 25p → 150. Mismo estado, solo cambia el parche. Control real del emulador
  (`set control=mode position=M`), trampolín de 48 B in-place en `0x504c138`. Pendiente: Movie-M real por Q-menú
  y el glifo "°".
- **Hook fps→SS: resuelto.** Enganche en 0x1654a10 (proveedor del target de SS); guardas MANUAL+FLICKERLESS off.
- **Dispatch de ajustes: resuelto** (reusable para toda función de ajustes): jump tables por (id-1),
  GET 0x14535ec / SET 0x14535c4.
- **Display (toggle velocidad↔ángulo): RE COMPLETO.** Formateador en lazy-app `file+0x54e88`, hook en
  `file+0x55138`; fórmula verificada `angle = round(36 × fps_x1000 / w20)` con la tabla de fps del OS
  `0x1cb6b00` (+0x1c). `°` = etiqueta de layout (emite "180"); "1/" no existe en el DOTLCD. Residual menor:
  el global del índice de fps vigente (confirmable en cámara). Ver RE_SHUTTER_ANGLE.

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
- **DECISIÓN (Tony):** grano y halation = **solo foto**. No se persigue video (es tope-HW); no se fuerza.

## 6. Film sims propias + Color Chrome en video (ver RE_FILMSIM) — RE RESUELTO
- **Film sims (crear las nuestras):** una sim = enum/código (setter `0x31796d0`, despacho `0x373acb0`) + datos
  por-etapa que el packer RIFP escribe a `0xffd02000` (matriz color `0x4204`, croma `0x5234`, luma bands `0x5258`,
  curvas `0x4224/64/a4`) + opcional LUT 3D (banco de 8 en firmware `0x1d1dd88`). **Prototipable en el emulador**
  (modelo de color puro `develop_422_line`); MVP = croma+bands+curva+matriz, error Y 1.6–2.6/255. Falta montar un
  harness en Rust (no hay sub-comando para sim custom).
- **Color Chrome en video:** **gate de software, NO tope-HW.** Es una op de punto barata (selective_colour
  `0xffd08100`). Solo está cableado en still (`0x3179358` ← reccfUsbRaw/reccurfrm); la ruta de video
  (`recmvrReccRoute 0x3185f4c`→`0x318a3c8`) usa su propio 3D LUT y no lo invoca. Habilitarlo en 4K/6K = extender
  el build de params de movie o bakearlo en el LUT de movie (INFERIDO, verificar en banco).
- **DECISIÓN (Tony): Color Chrome en VIDEO es el objetivo de desarrollo.** Es gate de software, no tope-HW.
  Dos vías candidatas a cerrar por RE: (a) extender el build de params de movie `0x318a3c8` (PPFP/IIFP) para
  emitir los registros `selective_colour`/`extra_colour` como en still; (b) bakearlo en el 3D LUT de movie.
  Prototipable como op de color en el harness; la inyección en firmware requiere RE (Ghidra). En FHD (modos YC)
  sin develop RIFP de color sería cambio mayor.

## 7. S-curve focus pull (cinematic) — DEFAULT del mod · DISEÑO LISTO, parche pendiente de RE
- **Qué es:** perfil de velocidad de enfoque tipo *focus pull* cinematográfico — slew rápido con ease-in y
  **desaceleración suave al llegar** (estilo Sony), en vez del slew-a-tope + parón stock que causa jitter.
  Reportado por un dev externo (video de edvardrants, DATO no verificación); es feature aparte, NO toca Fix1/Fix2.
- **Decisión del usuario:** debe venir **predeterminado (on)** en el mod, junto con Fix1 y Fix2. Aun así aplica el
  requisito de arquitectura: ítem de menú on/off (default on), más adelante selección de preset de curva.
- **Entrega — SOLO por SD, el DAT 7.30 NO se toca:** igual que Fix1/Fix2, el S-curve se aplica **en RAM al boot**
  vía FJMODP01 (cargador + lista de parches + payload en la tarjeta). **No** se abre ni modifica el DAT (FWUP0027.DAT)
  ni la flash. El file-off del drive de foco es solo referencia para localizar dónde parchear la imagen en ejecución.
- **Diseño (listo, sin firmware):** modelo `tools/scurve_model.py`; perfil `v_cmd = v_max·min(r/d_brake,1)^p` con
  límite de aceleración (ease-in). Defaults: **v_max=4.0, d_brake=0.45, p=0.7**. Curva normalizada exportada a
  [`../tools/scurve_default_profile.json`](../tools/scurve_default_profile.json) (tabla r→v_norm, unit-agnóstica).
- **Pendiente (requiere RE/desensamblado del drive de foco — bloqueado en este entorno; vía Ghidra/Defense Access):**
  localizar dónde la cámara ordena la velocidad/paso de enfoque por tick de AF e **inyectar** el perfil (lógica nueva,
  NO un byte-flip como Fix1/Fix2). Con los offsets del drive se cablea en la lista de parches SD-boot y se exporta la
  tabla a sus unidades. Verificar en cámara (overshoot, suavidad, que no "cace" de más).

## 8. Estabilización "operador virtual" (handheld / celular) — IDEA NUEVA, sin RE aún
- **Qué es (decisión de Tony):** un modo de IS **completamente nuevo**, el **inverso del IS Boost** (que clava
  el cuadro para uso en tripié). En vez de cancelar el movimiento, **inyecta deriva orgánica a propósito**: el
  encuadre se desplaza/flota dinámicamente como grabación de celular/handheld — micro-paneos, "respiración",
  leve rotación — un **operador virtual**. No es Boost, no es anti-shake: es pro-shake controlado y bonito.
- **Mecánica candidata (INFERIDO, sin RE todavía):**
  - **(a) Vía crop digital — preferida, software-only:** reutilizar el margen de sobremuestreo (open-gate / 6K→4K,
    o 4K→FHD, tienen píxeles de sobra) para **reposicionar la ventana de salida cada cuadro** siguiendo un camino
    procedural de baja frecuencia (ruido 1/f / Perlin) + micro-rotación/escala. Es el **EIS/DIS al revés**: la
    cámara ya mueve el crop para *cancelar* temblor; aquí se dirige el **mismo mecanismo** para *añadirlo*. Encaja
    con la arquitectura (todo en SD, parche en RAM; sin tope-HW).
  - **(b) Vía IBIS:** manejar los actuadores de sensor-shift con un perfil de movimiento sintético en vez de la
    señal de cancelación del giroscopio. Más arriesgado (mecánico, recorrido limitado, el lazo del giro pelea
    contra él). Menos preferida; (a) es la vía realista.
- **Controles (requisito de menú on/off):** on/off + intensidad + velocidad/frecuencia + carácter (p.ej.
  "caminata" vs "respiración" vs "mano quieta"); default **off**. Preset-able más adelante.
- **Pendiente de RE:** localizar en la ruta de video el **inyector de offset de crop del DIS/EIS** (probable cerca
  de `recmvrReccRoute 0x3185f4c` / etapa RESZ / CREATE_VDC, donde se define la ventana de lectura→salida) y dónde
  se escribe el offset de ventana **por cuadro**; inyectar ahí el camino procedural. Prototipable primero como
  desplazamiento de encuadre en el harness (puro movimiento del crop sobre un plano sobremuestreado) antes de
  tocar firmware. Anclar a 7.31.

## RE resuelta (antes stub)
- **AF:** mapeado (ver [`RE_AF.md`](RE_AF.md)) — af_task_main 0x3447c48, context 0x4b13620; + caveat de Fix1.
- **Streams:** enumerados y decodificados todos (ver [`RE_STREAMS.md`](RE_STREAMS.md)) — 4 method4 + kernel + recursos.

## Pendientes activos
- **Movie-M real en el emulador** por Q-menú (para confirmar el builder del readout en video) + glifo "°".
- **Confirmar Fix1 en cámara** (mecanismo = conservar, VERIFICADO; efecto neto AF = solo-cámara: A/B Fix1 solo, sujeto en movimiento, medir mediciones/s + tasa de descarte + hunting en saltos grandes de defocus).
- ~~Reescribir verify_fix1.py/find_fix1.py contra 7.30~~ ✅ hecho: reescritos como verificación de bytes (sin capstone) contra 7.30; gate verificado en file_off 0x77e360 (VA 0x3448360), ancla única en 0x77e3b8 (gate = ancla−0x58).
- **Tarjeta SD-boot — vehículo RESUELTO (2026-12-29):** la entrega va por la vía ABIERTA de openfugaku
  `sd-boot-v1-startup --ram-patches` (hornea RamPatches en RAM al boot). Para el gate AF, que vive en section4
  (NO en la región de reset), vía el trampolín `preloaded_ram_edits`: hook 0x2c94 `bl 0x2f3c` → stub en 0x1fbc
  → NOP del gate 0x3448360 **después** del DMA de section4. **No** se usa el `FUJIMOD.BIN` cerrado de
  fujimodcine (su vía V2 = `marble_init` + `FUJIMOD.BIN` + `AF730A/B.CFG`; clean-room: no copiamos su payload).
  - **openfugaku marca xh2s-730 `can_build:false`** (faltan 2 bindings: «version-independent stock updater
    acceptance» y «XP5 setup/header: no unique aligned AArch64 reset register-clear sequence»). Las cartas se
    construyen con la RECETA MANUAL (`recipe_xh2s_final.json`), que salta esos bindings → la aceptación en
    cámara real **no** está probada.
  - **El emulador NO verifica la ENTREGA por tarjeta en xh2s-730:** bootea del `.DAT` vía SetupHandoff, así que
    ffboot/marble_init nunca llegan a DRAM. Solo la cámara real valida la entrega. (El efecto del NOP y la
    boot-safety SÍ se validaron por poke en el emulador; la entrega por tarjeta no.)
  - **Facts físicos (del catálogo):** entrar a SD-boot = mantener **ISO + REC** al encender; hay lámpara verde
    de arranque. Cartas «check» escalonadas stock (`AfterCardInit`/`AfterSetup`/`AfterCrc`, harness
    `xh2s_check.rs`) validan el vehículo sin escribir flash (boot a RAM, `prepare_installed_flash=false`).
    Recuperación = **DISP/BACK** + `FWUP0027.DAT` stock (sha256 87c566c1…b13f731b) → reflash a 7.30 stock.
  - **Pendiente:** probar las check cards en la cámara (ISO+REC, leer la lámpara); si pasan, hornear la carta
    con Fix 1 (`--ram-patches` + trampolín) y validar en cámara — único modo de probar el efecto AF y la
    polaridad; riesgo de brick (de ahí la carta de recuperación).
- **S-curve (default del mod):** diseño listo; falta RE del drive de foco para inyectar el perfil y cablearlo en la
  lista SD-boot junto a Fix1/Fix2 (ver sección 7).
