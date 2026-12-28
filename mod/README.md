# Paquete del mod (SD) — X-H2S 7.30

El mod vive **entero en la SD** y se aplica **en RAM al boot** (loader FJMODP01 + lista de
parches + payload). **El DAT 7.30 (FWUP0027.DAT) NO se toca.** Los `file_off` son solo la
referencia para localizar dónde parchear la imagen en ejecución.

- [`patches.json`](patches.json) — lista de parches del mod, loader-agnóstica.
- [`../tools/build_mod.py`](../tools/build_mod.py) — ensambla y **verifica** cada parche activo
  contra los streams 7.30 reales (el `old` debe coincidir byte-a-byte), y emite los
  `stream_XX_fixed.bin` para boot-validar en el emulador.

```bash
python3 -I tools/build_mod.py --patches mod/patches.json \
  --streams /home/user/fuji/fw730_streams \
  --emit-fixed /tmp/mod_fixed
```

## Estado de montaje

| Función | Estado | Nota |
|---|---|---|
| AF timing 36→32 ms (Fix 2) | **active** (montado) | 3 words, verificado byte+disasm |
| AF gate (Fix 1) | **active** (montado) | 1 word (NOP). ⚠️ polaridad sin confirmar en cámara |
| Shutter Display (Speed/Angle) | pending_payload | RE completo + demo emulador; falta empaquetar trampolín |
| Film sim propia + Color Chrome video | pending_payload | RE + prototipo; falta cablear override de params; sin validar en cámara |
| S-curve focus pull | pending_re | diseño listo; falta RE del drive de foco (Ghidra local) |

**Activos = Fix 1 + Fix 2** (los `AFfix`). El resto queda declarado en `patches.json` con su
bloqueo, listo para montar en cuanto cierre su RE/empaquetado.

## Lo que falta para la tarjeta física real
1. Loader `sd-boot-v2-xp5-loader` + intérprete `FJMODP01` (open source, justjake/fujimod) —
   **no adjuntos en este entorno**. El FJMODP01 de openfugaku es solo de **emulador**
   (`mode:"emulator"`, `live_safe:false`), no escribe imagen de tarjeta.
2. Boot-validar la imagen **parcheada en RAM** en el emulador (hasta ahora solo el 7.30 stock).
3. Prueba en cámara real (único modo de validar el efecto de AF y la polaridad de Fix 1).

⚠️ **Fix 1:** no afirmar que "mejora el AF". La polaridad del branch contradice la etiqueta;
confirmar A/B en cámara antes de cualquier release.
