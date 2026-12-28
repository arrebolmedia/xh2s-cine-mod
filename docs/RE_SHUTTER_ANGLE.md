# RE — Shutter angle (X-H2S 7.30)

Clase ajustes/comportamiento. Todas las VAs en stream_00 (OS, VA base 0x1421000) salvo nota.
Diseño/math de la función en [`SHUTTER_ANGLE_DESIGN.md`](SHUTTER_ANGLE_DESIGN.md).

## Mecanismo de dispatch de ajustes (VERIFICADO) — reusable para toda función de ajustes
El firmware enruta un ajuste por su **ID numérico** mediante **dos jump tables del compilador
indexadas por (id-1)**, NO por nombre ni por una tabla de descriptores en runtime. El "descriptor"
de cada ID está **compilado** en el código: cada ID tiene un read-case y un write-case con el
almacenamiento (base+stride+offset+ancho) y las constantes de atributo (max/count/default) hardcodeados.

**API efectiva desde un mod:**
- **LEER por ID:** thunk GET `0x14535ec(id, banco)` → `0x15f51bc` → dispatcher lectura `0x15c8db8`
  (jump table `0x1a6e698`). banco normalmente 0 (confirmar video vs still en emulador).
- **LEER atributo** (max/count/default): dispatcher de lectura con selector de atributo ≠ 0.
- **ESCRIBIR por ID:** thunk SET `0x14535c4(id, val, …)` → core `0x15c8cb0`.
- Hay además un gestor "Setp" (tabla densa de descriptores `0x1ef1aa8`, índice id*8) para FPS_REC(1601),
  HS_MOVIE_MODE(1598), FLICKERLESS(2090); y un gestor "Prop" por dominio para SHUTTER_SPEED(2205).
- Dispatcher id→nombre (debug) en ~0x146c000: útil para etiquetar (2207→'UI_SETP_SHUTTER_SPEED_M').

## Hook de recálculo fps→SS (VERIFICADO) — mantener ángulo al cambiar fps
- Setter de fps (Setp): SetpSet `0x1455930` (core `0x1604da0`), getter `0x14535ec`, commit/notify `0x1609ccc`.
- Setter de SS (Prop por dominio): handler normalizador `0x1643fbc` toma el target de `0x1654a10`,
  lo recorta a [min `0x1639068`, max `0x1639248`] (dependientes de modo) y escribe SHUTTER_SPEED(2205)
  vía PropSet `0x145a65c` (core `0x16050bc`).
- Rutina de aplicación/refresh **`0x164f894`** ("ApplyMovieExposure(ctx,modo)") llama en secuencia al
  handler de fps (`0x1639bd0`, sitio `0x164fc3c`) y al de SS (`0x1643fbc`, sitio `0x164fb98`). Se dispara
  ante cambios de fps/modo (`0x1650184`→`0x16502b0`→`0x164f894`). Struct de estado movie: base `0x29c3100`.

**Plan del hook (enganche primario, el más limpio):** interceptar **`0x1654a10`** (proveedor del target
de SS que luego `0x1643fbc` recorta y escribe):
1. Leer estado del mod (flag activo + ángulo elegido, persistido).
2. Guardas: solo actuar si modo=MANUAL y FLICKERLESS off (leer FLICKERLESS(2090) con GET `0x14535ec`;
   modo de exposición en struct `0x29c3100`). Si no, devolver el valor original.
3. Leer fps actual: GET `0x14535ec(1601)` (+ HS_MOVIE_MODE 1598 para resolver el fps real del enum,
   descriptor `0x1a7eb28`).
4. Calcular `denom = round(360*fps/angulo)`.
5. Devolver el SS de ese denom. El clamp [min,max] de `0x1643fbc` lo encaja al paso válido.

### Tabla de pasos
- fps: **estática** — descriptor del id en `0x1ef1aa8` (FPS_REC→`0x1a7eb28`, stride 0x10, fin 0x0000ffff).
- SS: **NO estática** en stream_00/01 (descriptor Setp de 2205/2207 = NULL; el gestor por dominio usa
  tabla poblada en runtime en `0x195ba70`/head `[0x195ba78]`, stride 0x28, centinela 0x7ffffffe).
  → para elegir el paso de SS, apoyarse en el clamp de `0x1643fbc` o leer la tabla en cámara.

## Hook de display (velocidad↔ángulo) — el readout es TABLE-DRIVEN (VERIFICADO)
- El readout de shutter **no** usa printf "1/%d": es **table-driven**. "1/48s" vive en VA **0x191bfb8**,
  en un pool de strings ASCII de paso 8.
- Dos arrays de descriptores de SS (registros de 0x60 B, string-ptr en +0x00 y +0x08):
  - **PHOTO** @ VA 0x1f198f8 (73 regs; salta 1/48).
  - **MOVIE/video** @ VA 0x1f1b7d8 (36 regs; SÍ incluye cine): 1/24s@0x1f1bad8, 1/48s@0x1f1bc58, 1/96s@0x1f1bdd8.
    180° por fps: 1/50@0x1f1bcb8, 1/60@0x1f1bd18, 1/100@0x1f1be38, 1/120@0x1f1be98.
- **Verificado-negativo:** ni el pool de strings (página 0x191b000) ni los arrays están referenciados por
  ningún ADRP/puntero/MOV en los 4 streams method4 (OS/app/lazy-app/id1) → el consumidor/formateador se
  alcanza por dispatch runtime y/o vive en el **KERNEL** (flash 0x60000) o en el **lazy-app**. (Escaneo de
  cierre en curso ahora que ambos están decodificados — ver RE_STREAMS.)
- Trampas descartadas (erudite drift): 0xcf7 **no** es clase de SS (es UI_SETP_COMM_FTP_PROXY_ADDRESS_7);
  los strings "angle" son panorama (TURNING_ANGLE) y foco manual (MF_ANGLE_DEG). **No existe función nativa
  de shutter angle en 7.30.**

### Consumidor del readout DOTLCD — LOCALIZADO en el lazy-app (VERIFICADO)
El formateador del readout DOTLCD de shutter vive en **stream_02_lazyapp** (PIC/relocatable; file-offset es
el dato primario, VA inferida con base≈0x4FF7000 anclando el `bl` compartido al GET del OS 0x14535ec).
- **Formateador:** `file+0x54e88`. **Calcula** el readout aritméticamente (NO por tabla): lee el valor de
  shutter de la propiedad **2730 (0xaaa)**; 2746 solo se consulta para BULB. w20 = denominador×100
  (1/48→4800). Rama rápida (fracción) en `file+0x55138`; rama segundos en `file+0x54f20`; "----" para estados sin lectura.
- **Renderer del item DOTLCD:** `file+0x586c8` (switch; **item-id 2 = shutter → `bl 0x54e88`**).
- **Dato clave:** el readout de cine **no** usa el array 0x1f1b7d8 ni el pool "1/48s" (0 hits absolutos del
  lazy-app a esas VAs OS). El `"1/"` del DOTLCD es un **segmento de layout aparte**, no parte de la cadena.
  → **Corrección:** repuntar los strings del array 0x1f1b7d8 (la "Superficie 1" que planteé antes) afecta a
  OTRA ruta de display (EVF/LCD/foto), **no** al readout DOTLCD de cine. Para el DOTLCD hay que hookear 0x54e88.

### Plan del hook de display (Superficie 2, chokepoint)
Sobrescribir la rama rápida en **`file+0x55138`** (cine-only; w20>0=denom×100, x19=buffer; ~0xB0 B libres):
1. `mov w0,#0x641; bl 0x35d94` (GET-wrapper local) → fps_enum de HS_MOVIE_FPS_REC(1601); mapear enum→fps_num
   con la tabla @`file+0x446658` (1601 devuelve ÍNDICE, no el fps numérico).
2. `angle = (36000*fps_num + w20/2) / w20` (denom = w20/100).
3. `bl 0x2e0b8` (itoa, w1=angle, w3=10) → dígitos en x19; strcat del glifo grado vía `0x17f1c1c`.
4. `b file+0x54f94` (epílogo de 0x54e88).

### Cierre de sub-detalles (VERIFICADO)
- **Glifo '°': CORREGIDO (VERIFICADO en emulador).** En la fuente de valor del lazy-app (foto-M) el grado **SÍ**
  existe: byte **`0x44`** (`0x43` y `0x45` son blancos; prueba `1C2D3E4F` → "12°34F"). Renderiza escribiendo el ASCII
  **a mano** en el buffer del valor (3 dígitos + `0x44` + NUL), NO vía `itoa` (que dejaba el string sin dibujar el
  símbolo). "180°" demostrado en bank1 (hook `0x504c138`). La afirmación previa ("el `°` es elemento de layout, no
  concatenable") valía para el barrido con `itoa`; con stores manuales es concatenable en esa fuente. La superficie
  DOTLCD/cine usa otra fuente y NO se re-testeó: puede diferir.
- **Prefijo "1/":** el string "1/" (`file+0x4456c8`) tiene **un solo xref**, en `file+0x3c160` — la ruta
  **EVF/LCD**, NO el DOTLCD. En el DOTLCD el firmware **no** dibuja "1/" (`draw` del campo shutter `file+0x3fb1c0`
  emite solo el número; el "1/" es serigrafía del cristal o no está) → nada que suprimir ahí. En EVF se suprime
  neutralizando el strcpy "1/" en `file+0x3c15c..0x3c168`.
- **fps numérico: RESUELTO.** No hay tabla enum→fps en el lazy-app (ni cadenas decimales de fps). La tabla
  autoritativa de movie-fps está en el **OS**: VA **0x1cb6b00** (file 0x895b00), stride **0x30**, 70 registros;
  campo **+0x1c = fps×1000**. Valores distintos: 23976/24000→24, 25000→25, 29970→30, 50000→50, 59940/60000→60,
  100000→100, 119880→120 (S&Q 200/240 en otra tabla, OS ~0x9e29a4).
  - Residual menor: el global que guarda el **índice de registro vigente** no se localizó (prop 1601 parece
    sub-enum/banco: en file+0x57cb4 se combina como `idx = GET(1601)+GET(1603)*4`, no es el índice 0..69
    directo). Lo robusto para el parche: leer fps del **estado de frame-rate vigente** indexando 0x1cb6b00+idx*0x30+0x1c.
    Confirmable en cámara.

## Plan de hook de display — CONSOLIDADO
Dos displays comparten la codificación (shutter×100; >0 = denominador; <0 = segundos):
- **Bloque A — DOTLCD (sub-LCD superior):** hook en el formateador `file+0x54e88`, rama rápida `file+0x55138`
  (w20=denom×100, x19=buffer; ~0xB0 B libres para el trampolín):
  1. fps_x1000 = `*(u32*)(0x1cb6b00 + idx*0x30 + 0x1c)` (idx = registro de fps vigente; ver residual);
  2. `angle = round(36 × fps_x1000 / w20)` (w20 = denom×100). Verificado: 1/48@23976→180, 1/96@24000→90,
     1/24@24000→360, 1/50@25000→180;
  3. `bl 0x2e0b8` (itoa, w1=angle, w3=10) → "180" en x19; 4. (opcional '°' como etiqueta de layout);
  5. `b file+0x54f94` (epílogo). No tocar "1/" (no existe en el DOTLCD).
- **Bloque B — EVF/LCD trasera (opcional, la del "1/48s"):** builder `file+0x3c0e0`: suprimir strcpy "1/"
  en `file+0x3c15c..0x3c168`, y reemplazar el `itoa(denom)` de `file+0x3c188` por `itoa(angle)`. Buffer `0xffe174c8`.

## Validación en el emulador openfugaku (VERIFICADO)
- El lazy-app **se carga en RAM** (VA/físico `0x4ff7000`, paginado desde flash 0xf20000; dump byte-idéntico a
  stream_02). El formateador vive en `0x504be88` (= file+0x54e88), rama rápida `0x504c138`, renderer item-2
  `0x504f6c8`. Tabla fps OS en `0x1cb6b00` (región OS mapeada, legible por `--dump`).
- **Montaje probado:** `--patch` (TOML: address/original_hex/patched_hex/at_ms) escribe RAM del guest en vivo,
  verifica bytes originales y **no toca el DAT**. Inyectar el trampolín y seguir arrancando: verificado.
  Otras vías: `--stub`, `--mod` (FJMODP01, la ruta real de tarjeta), reempaquetar stream_02 (solo para imagen real).
- **Límites del emulador:**
  - El **DOTLCD no está modelado en XP5** (`display.rs` solo bank0 EVF / bank1 LCD trasero). El readout del
    sub-LCD superior **no se captura**. → el panel propio del mod se valida **funcionalmente** (watch-pcs del
    formateador + inspección del buffer de string), no visualmente.
  - Arranque por defecto = Movie-**AUTO** → el formateador no se ejecuta. Hay que llevar a Movie-MANUAL por
    `--actions` (UI) o pokeando la prop de modo de exposición de video (dirección aún por RE).
  - Incógnita a cerrar: si el HUD de shutter del **LCD trasero** en Movie-M usa el mismo formateador `0x54e88`
    → entonces el hook **sí** se vería en bank1. Test: Movie-M + parche + mirar bank1 + `--watch-pcs 0x504be88`.
- Cámara JSON: `engine:"unicorn"` obligatorio (Hypervisor solo macOS).

### Demostración visual en bank1 (LCD principal) — VERIFICADO
Hook demostrado funcional **y visualmente** en el LCD principal. ANTES (stock): `S.S. 60`; DESPUÉS (trampolín):
`S.S. 180` (1/60 @ 30p = round(36·30000/6000) = 180°). Variante 25p: `S.S. 150`. Mismo estado en las tres; la
única diferencia es el parche (md5 distinto).
- **Estado alcanzado:** foto-**M** (dial de modo = Manual), no Movie-M. Pero el readout de velocidad del LCD
  principal en foto-M lo dibuja **el mismo formateador** del mod → la demo sobre el panel visible es válida.
- **Corrección verificada:** en foto-M la cadena que dibuja el readout del LCD principal es renderer `0x504f6c8`
  → formateador `0x504be88` (= file+0x54e88) → rama rápida `0x504c138`. El builder `0x50330e0` (file+0x3c0e0)
  **NO** dispara en este estado → `0x54e88` no es exclusivo del DOTLCD. En Movie-M real podría usarse `0x50330e0`
  (builder de video) — sin confirmar (falta Q-menú fiable).
- **Control real del emulador (no poke):** el modo de exposición es un **PositionDial "mode"** (ADC canal 3,
  `ladder_controls.rs`): posiciones P/S/A/M/C1..C7/F(=MOVIE)/FILTER. Sintaxis: `{"set":{"control":"mode",
  "position":"M"}}`. Los `debug_keys` MMOD_*/S-* **NO** son inyectables por `press` (`keys.rs` no los conoce).
  `press`/`hold`/`release` usan nombres físicos (MENU/OK/Q/REAR±/FRONT±/…). Variantes de `--actions`: press, hold,
  release, set, gpio, poke, power_input, adc, hdmi, usb, picture, picture_ev, picture_focus…
- **Trampolín (in-place, 48 B, sin reempaquetar DAT):** hook en `0x504c138`; calcula `angle=round(36·fps_x1000/
  w20)` (w20=denom×100), escribe con el `itoa` del lazy-app `0x50250b8` (file+0x2e0b8) en el buffer `x19`, y salta
  a la cola del formateador. fps hardcodeado en la demo (30000/25000); en producción leer de la tabla OS 0x1cb6b00.
- **Pendiente de cierre:** (a) Movie-M real por Q-menú (`press Q` abre con la celda de exposición de video
  seleccionada; falta la acción fiable para cambiar su valor) y confirmar qué builder dibuja ahí; (b) el glifo "°"
  (el readout muestra "180" sin símbolo; el `itoa` solo escribe dígitos).
