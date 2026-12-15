import sys
import numpy as np
from PIL import Image

BG = np.array([0x10, 0x20, 0x30], dtype=np.int32)

def load(p):
    return np.asarray(Image.open(p).convert("RGB")).astype(np.int32)

def edge_widths(a):
    lum = np.abs(a - BG).max(axis=2).astype(np.float64) / 220.0
    lum = np.clip(lum, 0, 1)
    widths = []
    h, w = lum.shape
    for y in range(h):
        row = lum[y]
        x = 1
        while x < w - 1:
            if row[x - 1] < 0.1 <= row[x]:
                x0 = x
                while x < w and row[x] < 0.9:
                    x += 1
                if x < w:
                    widths.append(x - x0)
                continue
            x += 1
    if not widths:
        return None
    arr = np.array(widths, dtype=np.float64)
    return len(arr), float(arr.mean()), float(np.median(arr)), float(np.percentile(arr, 90))

for label, path in [("legacy", sys.argv[1]), ("skia", sys.argv[2]), ("editor", sys.argv[3])]:
    a = load(path)
    r = edge_widths(a)
    print(label, r)

# Save enlarged crops of the text band for visual inspection.
for label, path in [("legacy", sys.argv[1]), ("skia", sys.argv[2]), ("editor", sys.argv[3])]:
    im = Image.open(path).convert("RGB")
    w, h = im.size
    crop = im.crop((int(w*0.36), int(h*0.24), int(w*0.64), int(h*0.42)))
    crop = crop.resize((crop.width * 3, crop.height * 3), Image.NEAREST)
    out = f"tools/typography-bench/out/crop_{label}.png"
    crop.save(out)
    print("saved", out, crop.size)
