# RE — Menú / ajustes e integración de toggles (X-H2S 7.30)

Requisito de producto: **cada función del mod (shutter angle, false color, film sims propias,
color chrome en video, grano…) ocupa su lugar en el menú con on/off para el usuario final.**
Este doc RE-ea el mecanismo del firmware propio + el cargador ABIERTO FJMODP01 (openfugaku).
Solo lectura; **fujimodcine es cerrado y NO se replica su código** — solo firmware propio + loader abierto.

Todas las VA son de stream_00 (base 0x1421000) salvo nota. VERIFICADO = disasm/volcado propio.

## 1. Dispatch de ajustes (VERIFICADO)
- **GET**: thunk `0x14535ec` → `0x15f51bc` → dispatcher lectura `0x15c8db8`:
  `sub w0,id,#1; cmp #0xd67; ldr w0,[tabla + (id-1)*4]; br` — **jump table computed-goto en VA `0x1a6e698`**, index (id-1). Cota id ≤ 3432.
- **SET**: thunk `0x14535c4` → `0x15c8cb0` (resolve banco `0x1650818`, validate `0x1453818`) → write core `0x150532c`,
  con **su propia jump table en `0x1a6b0cc`** (id-1); luego notify `0x14f8b84`.
- Dos tablas distintas: GET `0x1a6e698`, SET `0x1a6b0cc`.

## 2. Store de valores (VERIFICADO)
- Valor de cada setting en el global **VA `0x2944a80`**, banqueado con stride **`0x12768`** (75624 B/banco).
- Escalares leen un byte fijo (p.ej. `ldrb +0x1f8`); multi-elemento indexan sub-stride `0x290`.
- SET escribe aquí y notifica (objeto `0x2944a88`).

## 3. Tipo de control = descriptor de enum "Setp" (VERIFICADO)
- Lo que convierte un control en **toggle / lista** es un descriptor en la tabla **VA `0x1ef1aa8`**
  (8 B/entrada por id, consumida por el core Setp `0x1604da0`).
- Cada registro = **0x10 B** `{u32 value, 0x7ffffffe, u32 dup/label, u32 display_order}`; lista termina en `value == 0x0000ffff`.
- **On/off = enum de 2 registros.** Plantillas verificadas: `COLOR_SPACE` (id 260) @`0x1a75f28` y
  `HIFREQ_FLICKERLESS_MOVIE` (id 2090) @`0x1a7c1c8`.
- **`SHUTTER_TYPE` (id 2086)** @`0x1a8cb48` = lista de 6 valores → ancla estructural para un item
  "Shutter Display: Speed/Angle".
- Corrección de nomenclatura: id 2090 = `UI_SETP_HIFREQ_FLICKERLESS_MOVIE`, id 2087 = `UI_SETP_FLICKER_LESS`
  (RE previa llamaba 2090 "FLICKERLESS"). Ver RE_SHUTTER_ANGLE.

## 4. Persistencia (VERIFICADO) — NO son las BKUP_*
- Es el **store de perfil** respaldado en flash: registro de **settings = bloque 1892, 64 KB**, defaults VA `0x1e32ad8`,
  writer `0x17c0724`, validator `0x17c0c6c`, migración boot `0x1604724`; byte de versión en offset 756 del store.
  (system = bloque 1896; mark = 1926.)
- Las cadenas **`BKUP_*`** (p.ej. `BKUP_STILLCOLOR_CHROME` @`0x19d50f8`) son un pool de **nombres de debug** de
  value-labels, con **cero xrefs de puntero** en cualquier stream — NO son un directorio de persistencia.

## 5. Menú = árbol de escenas UILIB (VERIFICADO)
- Un nodo de menú tiene tabla de hijos en `nodo + children_offset`, filas de `row_bytes` fijos
  (referencia abierta `crates/catalog/src/first_start.rs`; ejemplo xh1 2.15: nodo `0xf9ed38`, children_offset `0x14`, row_bytes 8).
- Texto/icono son **símbolos por id**: pools `MSG_TITLE_*` (596), `MSG_COMMENT_*`, `ICO_MENU_*` (430) en stream_00
  (tabs ~VA `0x19e7400`). Una fila referencia un id de título/icono; los pools no tienen back-pointers.
- Escenas nativas de toggle/lista: `MENU_2CHOICES` = 625, `MENU_3CHOICES` = 626.

## 6. Cargador FJMODP01 abierto (VERIFICADO) — `openfugaku-tools`
Hay **dos artefactos distintos**:
- **Loader de emulador** `crates/emulator-boot/src/mod_loader.rs`: parcheador GENÉRICO. Solo hace
  (a) `reservations[]` (arenas RAM a cero), (b) `regions[]` (payload con sha256), (c) `words[]`
  (sobrescribe palabras de 4 B `old`→`new` en sitios de código stock). **NO tiene primitiva de menú/ajuste.**
  Hooks se aplican cuando `load_ready{address,value}` alcanza su valor, entre rebanadas de ejecución.
  Fases por word: `startup` (residente), `main` (unidad que carga tarde, p.ej. UILIB), `overlays` (recarga varias veces).
  Identidad exigida: mode=emulator, arch=aarch64, abi=aapcs64-lp64-le, hook_record_version=2, firmware_sha256, live_safe=false, `inits[]` vacío.
- **FJMODP01** `apps/web/src/patch/patcher.ts`: contenedor de arranque SD que **reconstruye** ffboot/ffsys/fpupdate
  desde el DAT stock con comandos copy/LZ/literal verificados por SHA-256. `mods[]` es solo una lista de nombres.
  No hay compilador automático manifest.json → FJMODP01; son dos representaciones del mismo set de parches.

**Cómo inyecta un toggle (indirecto):** un `words[]` pone una rama en el constructor de menú/UILIB (o en el
dispatch de ajustes) que salta al payload; el payload registra el UI_SETP nuevo (id, título, icono), lo dibuja/togglea,
lee/escribe la prop en el store y la persiste. El loader solo garantiza que la rama queda instalada según su fase.

## 7. Arquitectura elegida (diseño) — integración en menús Fuji existentes
- **Sin submenú propio.** Las features del mod se integran en los menús Fuji **ya existentes**, reusando sus controles
  stock. No se crea escena nueva ni filas nuevas donde ya haya un control que sirva.
- **Mapeo por feature:**
  - **Film-sim (sim propia, base CC):** se **AÑADE** como entrada NUEVA a la lista **FILM SIMULATION** (las de fábrica
    se conservan; sumamos una). Requiere: (1) registro nuevo en el enum de film-sim; (2) su color por develop-params
    sobre la **LUT base de CC** (código `0xb`) + nuestros offsets; (3) **fila nueva** en la escena de la lista (vía cara
    de inserción en escena nativa). El develop dispatch debe aceptar el código nuevo y rutearlo a la base CC sin caer a
    fallback — **a verificar**.
  - **Grano:** sobre el control **GRAIN EFFECT** existente (roughness + size). Remapear sus valores a nuestros niveles;
    si se quieren más que los stock (suave/medio/fuerte × Small/Med), **extender el enum Setp** de ese control (añadir
    registros en `0x1ef1aa8`).
  - **Halation:** **no tiene control nativo.** Se añade como **entrada nueva dentro de un menú Fuji existente**
    (p.ej. en IMAGE QUALITY, junto a Grain Effect) — NO repurposing de un efecto ajeno. Implica la vía cara: insertar
    fila en escena nativa (relocar la tabla de hijos a una reserva + parchear `children_offset`/contador, 1 hook + RE
    por escena).
  - **Shutter 180°:** ya es nativo (readout del obturador existente, gateado por modo). Ver §8.
- Los toggles siguen pasando por la maquinaria stock Setp/GET/SET ⇒ se ven y persisten **nativos**.
- **Coste (del RE):** features CON control stock (film-sim, grano) reusan/extienden ese control ⇒ barato (repuntar
  GET/SET de un id existente + extender su enum). Features SIN equivalente (halation) van como **fila nueva en escena
  nativa** = vía cara (relocar tabla de hijos + parchear `children_offset`/contador, 1 hook + RE por escena); se asume
  ese coste para el resultado nativo que el usuario quiere.
- **Plantilla por feature:** CON control stock: (1) elegir el id Setp destino; (2) repuntar sus GET/SET (jump-table) al
  trampolín; (3) si se amplían valores, extender su enum en `0x1ef1aa8` + persistencia; (4) runtime-gate del hook según
  el valor; (5) demo en emulador (bank1). SIN control stock (halation): añadir (0) localizar el nodo de la escena
  destino + relocar su tabla de hijos + parchear `children_offset`/contador para insertar la fila nueva.

## 8. Caso Shutter (resuelto conceptualmente)
- Toggle on/off (o lista Speed/Angle, hermano de SHUTTER_TYPE id 2086) que **gatea en runtime** el hook del readout
  ya demostrado (formateador lazy-app, muestra 180). Ver RE_SHUTTER_ANGLE. Para marcar el modo ángulo se añade el
  **glifo de grado** al valor (la fuente del OSD sí lo tiene: byte **`0x44`** → °; `0x43`/`0x45` son blancos) ⇒ "180°".
  LOGRADO en emulador (bank1, foto-M): valor "180°" (ASCII manual + `0x44` + NUL, hook `0x504c138`) y etiqueta "S.S."
  blanqueada (24 descriptores icon-id `0xff000642` → texto vacío). El "S.A." literal NO es viable por patch (la fuente
  no tiene 'S'; "S.S." es un bitmap tile `0x642`). **Gate:** NO hay flag nativo velocidad-vs-ángulo en foto (el ángulo
  es concepto de MOVIE); el gate correcto es **stills↔movie** (ramificar el hook sobre el selector `[0x2937240]+0x1017b0`
  → ángulo solo en video), pendiente de fijar el valor movie con una corrida Movie-M.

## 9. Hueco honesto (bloquea un patch byte-exacto)
- **El VA concreto del nodo de escena movie/shutter de xh2s-730, su layout de filas y la base de menu_cursor NO son
  recuperables estáticamente** con los materiales actuales: los locators first-start/menu-cursor nunca se corrieron para
  este firmware (no hay `first-start.generated.json`; `state.generated.json` solo trae 'regions'). Hay que recuperarlos
  **ejecutando el scene builder en el emulador** (MENU → movie/shutter) y observando el recorrido de la tabla de hijos.
  Ese es el siguiente paso de RE antes de escribir el manifest de inyección.
- Ids de prop nuevos acotados (id ≤ 3432; tablas GET/SET y Setp de tamaño fijo; 35 ids sin usar pero **ninguno en
  2080..2300**, y sus casos son no-ops) → el camino limpio es **reusar un id libre** + darle enum de 2 registros +
  repuntar sus casos, no "añadir" un id.
- Las anclas de firmware de features (GET `0x14535ec`/SET `0x14535c4`, strings de menú, BKUP `0x19d50f8`, shutter)
  deben confirmarse contra los streams antes de fijar sitios de hook: el loader acepta cualquier dirección alineada
  no-stub sin comprobar que sea de verdad el constructor de menú.
