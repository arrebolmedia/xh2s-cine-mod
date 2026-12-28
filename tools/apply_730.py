import struct, hashlib, shutil
SR='/home/user/fuji/fw730_streams'
# Fix 2 en stream_00
s0=bytearray(open(f'{SR}/stream_00.bin','rb').read())
fix2=[(0x2e11fc,0x52919415,0x528fa015),(0x2e14a0,0x52919415,0x528fa015),(0x2e14c0,0x52919400,0x528fa000)]
for off,old,new in fix2:
    got=struct.unpack_from('<I',s0,off)[0]
    assert got==old, f"stream_00 @{off:#x}: {got:#x} != {old:#x}"
    struct.pack_into('<I',s0,off,new)
open(f'{SR}/stream_00_fixed.bin','wb').write(s0)
# Fix 1 en stream_01
s1=bytearray(open(f'{SR}/stream_01.bin','rb').read())
off,old,new=0x77e360,0x540000e0,0xd503201f
got=struct.unpack_from('<I',s1,off)[0]
assert got==old, f"stream_01 @{off:#x}: {got:#x} != {old:#x}"
struct.pack_into('<I',s1,off,new)
open(f'{SR}/stream_01_fixed.bin','wb').write(s1)

# diffs
def diff(a,b):
    A=open(a,'rb').read(); B=open(b,'rb').read()
    return [(i, A[i:i+1].hex(), B[i:i+1].hex()) for i in range(len(A)) if A[i]!=B[i]]
print("stream_00 diffs (Fix2):")
for i,o,n in diff(f'{SR}/stream_00.bin',f'{SR}/stream_00_fixed.bin'): print(f"  off={i:#x}  {o}->{n}")
print("stream_01 diffs (Fix1):")
for i,o,n in diff(f'{SR}/stream_01.bin',f'{SR}/stream_01_fixed.bin'): print(f"  off={i:#x}  {o}->{n}")
print("\nsha256 parcheados:")
for n in ['stream_00_fixed','stream_01_fixed']:
    print(f"  {n}: {hashlib.sha256(open(f'{SR}/{n}.bin','rb').read()).hexdigest()}")
