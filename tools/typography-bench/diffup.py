import sys
import numpy as np
from PIL import Image

def load(p):
    return np.asarray(Image.open(p).convert("RGB")).astype(np.int32)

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

editor = load(sys.argv[1])
exp = Image.open(sys.argv[2]).convert("RGB").resize((editor.shape[1], editor.shape[0]), Image.LANCZOS)
exp = np.asarray(exp).astype(np.int32)
print(f"backing_vs_export_upscaled overall={rms(editor, exp):.2f} best={best_shift(editor, exp)}")
