#!/usr/bin/env python3
# Verificación independiente del parche Fix 2 (timing 36->32 ms) en stream_00.bin.
# Confirma byte a byte los 5 sitios MOVZ #36000, aplica Opción 1 a una copia y verifica el diff.
import struct, shutil, os
from capstone import Cs, CS_ARCH_ARM64, CS_MODE_LITTLE_ENDIAN
md = Cs(CS_ARCH_ARM64, CS_MODE_LITTLE_ENDIAN)

BIN='/home/user/fuji/fujifilm-x-h2s-firmware-tools/unpacked/stream_00_0x300274.bin'
BASE=0x1421000
d=bytearray(open(BIN,'rb').read())

# sitios reportados: (VA, file_off, reg, old_word_esperada, rol)
SITES=[
 (0x17021fc,0x2e11fc,'w21',0x52919415,'margen (Opcion1)'),
 (0x1702394,0x2e1394,'w2', 0x52919402,'ventana msub'),
 (0x17024a0,0x2e14a0,'w21',0x52919415,'margen (Opcion1)'),
 (0x17024c0,0x2e14c0,'w0', 0x52919400,'margen->cmp deadline (Opcion1)'),
 (0x1702888,0x2e1888,'w1', 0x52919401,'ventana msub'),
]
def disone(word):
    b=struct.pack('<I',word)
    for i in md.disasm(b,0): return f'{i.mnemonic} {i.op_str}'
    return '(no decodifica)'

print("== VERIFICACIÓN DE LOS 5 SITIOS (byte a byte) ==")
ok=True
for va,off,reg,oldw,rol in SITES:
    actual=struct.unpack_from('<I',d,off)[0]
    match = (actual==oldw)
    dis=disone(actual)
    is36000 = ('0x8ca0' in dis) or (' #36000' in dis) or dis.endswith('#0x8ca0')
    print(f"VA {va:#x} off {off:#x} {reg:>3} [{rol}]")
    print(f"   word actual = {actual:#010x}  esperado = {oldw:#010x}  match={match}")
    print(f"   disasm = '{dis}'  es_36000={is36000}")
    if not (match and is36000): ok=False
print("\nTODOS LOS SITIOS COINCIDEN Y SON MOVZ #36000:", ok)

# Codificación nueva: mismo MOVZ con imm16=0x7d00 (32000). word = 0x52800000 | (0x7d00<<5) | Rd
def newword(oldw):
    Rd = oldw & 0x1f
    return 0x52800000 | (0x7d00<<5) | Rd
print("\n== CODIFICACIÓN NUEVA (#32000) por sitio ==")
for va,off,reg,oldw,rol in SITES:
    nw=newword(oldw)
    print(f"VA {va:#x} {reg:>3}: {oldw:#010x} '{disone(oldw)}'  ->  {nw:#010x} '{disone(nw)}'  bytesLE {struct.pack('<I',nw).hex()}")

# Opción 1 = solo subtrahendos del margen: 0x17021fc, 0x17024a0, 0x17024c0
OPT1_OFFS={0x2e11fc,0x2e14a0,0x2e14c0}
if ok:
    p=bytearray(d)
    changed=[]
    for va,off,reg,oldw,rol in SITES:
        if off in OPT1_OFFS:
            nw=newword(oldw); struct.pack_into('<I',p,off,nw); changed.append((off,oldw,nw))
    out='/home/user/fuji/stream_00_fix2_opt1.bin'
    open(out,'wb').write(p)
    # verificar diff exacto
    diffs=[i for i in range(len(d)) if d[i]!=p[i]]
    words_changed=sorted(set(i-(i%4) for i in diffs))
    print(f"\n== PARCHE OPCIÓN 1 APLICADO a copia: {out} ==")
    print(f"   bytes distintos: {len(diffs)}  palabras distintas: {len(words_changed)}")
    print(f"   offsets de palabra cambiados: {[hex(w) for w in words_changed]}")
    print(f"   esperado: {sorted(hex(o) for o in OPT1_OFFS)}")
    exact = set(words_changed)==OPT1_OFFS
    print(f"   DIFF EXACTO = solo los 3 sitios de Opción 1: {exact}")
    for off,ow,nw in changed:
        print(f"   {off:#x}: {disone(ow)} -> {disone(nw)}")
