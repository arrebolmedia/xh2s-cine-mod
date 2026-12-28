#!/usr/bin/env python3
import struct
from capstone import Cs, CS_ARCH_ARM64, CS_MODE_LITTLE_ENDIAN
md=Cs(CS_ARCH_ARM64,CS_MODE_LITTLE_ENDIAN)
BIN='/home/user/fuji/fujifilm-x-h2s-firmware-tools/unpacked/stream_01_0x840274.bin'
BASE=0x2cca000
d=open(BIN,'rb').read()
def dis(va):
    off=va-BASE
    w=struct.unpack_from('<I',d,off)[0]
    ins=next(md.disasm(d[off:off+4],va),None)
    return off,w,(f'{ins.mnemonic} {ins.op_str}' if ins else '(no decode)')

print("== sitios del gate de descarte (Fix 1) ==")
SITES=[
 (0x03448500,'cmp w1,#2 (gate estado==2)'),
 (0x03448504,'b.eq -> candidato NOP'),
 (0x034485c4,'b.le (defocus<=umbral -> conserva)'),
 (0x03448578,'str w4 (valido=2, invalida)'),
 (0x03448584,'str w3 (campo=0x800, invalida)'),
]
for va,tag in SITES:
    off,w,txt=dis(va)
    print(f"VA {va:#x} off {off:#x}  word={w:#010x}  bytesLE={struct.pack('<I',w).hex()}  '{txt}'   [{tag}]")

# NOP de ARMv8 = 0xd503201f  -> bytes LE 1f 20 03 d5
nop=0xd503201f
print(f"\nNOP esperado: word={nop:#010x} bytesLE={struct.pack('<I',nop).hex()}  '{next(md.disasm(struct.pack('<I',nop),0)).mnemonic}'")

# Verificar que NOP en 0x03448504 'cae' a 0x3448508 (la instrucción siguiente = ruta conservar)
off,w,txt=dis(0x03448508)
print(f"\nSiguiente instr tras 0x03448504 (ruta 'conservar' si se NOPea el b.eq):")
print(f"  VA 0x3448508 off {off:#x}  '{txt}'")