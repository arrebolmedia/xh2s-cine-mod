#!/usr/bin/env python3
# Re-localiza el gate de Fix 1 en 7.30 por firma de BYTES (sin desensamblado).
# Reescrito contra 7.30. La version anterior usaba capstone sobre 7.31 (stale).
#
# Metodo: el gate (b.eq) esta a un delta fijo de un ancla de 3 instrucciones muy
# distintiva, inmediatamente posterior en la misma funcion:
#     ancla = mov x5,#0x2cc ; mov w4,#2 ; mov w3,#0x800
#           = bytes LE  85 59 80 d2  44 00 80 52  03 00 81 52
#   7.30: ancla file_off 0x77e3b8 (unica) ; gate = ancla - 0x58 = 0x77e360
# Si una build mueve el codigo, el ancla sigue siendo unica y el delta se mantiene
# mientras la estructura de la funcion no cambie; el script reporta lo que encuentre.
import struct, re, sys, os

SR = os.environ.get('FW730_STREAMS', '/home/user/fuji/fw730_streams')
BASE = 0x2cca000
ANCHOR = struct.pack('<III', 0xd2805985, 0x52800044, 0x52810003)  # mov x5,#0x2cc;mov w4,#2;mov w3,#0x800
GATE_DELTA = -0x58     # gate b.eq respecto al ancla (medido en 7.30)
BEQ = 0x540000e0       # b.eq esperado en el gate
NOP = 0xd503201f

s = open(f'{SR}/stream_01.bin', 'rb').read()
hits = [m.start() for m in re.finditer(re.escape(ANCHOR), s)]
print(f"ancla (mov x5,#0x2cc; mov w4,#2; mov w3,#0x800): {len(hits)} hit(s)")
if not hits:
    print("  NO se encontro el ancla -> la firma cambio; revisar manualmente.")
    sys.exit(1)

rc = 0
for h in hits:
    gate = h + GATE_DELTA
    w = struct.unpack_from('<I', s, gate)[0]
    print(f"  ancla off={h:#x} (VA {BASE+h:#x})")
    print(f"    gate = ancla{GATE_DELTA:+#x} = off {gate:#x} (VA {BASE+gate:#x})  word={w:#010x}  bytesLE={struct.pack('<I',w).hex()}")
    if w == BEQ:
        print("    -> coincide con b.eq original (gate SIN parchar). Fix1 iria aqui.")
    elif w == NOP:
        print("    -> ya es NOP (Fix1 aplicado).")
    else:
        print("    -> NO es b.eq ni NOP: el delta o la estructura cambiaron; revisar.")
        rc = 1
sys.exit(rc)
