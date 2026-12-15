import sys
import numpy as np
from PIL import Image

BG = np.array([0x10, 0x20, 0x30], dtype=np.int32)


def load(p):
    return np.asarray(Image.open(p).convert("RGB")).astype(np.int32)


def rms(a, b):
    d = a.astype(np.float64) - b.astype(np.float64)
    return float(np.sqrt(np.mean(d * d)))


def ink_mask(img):
    return np.abs(img - BG).sum(axis=2) > 60


def row_runs(mask_row):
    runs = []
    in_run = False
    start = 0
    w = len(mask_row)
    for x in range(w + 1):
        v = mask_row[x] if x < w else False
        if v and not in_run:
            start = x
            in_run = True
        elif not v and in_run:
            runs.append((start, x - 1))
            in_run = False
    return runs


def best_shift(legacy, skia, x0, x1, y0, y1, max_dx=9, max_dy=2):
    ref = legacy[y0:y1, x0:x1]
    best = (rms(ref, skia[y0:y1, x0:x1]), 0, 0)
    h, w = skia.shape[:2]
    for dy in range(-max_dy, max_dy + 1):
        for dx in range(-max_dx, max_dx + 1):
            if dx == 0 and dy == 0:
                continue
            xa, xb = max(0, x0 - dx), min(w, x1 - dx)
            ya, yb = max(0, y0 - dy), min(h, y1 - dy)
            lo_x, hi_x = max(x0, xa + dx), min(x1, xb + dx)
            lo_y, hi_y = max(y0, ya + dy), min(y1, yb + dy)
            if hi_x - lo_x < 3 or hi_y - lo_y < 3:
                continue
            a = legacy[lo_y:hi_y, lo_x:hi_x]
            b = skia[lo_y - dy:hi_y - dy, lo_x - dx:hi_x - dx]
            r = rms(a, b)
            if r < best[0]:
                best = (r, dx, dy)
    return best


legacy = load(sys.argv[1])
skia = load(sys.argv[2])
h, w = legacy.shape[:2]
lm = ink_mask(legacy)
sm = ink_mask(skia)
ys, xs = np.where(lm)
y0, y1 = int(ys.min()), int(ys.max()) + 1
x0, x1 = int(xs.min()), int(xs.max()) + 1
pad = 12
by0, by1 = max(0, y0 - pad), min(h, y1 + pad)
bx0, bx1 = max(0, x0 - pad), min(w, x1 + pad)
print(f"legacy ink bbox x[{x0},{x1}] y[{y0},{y1}] band x[{bx0},{bx1}] y[{by0},{by1}]")
band_before = rms(legacy[by0:by1, bx0:bx1], skia[by0:by1, bx0:bx1])
print(f"band rms before={band_before:.2f}")
print(f"ink legacy={int(lm.sum())} skia={int(sm.sum())} both={int((lm&sm).sum())} "
      f"only_legacy={int((lm&~sm).sum())} only_skia={int((sm&~lm).sum())}")
both = lm & sm
d = np.abs(legacy[both].astype(np.float64) - skia[both].astype(np.float64))
print(f"both-ink mean_abs_delta={float(d.mean()):.2f} rms={rms(legacy[both], skia[both]):.2f}")

g = best_shift(legacy, skia, bx0, bx1, by0, by1, max_dx=9, max_dy=3)
print(f"global best dx={g[1]} dy={g[2]} rms={g[0]:.2f}")

# Word strips: column projection merged over gaps <= 6px.
col_has = lm[y0:y1, :].any(axis=0)
runs = row_runs(col_has)
merged = []
for r in runs:
    if merged and r[0] - merged[-1][1] <= 6:
        merged[-1] = (merged[-1][0], r[1])
    else:
        merged.append(list(r))
print("word runs:", merged)
for i, (wx0, wx1) in enumerate(merged):
    cx0, cx1 = max(bx0, wx0 - pad), min(bx1, wx1 + pad)
    b = best_shift(legacy, skia, cx0, cx1, by0, by1)
    before = rms(legacy[by0:by1, cx0:cx1], skia[by0:by1, cx0:cx1])
    print(f"word{i} x[{wx0},{wx1}] before={before:.2f} best dx={b[1]} dy={b[2]} after={b[0]:.2f}")

# Stem drift at a mid-cap row: pair runs by index across the full width.
row = y0 + 26
lr = row_runs(lm[row, :])
sr = row_runs(sm[row, :])
print(f"stem row={row} legacy_runs={lr}")
print(f"stem row={row} skia_runs={sr}")
n = min(len(lr), len(sr))
deltas = [sr[i][0] - lr[i][0] for i in range(n)]
widths_l = [lr[i][1] - lr[i][0] + 1 for i in range(n)]
widths_s = [sr[i][0] and (sr[i][1] - sr[i][0] + 1) for i in range(n)]
widths_s = [sr[i][1] - sr[i][0] + 1 for i in range(n)]
print("stem start deltas:", deltas)
print("stem widths legacy:", widths_l)
print("stem widths skia:  ", widths_s)
if n >= 3:
    xs_arr = np.array([lr[i][0] for i in range(n)], dtype=np.float64)
    slope = float(np.polyfit(xs_arr, np.array(deltas, dtype=np.float64), 1)[0])
    print(f"drift slope per 100px = {slope*100:.2f}px")

# Local strip alignment: 12px strips across the band.
strip_w = 12
tot_b = 0.0
tot_a = 0.0
tot_n = 0
dxs = []
for sx in range(bx0, bx1, strip_w):
    ex = min(bx1, sx + strip_w)
    if ex - sx < 4:
        continue
    before = rms(legacy[by0:by1, sx:ex], skia[by0:by1, sx:ex])
    b = best_shift(legacy, skia, sx, ex, by0, by1)
    npx = (by1 - by0) * (ex - sx)
    tot_b += before * before * npx
    tot_a += b[0] * b[0] * npx
    tot_n += npx
    dxs.append(b[1])
print(f"strip12 aggregate before={np.sqrt(tot_b/tot_n):.2f} after={np.sqrt(tot_a/tot_n):.2f}")
print(f"strip best-dx min={min(dxs)} max={max(dxs)} median={int(np.median(dxs))}")

# Presentation size.
for label, p in [("legacy", sys.argv[1]), ("skia", sys.argv[2])]:
    Image.open(p).convert("RGB").resize((711, 400), Image.LANCZOS).save(
        f"tools/typography-bench/out/present711_{label}.png")
pl = load("tools/typography-bench/out/present711_legacy.png")
ps = load("tools/typography-bench/out/present711_skia.png")
print(f"presentation 711x400 rgb rms={rms(pl, ps):.2f}")
for label, p in [("legacy", sys.argv[1]), ("skia", sys.argv[2])]:
    crop = Image.open(p).convert("RGB").crop((bx0, by0, bx1, by1))
    crop = crop.resize((crop.width * 2, crop.height * 2), Image.NEAREST)
    crop.save(f"tools/typography-bench/out/bold_band_{label}.png")
print("saved presentation frames and 2x band crops")
