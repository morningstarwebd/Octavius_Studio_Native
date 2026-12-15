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

bg = np.array([0x10, 0x20, 0x30], dtype=np.int32)

def glyph_region(a, b, pad=24):
    mask = (np.abs(a - bg).sum(axis=2) > 30) | (np.abs(b - bg).sum(axis=2) > 30)
    ys, xs = np.where(mask)
    if len(xs) == 0:
        return None
    x0 = max(0, xs.min() - pad); x1 = min(a.shape[1], xs.max() + pad)
    y0 = max(0, ys.min() - pad); y1 = min(a.shape[0], ys.max() + pad)
    return rms(a[y0:y1, x0:x1], b[y0:y1, x0:x1]), (int(x0), int(y0), int(x1), int(y1))

editor_path, export_path = sys.argv[1], sys.argv[2]
exp = load(export_path)
h, w = exp.shape[:2]
ed = load(editor_path, (w, h))
gr = glyph_region(ed, exp)
print(f"full={rms(ed, exp):.2f} glyph_region={gr}")
