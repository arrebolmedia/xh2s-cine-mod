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

## Hook de display (velocidad↔ángulo) — PENDIENTE
El frente de RE del formateador del readout de shutter (consumidor de la string "1/48",
readout DOTLCD_SHUTTERSPEED 2746) volvió a quedar stub. Re-correr: localizar la función que formatea
el texto del shutter en el HUD y el punto para sustituir por "180°".
