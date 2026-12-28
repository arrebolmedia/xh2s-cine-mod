#!/usr/bin/env python3
# 12-level halation+grain gamma (shadows CLEAN: no grain in shadows) + contact sheet.
import sys, os, numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))  # my own module dir (-I strips it)
from PIL import Image, ImageDraw, ImageFont
import halation_grain as hg

def main():
    inp, outdir = sys.argv[1], sys.argv[2]
    os.makedirs(outdir, exist_ok=True)
    arr, (w, h) = hg.load(inp)
    N = 12
    tiles, labels = [], []
    for i in range(N):
        t = i/(N-1)
        hal_s   = 0.30 + t*(3.00-0.30)          # halation strength 0.30 -> 3.00
        hal_lo  = 0.62 - t*(0.62-0.33)          # threshold lowers -> more bloom area
        gr_amt  = 0.012 + t*(0.085-0.012)       # grain amount
        img = hg.halation(arr, w, strength=hal_s, thr_lo=hal_lo)
        img = hg.grain(img, w, amount=gr_amt, shadow_floor=0.13)  # un pelin de grano en sombras
        hg.save(img, f"{outdir}/gamma_L{i+1:02d}.png")
        # thumbnail for the sheet
        tw = 300; th = int(h*tw/w)
        tiles.append(Image.fromarray((np.clip(img,0,1)*255+0.5).astype(np.uint8)).resize((tw,th), Image.BILINEAR))
        labels.append(f"L{i+1:02d}  hal {hal_s:.2f} / grano {gr_amt:.3f}")
    # contact sheet 4 cols x 3 rows
    cols, rows = 4, 3
    tw, th = tiles[0].size
    lab_h = 24; pad = 6
    cw, ch = tw+pad*2, th+lab_h+pad*2
    sheet = Image.new("RGB", (cols*cw, rows*ch), (18,18,18))
    d = ImageDraw.Draw(sheet)
    try: font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 15)
    except Exception: font = ImageFont.load_default()
    for i,(tile,lab) in enumerate(zip(tiles,labels)):
        c,r = i%cols, i//cols
        x,y = c*cw+pad, r*ch+pad
        sheet.paste(tile,(x,y))
        d.text((x, y+th+4), lab, fill=(235,235,235), font=font)
    sheet.save(f"{outdir}/gamma_contactsheet.png")
    print("done; sheet + 12 levels in", outdir)

if __name__ == "__main__":
    main()
