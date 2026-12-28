# tools/

Scripts de RE/parcheo. **Apuntan a TU propio DAT 7.30** — este repo no incluye firmware.

Requisitos: `python3` + `capstone` (`pip install capstone`).

## Flujo
1. Coloca tu `FWUP0027.DAT` (7.30, sha256 `87c566c1…b13f731b`) fuera del repo, p.ej. `../fw730/`.
2. **Decodificar streams** (method4 = XOR 0xff + LZ):
   ```
   python3 -I m4decode.py            # decodifica stream_00/stream_01 y verifica SHA
   ```
   Salida esperada: stream_00 sha `a32a90b7`, stream_01 sha `86c8c9f0`.
3. **Aplicar parches 7.30** (Fix1 gate + Fix2 timing) y verificar diffs:
   ```
   python3 -I apply_730.py
   ```
4. Verificadores sueltos: `verify_fix1.py`, `verify_fix2.py`.
5. `find_fix1.py` — re-localiza el gate de Fix1 por firma estructural (capstone).

Ajusta las rutas de entrada/salida al principio de cada script según dónde pusiste tu DAT.
Los parches concretos están en [`../patches/FIX_SPEC_730.md`](../patches/FIX_SPEC_730.md).

## Nota
Estos scripts hacen interoperabilidad sobre firmware propio. No redistribuyen firmware:
solo lo leen desde tu copia local.
