import sys
import numpy as np
from PIL import Image

def load(p):
    return np.asarray(Image.open(p).convert("RGB")).astype(np.int32)

def rms(a, b):
    d = a.astype(np.float64) - b.astype(np.float64)
    return float(np.sqrt(np.mean(d * d)))

legacy = load(sys.argv[1])
skia = load(sys.argv[2])
h, w = legacy.shape[:2]
# Text band from legacy ink bbox, split into word columns by ink gaps.
BG = np.array([0x10, 0x20, 0x30], dtype=np.int32)
ink = np.abs(legacy - BG).sum(axis=2) > 60
col_has = ink.any(axis=0)
runs = []
in_run = False
start = 0
for x in range(w + 1):
    v = col_has[x] if x < w else False
    if v and not in_run:
        start = x; in_run = True
    elif not v and in_run:
        runs.append((start, x - 1)); in_run = False
merged = []
for r in runs:
    if merged and r[0] - merged[-1][1] <= 6:
        merged[-1] = (merged[-1][0], r[1])
    else:
        merged.append(list(r))
print("legacy word runs:", merged)
for i, (x0, x1) in enumerate(merged):
    pad = 12
    xa, xb = max(0, x0 - pad), min(w, x1 + pad)
    print(f"word{i} x[{x0},{x1}] rms={rms(legacy[:, xa:xb], skia[:, xa:xb]):.2f}")
# Stem width: row through mid-cap height, measure P stem run lengths.
for label, img in [("legacy", legacy), ("skia", skia)]:
    y = 340
    row = np.abs(img[y] - BG).sum(axis=1) > 60
    runs_y = []
    in_run = False
    start = 0
    for x in range(w + 1):
        v = row[x] if x < w else False
        if v and not in_run:
            start = x; in_run = True
        elif not v and in_run:
            runs_y.append((start, x - 1)); in_run = False
    print(label, "row340 runs:", runs_y[:8])
