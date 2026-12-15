import sys
import numpy as np
from PIL import Image

def load(p):
    return np.asarray(Image.open(p).convert("RGB")).astype(np.int32)

def rms(a, b):
    d = a.astype(np.float64) - b.astype(np.float64)
    return float(np.sqrt(np.mean(d * d)))

def best_shift(a, b, max_shift=4):
    best = (rms(a, b), 0, 0)
    h, w = a.shape[:2]
    for dy in range(-max_shift, max_shift + 1):
        for dx in range(-max_shift, max_shift + 1):
            if dx == 0 and dy == 0:
                continue
            x0a, x1a = max(0, dx), min(w, w + dx)
            y0a, y1a = max(0, dy), min(h, h + dy)
            x0b, x1b = max(0, -dx), min(w, w - dx)
            y0b, y1b = max(0, -dy), min(h, h - dy)
            r = rms(a[y0a:y1a, x0a:x1a], b[y0b:y1b, x0b:x1b])
            if r < best[0]:
                best = (r, dx, dy)
    return best

def analyze(name, pa, pb):
    a, b = load(pa), load(pb)
    h = a.shape[0]
    thirds = [rms(a[i*h//3:(i+1)*h//3], b[i*h//3:(i+1)*h//3]) for i in range(3)]
    bs = best_shift(a, b)
    print(f"{name}: overall={rms(a,b):.2f} thirds={[round(t,2) for t in thirds]} best_shift_rms={bs[0]:.2f} at dx={bs[1]} dy={bs[2]}")

base = sys.argv[1]
skia = sys.argv[2]
analyze("pair", base, skia)
