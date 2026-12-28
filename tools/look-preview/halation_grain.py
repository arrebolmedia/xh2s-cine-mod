#!/usr/bin/env python3
# Look preview: halation (highlight bloom, reddish) + film grain, on an already-developed PNG.
# This is a LOOK prototype (our own post-process), not the camera's algorithm.
import sys, numpy as np
from PIL import Image, ImageFilter

def load(path):
    im = Image.open(path).convert("RGB")
    return np.asarray(im).astype(np.float32) / 255.0, im.size

def save(arr, path):
    a = np.clip(arr, 0.0, 1.0) * 255.0 + 0.5
    Image.fromarray(a.astype(np.uint8), "RGB").save(path)

def luma(arr):
    return 0.2126*arr[...,0] + 0.7152*arr[...,1] + 0.0722*arr[...,2]

def gblur(arr, radius):
    # blur each channel via PIL
    a = np.clip(arr,0,1)*255.0
    im = Image.fromarray(a.astype(np.uint8), "RGB").filter(ImageFilter.GaussianBlur(radius))
    return np.asarray(im).astype(np.float32)/255.0

def smoothstep(e0, e1, x):
    t = np.clip((x-e0)/max(1e-6,(e1-e0)), 0.0, 1.0)
    return t*t*(3-2*t)

def halation(arr, w, strength=1.6, thr_lo=0.45, thr_hi=0.80, tint=(1.0,0.26,0.10)):
    l = luma(arr)
    mask = smoothstep(thr_lo, thr_hi, l)[...,None]          # highlights contribute
    halo_src = arr * mask                                    # bright areas keep their color
    r = max(6.0, w*0.022)                                    # bleed radius ~ 2.2% of width
    halo = gblur(halo_src, r) * 0.55 + gblur(halo_src, r*2.2) * 0.45   # two-scale spread
    # CONTORNOS: el halo solo donde se derrama FUERA de la fuente brillante (no lava la propia alta luz)
    mask_soft = gblur(np.repeat(mask, 3, axis=2), r*0.4)[..., :1]   # penumbra suave del borde (1ch)
    bleed = halo * (1.0 - mask_soft)                         # anillo rojo alrededor de los brillos
    tinted = bleed * np.array(tint, np.float32)[None,None,:] * strength
    tinted = np.clip(tinted, 0, 1.5)
    # screen blend + additive so the red halo is clearly visible around highlights
    screen = 1.0 - (1.0-arr)*(1.0-np.clip(tinted,0,1))
    out = np.clip(screen + tinted*0.55, 0.0, 1.0)
    return out

def grain(arr, w, amount=0.055, coarse=1.6, seed=7, shadow_floor=0.22):
    rng = np.random.default_rng(seed)
    h, wid = arr.shape[0], arr.shape[1]
    # generate at lower res then upscale -> coarser, film-like grain
    gh, gw = max(2,int(h/coarse)), max(2,int(wid/coarse))
    n = rng.standard_normal((gh, gw)).astype(np.float32)
    nim = Image.fromarray(((np.clip(n,-3,3)/6.0+0.5)*255).astype(np.uint8)).resize((wid,h), Image.BILINEAR)
    n = (np.asarray(nim).astype(np.float32)/255.0 - 0.5)*6.0
    l = luma(arr)
    # clean shadows: grain decays to 0 below ~0.12 luma, full in mids/highs
    sgate = smoothstep(0.06, 0.30, l)          # 0 in deep shadows -> clean shadows when shadow_floor=0
    mid = 0.70 + 0.30*(4.0*l*(1.0-l))
    amp = (shadow_floor + (1.0-shadow_floor)*sgate) * mid
    out = arr + (n*amount*amp)[...,None]
    return out

def main():
    inp, outdir, prefix = sys.argv[1], sys.argv[2], sys.argv[3]
    arr, (w,h) = load(inp)
    import os; os.makedirs(outdir, exist_ok=True)
    # 3 niveles de halation
    lv = {
        "hal1": halation(arr, w, strength=0.8, thr_lo=0.55, thr_hi=0.88),
        "hal2": halation(arr, w, strength=1.6, thr_lo=0.45, thr_hi=0.80),
        "hal3": halation(arr, w, strength=2.6, thr_lo=0.35, thr_hi=0.72),
    }
    for k, v in lv.items():
        save(v, f"{outdir}/{prefix}_{k}.png")
    save(grain(arr, w),           f"{outdir}/{prefix}_grain.png")
    save(grain(lv["hal2"], w),    f"{outdir}/{prefix}_hal2_grain.png")
    print("done:", prefix)

if __name__ == "__main__":
    main()
