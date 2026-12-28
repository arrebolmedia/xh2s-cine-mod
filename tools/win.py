#!/usr/bin/env python3
import sys, struct
from capstone import Cs, CS_ARCH_ARM64, CS_MODE_LITTLE_ENDIAN
md=Cs(CS_ARCH_ARM64,CS_MODE_LITTLE_ENDIAN)
BIN='/home/user/fuji/fujifilm-x-h2s-firmware-tools/unpacked/stream_00_0x300274.bin'
BASE=0x1421000
d=open(BIN,'rb').read()
def dump(a0,a1,tag):
    print(f"== {tag}  [{a0:#x}..{a1:#x}] ==")
    off=a0-BASE
    for i in md.disasm(d[off:off+(a1-a0)],a0):
        print(f'0x{i.address:08x}:  {i.mnemonic:7} {i.op_str}')
dump(0x17021f0,0x1702210,'margen 1 (0x17021fc)')
dump(0x1702498,0x17024e0,'deadline: margenes + cmp/ccmp/cset/csel/str')
