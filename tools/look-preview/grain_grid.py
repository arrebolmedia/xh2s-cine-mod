#!/usr/bin/env python3
# Grain exploration grid: size (coarse) x amount (roughness), halation fixed (L03-ish), pelin en sombras.
import sys, os, numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from PIL import Image, ImageDraw, ImageFont
import halation_grain as hg

def main():
    inp, outdir = sys.argv[1], sys.argv[2]
    os.makedirs(outdir, exist_ok=True)
    arr, (w, h) = hg.load(inp)
    base = hg.halation(arr, w, strength=0.79, thr_lo=0.57)   # halation fijo = L03

    sizes  = [("Small",1.0), ("Med",1.8)]                     # Big descartado (muy cargado)
    amts   = [("suave",0.030), ("medio",0.040), ("fuerte",0.050)]   # NUESTROS niveles de cantidad
    tiles, labels = [], []
    for sname, coarse in sizes:
        for aname, a in amts:
            img = hg.grain(base, w, amount=a, coarse=coarse, shadow_floor=0.13)
            hg.save(img, f"{outdir}/grain_{sname}_{aname}.png")
            tw=300; th=int(h*tw/w)
            tiles.append(Image.fromarray((np.clip(img,0,1)*255+0.5).astype(np.uint8)).resize((tw,th), Image.BILINEAR))
            labels.append(f"{sname} / {aname} ({a:.3f})")
    cols = 4; rows = (len(tiles)+cols-1)//cols
    tw,th = tiles[0].size; lab_h=24; pad=6
    cw,ch = tw+pad*2, th+lab_h+pad*2
    sheet = Image.new("RGB",(cols*cw, rows*ch),(18,18,18))
    d = ImageDraw.Draw(sheet)
    try: font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",15)
    except Exception: font = ImageFont.load_default()
    for i,(tile,lab) in enumerate(zip(tiles,labels)):
        c,r = i%cols, i//cols; x,y = c*cw+pad, r*ch+pad
        sheet.paste(tile,(x,y)); d.text((x,y+th+4),lab,fill=(235,235,235),font=font)
    sheet.save(f"{outdir}/grain_grid.png")
    print("done; grid + 12 in", outdir)

if __name__ == "__main__":
    main()
