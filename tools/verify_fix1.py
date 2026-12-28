#!/usr/bin/env python3
# Verificacion de Fix 1 (gate de descarte en la ruta de medicion de AF) en 7.30.
# Reescrito contra 7.30: offsets verificados, SIN desensamblado (solo comparacion de bytes).
#
#   Fix 1 = NOP del b.eq que enruta STATE==2 al bloque de descarte.
#   7.30: stream_01 file_off 0x77e360  (VA 0x3448360, BASE 0x2cca000)
#         original b.eq = 0x540000e0  ->  NOP = 0xd503201f
#
# CAVEAT (RE_AF.md): que esto "mejore el AF" es incierto estaticamente; falta confirmarlo
# en camara. El parche en si (NOP en ese sitio) si esta verificado.
import struct, sys, os

SR = os.environ.get('FW730_STREAMS', '/home/user/fuji/fw730_streams')
BASE = 0x2cca000
GATE_OFF = 0x77e360
BEQ = 0x540000e0      # b.eq original (gate activo)
NOP = 0xd503201f      # ARMv8 NOP (gate anulado = Fix1 aplicado)

def word(buf, off):
    return struct.unpack_from('<I', buf, off)[0]

def check(path, label):
    if not os.path.exists(path):
        print(f"  [{label}] no existe: {path}")
        return None
    w = word(open(path, 'rb').read(), GATE_OFF)
    if w == BEQ:
        estado = "SIN parchar (gate activo, b.eq)"
    elif w == NOP:
        estado = "Fix1 APLICADO (NOP)"
    else:
        estado = "INESPERADO (ni b.eq ni NOP) -> offset incorrecto o binario distinto"
    print(f"  [{label}] off {GATE_OFF:#x} (VA {BASE+GATE_OFF:#x})  word={w:#010x}  bytesLE={struct.pack('<I',w).hex()}  -> {estado}")
    return w

print("== Fix 1 (gate de descarte, ruta de medicion de AF) — 7.30 ==")
orig = check(f'{SR}/stream_01.bin', 'stream_01 original')
fixed = check(f'{SR}/stream_01_fixed.bin', 'stream_01_fixed')

print(f"\n  esperado original : {BEQ:#010x}  (b.eq)")
print(f"  esperado parchado : {NOP:#010x}  (NOP, bytesLE {struct.pack('<I',NOP).hex()})")

ok = (orig == BEQ)
if fixed is not None:
    ok = ok and (fixed == NOP)
print("\nRESULTADO:", "OK" if ok else "REVISAR")
sys.exit(0 if ok else 1)
