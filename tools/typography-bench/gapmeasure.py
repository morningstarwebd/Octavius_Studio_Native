import sys
import numpy as np
from PIL import Image

def ink_runs(path, bg=(0x10, 0x20, 0x30)):
    im = np.asarray(Image.open(path).convert("RGB")).astype(np.int32)
    h, w = im.shape[:2]
    # scale-aware: find text band rows (non-bg), use middle of band
    diff = np.abs(im - np.array(bg)).sum(axis=2)
    mask = diff > 60
    rows = np.where(mask.any(axis=1))[0]
    if len(rows) == 0:
        print(path, "no ink")
        return
    y0, y1 = rows.min(), rows.max()
    band = mask[y0:y1 + 1]
    cols = band.any(axis=0)
    runs = []
    in_run = False
    start = 0
    for x in range(w + 1):
        v = cols[x] if x < w else False
        if v and not in_run:
            start = x; in_run = True
        elif not v and in_run:
            runs.append((start, x - 1))
            in_run = False
    # merge runs separated by <=2px (letter gaps inside words are small; word gap large)
    merged = []
    for r in runs:
        if merged and r[0] - merged[-1][1] <= 6:
            merged[-1] = (merged[-1][0], r[1])
        else:
            merged.append(list(r))
    print(path)
    print(" band y:", int(y0), int(y1), "merged runs:", merged)
    if len(merged) >= 2:
        gaps = [(merged[i+1][0] - merged[i][1] - 1) for i in range(len(merged)-1)]
        print(" gaps:", gaps)

ink_runs(sys.argv[1])
