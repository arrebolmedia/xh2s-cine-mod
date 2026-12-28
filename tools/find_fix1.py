import capstone, struct
md = capstone.Cs(capstone.CS_ARCH_ARM64, capstone.CS_MODE_LITTLE_ENDIAN)

# 7.31 app stream (patched: 1 NOP at 0x77e504) -> restore to get original
s31 = bytearray(open('/home/user/fuji/stream_01_fix1.bin','rb').read())
struct.pack_into('<I', s31, 0x77e504, 0x540000e0)  # restore b.eq
VA31 = 0x2cca000

def disasm(buf, start, end, base):
    for i in md.disasm(bytes(buf[start:end]), base+start):
        yield i

print("===== 7.31 gate function (ref) 0x77e4f0..0x77e5f0 =====")
for i in disasm(s31, 0x77e4f0, 0x77e5f0, VA31):
    print(f"  {i.address:#09x}  {i.mnemonic:<7}{i.op_str}")

print("\n===== buscar la función en 7.30 app stream =====")
s30 = open('/home/user/fuji/fw730_streams/stream_01.bin','rb').read()
VA30 = 0x2cca000
# ancla: mov x5,#0x2cc ; mov w4,#2 ; mov w3,#0x800
anchor = struct.pack('<III', 0xd2805985, 0x52800044, 0x52810003)
import re
hits=[m.start() for m in re.finditer(re.escape(anchor), s30)]
print(f"ancla (mov x5,#0x2cc;mov w4,#2;mov w3,#0x800): {len(hits)} hit(s)")
for h in hits:
    print(f"  anchor file_off={h:#x}  VA={VA30+h:#x}")
    # disasm back-context to find cmp w1,#2 ; b.eq  (the gate)
    start=max(0,h-0x90)
    gate=None
    insns=list(md.disasm(s30[start:h+0x50], VA30+start))
    for idx,i in enumerate(insns):
        if i.mnemonic=='cmp' and i.op_str=='w1, #2' and idx+1<len(insns) and insns[idx+1].mnemonic=='b.eq':
            gate=insns[idx+1]
            print(f"    GATE 7.30: cmp w1,#2 @ {i.address:#x} ; b.eq @ {gate.address:#x} -> {gate.op_str}")
            foff=gate.address-VA30
            w=struct.unpack_from('<I',s30,foff)[0]
            print(f"    b.eq file_off={foff:#x}  word={w:#010x}  bytes LE={w.to_bytes(4,'little').hex(' ')}")
    if gate is None:
        print("    (no se encontró cmp w1,#2;b.eq en el back-context; muestro disasm)")
        for i in insns[-24:]: print(f"      {i.address:#x} {i.mnemonic} {i.op_str}")
