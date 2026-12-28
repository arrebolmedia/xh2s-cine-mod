import sys, struct, hashlib

def decode_method4(source, mask=0):
    def w(o): return struct.unpack_from('<I', source, o)[0] ^ (mask*0x01010101 & 0xffffffff)
    unpacked = w(0); packed = w(4); pages = w(8); page_size = w(12); method = w(16)
    assert page_size == 0x4000, f"page_size {page_size:#x}"
    assert method == 4, f"method {method}"
    assert 20 <= packed <= len(source), f"packed {packed} len {len(source)}"
    body = source[20:packed]
    out = bytearray()
    pos = 0; L=len(body)
    while pos < L:
        cmd = body[pos] ^ mask; pos += 1
        if cmd < 0x80:
            cnt = cmd
            assert cnt>0 and pos+cnt<=L
            if mask==0: out += body[pos:pos+cnt]
            else: out += bytes(b^mask for b in body[pos:pos+cnt])
            pos += cnt
        else:
            second = body[pos] ^ mask; pos += 1
            dist = ((cmd & 0x7f)<<4) | (second>>4)
            length = second & 15
            assert dist>0 and dist<=len(out) and length>0
            start = len(out)-dist
            if dist==1:
                out += bytes([out[start]])*length
            else:
                end=len(out)+length
                while len(out)<end:
                    c=min(len(out)-start, end-len(out))
                    out += out[start:start+c]
    assert len(out)==unpacked, f"got {len(out)} want {unpacked}"
    return bytes(out)

dat = open(sys.argv[1],'rb').read()
streams = {
  'stream_00': (0x300274, 'a32a90b7efefaebcf3b9c3f076cb23f82c1f4dda45bf828a024487fc0fb06c16', 0x1421000),
  'stream_01': (0x840274, '86c8c9f01ae6840f791bffea050e8442ff9e967b6b7cbbb7f9d8141dd41d764f', 0x2cca000),
}
import os
os.makedirs('/home/user/fuji/fw730_streams', exist_ok=True)
decoded={}
for name,(off,want_sha,va) in streams.items():
    dec = decode_method4(dat[off:], mask=0xff)
    sha = hashlib.sha256(dec).hexdigest()
    ok = 'OK' if sha==want_sha else 'MISMATCH'
    print(f"{name}: {len(dec)} bytes  sha={sha[:16]}…  {ok}  va_base={va:#x}")
    p=f'/home/user/fuji/fw730_streams/{name}.bin'
    open(p,'wb').write(dec); decoded[name]=(dec,va)

# Fix 2: buscar las 3 MOVZ #36000 en stream_00
s0,va0 = decoded['stream_00']
import re
for patt,label in [(b'\x15\x94\x91\x52','movz w21,#0x8ca0 (0x52919415)'),
                   (b'\x00\x94\x91\x52','movz w0,#0x8ca0 (0x52919400)')]:
    hits=[m.start() for m in re.finditer(re.escape(patt), s0)]
    print(f"\nFix2 {label}: {len(hits)} hits")
    for h in hits:
        print(f"   file_off={h:#x}  VA={va0+h:#x}")
