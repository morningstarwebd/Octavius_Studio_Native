import sys
import numpy as np
from PIL import Image

def load(p, size):
    return np.asarray(Image.open(p).convert("RGB").resize(size, Image.LANCZOS)).astype(np.int32)

def rms(a, b):
    d = a.astype(np.float64) - b.astype(np.float64)
    return float(np.sqrt(np.mean(d * d)))

W, H = 711, 400
editor = load(sys.argv[1], (W, H))
for label, path in [("legacy", sys.argv[2]), ("skia", sys.argv[3])]:
    other = load(path, (W, H))
    print(f"editor_vs_{label} at presentation {W}x{H}: rms={rms(editor, other):.2f}")
