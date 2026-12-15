import sys
import numpy as np
from PIL import Image

def load(p, size=None):
    im = Image.open(p).convert("RGB")
    if size:
        im = im.resize(size, Image.LANCZOS)
    return np.asarray(im).astype(np.int32)

def rms(a, b):
    d = a.astype(np.float64) - b.astype(np.float64)
    return float(np.sqrt(np.mean(d * d)))

def best_shift(a, b, max_shift=6):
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

editor_path, export_path, out_path = sys.argv[1], sys.argv[2], sys.argv[3]
exp = load(export_path)
h, w = exp.shape[:2]
ed = load(editor_path, (w, h))
Image.fromarray(ed.astype(np.uint8)).save(out_path)
print(f"editor_vs_export overall={rms(ed, exp):.2f} best={best_shift(ed, exp)} size={w}x{h}")
