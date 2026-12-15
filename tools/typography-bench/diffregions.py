import sys
import numpy as np
from PIL import Image

def load(p, size=None):
    im = Image.open(p).convert("RGB")
    if size:
        im = im.resize(size, Image.LANCZOS)
    return np.asarray(im).astype(np.int32)

def rms(a, b):
    if a.size == 0:
        return 0.0
    d = a.astype(np.float64) - b.astype(np.float64)
    return float(np.sqrt(np.mean(d * d)))

BG = np.array([0x10, 0x20, 0x30], dtype=np.int32)

def analyze(name, pa, pb):
    b = load(pb)
    a = load(pa, (b.shape[1], b.shape[0]))
    h, w = a.shape[:2]
    ink_a = np.abs(a - BG).sum(axis=2) > 60
    ink_b = np.abs(b - BG).sum(axis=2) > 60
    cats = {
        "both_bg": ~ink_a & ~ink_b,
        "both_ink": ink_a & ink_b,
        "only_a": ink_a & ~ink_b,
        "only_b": ink_b & ~ink_a,
    }
    print(f"== {name} overall={rms(a, b):.2f}")
    for k, m in cats.items():
        n = int(m.sum())
        print(f"  {k}: {n} px rms={rms(a[m], b[m]):.2f}" if n else f"  {k}: 0 px")
    for label, m in [("a", ink_a), ("b", ink_b)]:
        ys, xs = np.where(m)
        if len(xs) == 0:
            print(f"  ink {label}: none")
        else:
            print(f"  ink {label}: bbox x[{xs.min()},{xs.max()}] y[{ys.min()},{ys.max()}] count={int(m.sum())}")

analyze("editor_vs_legacy", sys.argv[1], sys.argv[2])
analyze("skia_vs_legacy", sys.argv[3], sys.argv[2])
analyze("editor_vs_skia", sys.argv[1], sys.argv[3])
