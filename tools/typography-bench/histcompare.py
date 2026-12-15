import sys
import numpy as np
from PIL import Image

def load(p):
    return np.asarray(Image.open(p).convert("RGB")).astype(np.int32)

BG = np.array([0x10, 0x20, 0x30], dtype=np.int32)

def stats(name, a):
    lum = np.abs(a - BG).max(axis=2)
    full = a.max(axis=2)
    buckets = [int(((full > lo) & (full <= hi) & (lum > 30)).sum()) for lo, hi in [(0,32),(32,96),(96,191),(191,254)]]
    fg = lum > 30
    ys, xs = np.where(fg)
    print(f"{name}: ink={int(fg.sum())} hist={buckets} bbox=({xs.min()},{ys.min()})-({xs.max()},{ys.max()})")
    return fg

a = load(sys.argv[1])
b = load(sys.argv[2])
ma = stats("A", a)
mb = stats("B", b)
both = ma & mb
d = a.astype(np.float64) - b.astype(np.float64)
print(f"both_ink={int(both.sum())} rms_both={float(np.sqrt(np.mean(d[both]**2))) if both.any() else 0:.2f} rms_all={float(np.sqrt(np.mean(d**2))):.2f}")
