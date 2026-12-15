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


def col_runs(mask_band):
    col_has = mask_band.any(axis=0)
    runs = []
    in_run = False
    start = 0
    w = len(col_has)
    for x in range(w + 1):
        v = col_has[x] if x < w else False
        if v and not in_run:
            start = x
            in_run = True
        elif not v and in_run:
            runs.append((start, x - 1))
            in_run = False
    return runs


def shift_slice(img, x0, x1, y0, y1, dx, dy):
    h, w = img.shape[:2]
    xa, xb = max(0, x0 - dx), min(w, x1 - dx)
    ya, yb = max(0, y0 - dy), min(h, y1 - dy)
    return img[ya:yb, xa:xb], (xa, xb, ya, yb)


def best_shift_in_cell(legacy, skia, x0, x1, y0, y1, max_dx=9, max_dy=2):
    ref = legacy[y0:y1, x0:x1]
    best = (rms(ref, skia[y0:y1, x0:x1]), 0, 0)
    for dy in range(-max_dy, max_dy + 1):
        for dx in range(-max_dx, max_dx + 1):
            if dx == 0 and dy == 0:
                continue
            crop, (xa, xb, ya, yb) = shift_slice(skia, x0, x1, y0, y1, dx, dy)
            # Compare on the overlap between ref cell coords and shifted crop.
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
ys, xs = np.where(lm)
y0, y1 = int(ys.min()), int(ys.max()) + 1
x0, x1 = int(xs.min()), int(xs.max()) + 1
pad = 12
by0, by1 = max(0, y0 - pad), min(h, y1 + pad)
bx0, bx1 = max(0, x0 - pad), min(w, x1 + pad)
print(f"legacy ink bbox x[{x0},{x1}] y[{y0},{y1}]")
print(f"band rms before                 = {rms(legacy[by0:by1, bx0:bx1], skia[by0:by1, bx0:bx1]):.2f}")

sm = ink_mask(skia)
print(f"ink pixels legacy={int(lm.sum())} skia={int(sm.sum())} "
      f"both={int((lm & sm).sum())} only_legacy={int((lm & ~sm).sum())} only_skia={int((sm & ~lm).sum())}")
both = lm & sm
if both.any():
    d = np.abs(legacy[both].astype(np.float64) - skia[both].astype(np.float64))
    print(f"both-ink mean abs delta={float(d.mean()):.2f} rms={rms(legacy[both], skia[both]):.2f}")

# Global best shift on the band.
g = best_shift_in_cell(legacy, skia, bx0, bx1, by0, by1, max_dx=9, max_dy=3)
print(f"band global best shift dx={g[1]} dy={g[2]} rms={g[0]:.2f}")

# Independent glyph runs per image: drift analysis.
lruns = col_runs(lm[y0:y1, :])
sruns = col_runs(sm[y0:y1, :])
print(f"glyph runs legacy={len(lruns)} skia={len(sruns)}")
print("idx legacy_start skia_start start_delta legacy_w skia_w width_delta center_delta")
for i in range(min(len(lruns), len(sruns))):
    ls, le = lruns[i]
    ss, se = sruns[i]
    print(f"{i} {ls} {ss} {ss-ls} {le-ls+1} {se-ss+1} {(se-ss)-(le-ls)} "
          f"{(ss+se)/2-(ls+le)/2:.1f}")

# Per-glyph alignment using legacy cells expanded to midpoints.
cells = []
bounds = [0]
for i in range(len(lruns) - 1):
    bounds.append((lruns[i][1] + lruns[i + 1][0]) // 2)
bounds.append(w)
print("idx cell_x0 cell_x1 best_dx best_dy rms_before rms_aligned")
tot_before = 0.0
tot_after = 0.0
tot_px = 0
for i, (ls, le) in enumerate(lruns):
    cx0, cx1 = bounds[i], bounds[i + 1]
    if le < bx0 - 40 or ls > bx1 + 40:
        continue
    cx0 = max(cx0, bx0)
    cx1 = min(cx1, bx1)
    if cx1 - cx0 < 4:
        continue
    before = rms(legacy[by0:by1, cx0:cx1], skia[by0:by1, cx0:cx1])
    b = best_shift_in_cell(legacy, skia, cx0, cx1, by0, by1)
    npx = (by1 - by0) * (cx1 - cx0)
    tot_before += before * before * npx
    tot_after += b[0] * b[0] * npx
    tot_px += npx
    cells.append((i, cx0, cx1, b[1], b[2], before, b[0]))
    print(f"{i} {cx0} {cx1} {b[1]} {b[2]} {before:.2f} {b[0]:.2f}")
if tot_px:
    print(f"per-glyph aligned aggregate rms_before={np.sqrt(tot_before/tot_px):.2f} "
          f"rms_after={np.sqrt(tot_after/tot_px):.2f}")

# Presentation size comparison (monitor CSS box).
for label, img_p in [("legacy", sys.argv[1]), ("skia", sys.argv[2])]:
    im = Image.open(img_p).convert("RGB").resize((711, 400), Image.LANCZOS)
    im.save(f"tools/typography-bench/out/present711_{label}.png")
pl = np.asarray(Image.open("tools/typography-bench/out/present711_legacy.png").convert("RGB")).astype(np.int32)
ps = np.asarray(Image.open("tools/typography-bench/out/present711_skia.png").convert("RGB")).astype(np.int32)
print(f"presentation 711x400 rms={rms(pl, ps):.2f}")
band = Image.open(sys.argv[1]).convert("RGB").crop((bx0, by0, bx1, by1))
band = band.resize((band.width * 2, band.height * 2), Image.NEAREST)
band.save("tools/typography-bench/out/bold_band_legacy.png")
band = Image.open(sys.argv[2]).convert("RGB").crop((bx0, by0, bx1, by1))
band = band.resize((band.width * 2, band.height * 2), Image.NEAREST)
band.save("tools/typography-bench/out/bold_band_skia.png")
print("saved presentation frames and band crops")
