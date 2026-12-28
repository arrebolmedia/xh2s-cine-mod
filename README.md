# X-H2S CINE Mod (limpio) — firmware 7.30

Mod limpio y propio para la Fujifilm **X-H2S** en firmware **7.30**, orientado a video:
parches de bytes verificados + funciones nuevas en investigación. Interoperabilidad sobre
hardware propio (RE autorizado de la cámara del autor).

## Qué es / qué NO es
- **Es:** nuestros propios parches (diffs de bytes), diseños de funciones y RE sintetizada.
- **NO es:** firmware de Fujifilm ni código de terceros. Este repo **no contiene** el DAT,
  los streams decodificados ni los clones de `justjake/fujimod` / `openfugaku-tools`
  (ver `.gitignore`). Para reproducir, apunta las herramientas a **tu propio** DAT 7.30.

## Estado (tablero)
Ver [`docs/DEV_BOARD.md`](docs/DEV_BOARD.md). Resumen:

| Función | Clase | Estado |
|---|---|---|
| Mod limpio (Fix1 gate + Fix2 timing) | parches de bytes | **parches verificados**, falta armar tarjeta SD-boot |
| S-curve focus pull (cinematic) · **default** | lógica AF inyectada | **diseño listo** (`tools/scurve_model.py` + perfil JSON); parche pendiente de RE del drive de foco |
| False color | overlay monitor | diseño listo; HW-zebra = 1 banda / full-band = OSD-SW |
| Shutter angle | ajustes/comportamiento | **RE completo + DEMOSTRADO en emulador** (readout 60→180° en el LCD principal) |
| 4K open-gate | modo de grabación | **probable factible** (gate-SW, ~30p) |
| 120fps sin recorte | modo de grabación | **probable tope-HW** (ancho de banda de lectura) |
| Halation (foto) | imagen revelada | factible; reusa cadena Clarity; RE de hook en curso |
| Grano selectivo (foto) | imagen revelada | factible con reservas; pasada SW nueva |
| Halation / grano (video) | imagen revelada | tope-HW (Clarity solo-foto; rate de video) |
| **Film sims propias** | imagen revelada | **RE resuelto**: datos por-etapa RIFP + banco de 8 LUTs 3D; prototipable en emulador |
| **Color Chrome en video** | imagen revelada | **gate de software** (no tope-HW); vía de inyección por confirmar |

## Estructura
- `patches/` — specs de parches de bytes (7.30, con 7.31 de referencia).
- `docs/` — diseños de funciones y RE sintetizada por subsistema.
- `tools/` — scripts de decode/aplicación/verificación (apuntan a tu DAT).

## Plataforma
X-H2S, procesador XP5 (AArch64 LE, ThreadX), sensor stacked X-Trans 5 HS. FW 7.30
(FWUP0027.DAT, sha256 `87c566c1…b13f731b`, 110,302,568 B).

## Legal
RE para interoperabilidad sobre hardware propio. No redistribuye firmware. Úsese bajo
tu propia responsabilidad; modificar firmware puede inutilizar la cámara.
