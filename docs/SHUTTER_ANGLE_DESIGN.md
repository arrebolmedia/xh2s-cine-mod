# Shutter Angle X-H2S 7.30 — spec de la función (réplica de fujimodcine)

Clase: **ajustes/comportamiento** (no toca imagen grabada ni sensor). De las más tratables.
No se "extrae" código de fujimodcine (su mod es cerrado); se **replica** sobre 7.30.

## Qué hace
1. El usuario elige un **ángulo**: 45° · 90° · 144° · 172.8° · 180° · 270° · 360°.
2. Se calcula la velocidad de obturación: `1/denom`, con `denom = 360 × fps / ángulo`.
3. **Al cambiar los fps, el ángulo se mantiene** → se recalcula y re-escribe la velocidad.
4. Toggle de **display**: mostrar ángulo en vez de velocidad en el readout.
5. Requiere modo **MANUAL** con **FLICKERLESS S.S. off** (igual que fujimodcine).

## Math (ángulo → velocidad)
`denom = round_a_paso_disponible(360 × fps / ángulo)`

| Ángulo | @23.98p | @25p | @29.97p | @50p | @59.94p |
|--------|---------|------|---------|------|---------|
| 360°   | 1/24    | 1/25 | 1/30    | 1/50 | 1/60    |
| 270°   | 1/32    | 1/33 | 1/40    | 1/67 | 1/80    |
| 180°   | 1/48    | 1/50 | 1/60    | 1/100| 1/120   |
| 172.8° | 1/50    | 1/52 | 1/62    | 1/104| 1/125   |
| 144°   | 1/60    | 1/62 | 1/75    | 1/125| 1/150   |
| 90°    | 1/96    | 1/100| 1/120   | 1/200| 1/240   |
| 45°    | 1/192   | 1/200| 1/240   | 1/400| 1/480   |

(La cámara tiene pasos discretos de SS; se elige el paso disponible más cercano. El valor exacto
elegido se escribe en la propiedad de SS, como si el usuario lo hubiera puesto.)

## Anclas en 7.30 (verificadas por catálogo/strings; falta resolver ID→handler)
- Shutter speed (manual): `UI_SETP_SHUTTER_SPEED_M`=2207, `UI_SETP_SHUTTER_SPEED`=2205.
- Readout de shutter: `UI_SETP_DOTLCD_SHUTTERSPEED`=2746 (string "1/48" en stream_00 @off 5222328).
- Frame rate video: `UI_SETP_DOTLCD_MOVIEFPS`=2681, `UI_SETP_HS_MOVIE_FPS_REC`=1601, `UI_SETP_HS_MOVIE_MODE`=1598.
- Flickerless: strings FLICKERLESS en stream_01 @8377243/8380572; `UI_SETP_HIFREQ_FLICKERLESS_MOVIE`=2090.
- Cluster de handlers SHUTTER: stream_00 ~off 5232364+, stream_01 ~off 8370052+.

## Plan de implementación
1. **Estado del mod**: ángulo elegido + flag display-angle (persistido en la SD como los demás).
2. **Hook de recálculo**: al cambiar fps (o el ajuste de modo de video), leer fps → calcular denom →
   escribir la propiedad de SS (2207). Punto de enganche: el setter/notify de `UI_SETP_DOTLCD_MOVIEFPS`
   / `HS_MOVIE_FPS_REC`, o el handler de cambio de REC mode.
3. **Hook de display**: cuando display-angle está on, formatear el readout como "180°" en lugar de "1/48"
   (interceptar el formateador del readout de SS, el que usa 2746 / la string "1/48").
4. **Guardas**: solo activo en MANUAL + FLICKERLESS off (chequear 2090); si no, no interferir.

## Dependencia de RE (pendiente)
Resolver ID→handler/almacenamiento necesita las **tablas de propiedades** (kernel/lazy-app) que se
están decodificando ahora en el workflow de FC. En cuanto aterricen, se cierra el RE de los dos hooks.

## Validación en emulador
Parcial: el emulador renderiza el readout de SS (vimos "ISO A640" y el HUD). Se puede fijar fps y SS y
observar el readout (display-angle + recálculo). El comportamiento "mantener ángulo al cambiar fps" se
observa cambiando fps en el emulador. No requiere cámara para el grueso (a diferencia de grano/halation).
