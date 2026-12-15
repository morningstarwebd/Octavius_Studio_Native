import sys
import numpy as np
from PIL import Image

BG = np.array([0x10, 0x20, 0x30], dtype=np.int32)


def load(p):
    return np.asarray(Image.open(p).convert("RGB")).astype(np.int32)


def sig_channels(a, b):
    # Harness basis: count per-channel samples with |delta| > 4.
    return (np.abs(a - b) > 4).sum(axis=2).astype(np.int64)


def dilate(mask, iters):
    m = mask.copy()
    for _ in range(iters):
        p = np.pad(m, 1)
        m = (p[:-2, :-2] | p[:-2, 1:-1] | p[:-2, 2:] |
             p[1:-1, :-2] | p[1:-1, 1:-1] | p[1:-1, 2:] |
             p[2:, :-2] | p[2:, 1:-1] | p[2:, 2:])
    return m


def rms(a, b):
    d = a.astype(np.float64) - b.astype(np.float64)
    return float(np.sqrt(np.mean(d * d)))


leg_o = load(sys.argv[1])
ski_o = load(sys.argv[2])
leg_n = load(sys.argv[3])
ski_n = load(sys.argv[4])
h, w = leg_o.shape[:2]
total_px = h * w

sig_o = sig_channels(leg_o, ski_o)
sig_n = sig_channels(leg_n, ski_n)
print(f"objfx channel-sig={int(sig_o.sum())} frac={sig_o.sum()/total_px*100:.4f}%")
print(f"nofx  channel-sig={int(sig_n.sum())} frac={sig_n.sum()/total_px*100:.4f}%")

ink = (np.abs(leg_n - BG).sum(axis=2) > 60) | (np.abs(ski_n - BG).sum(axis=2) > 60)
d2 = dilate(ink, 2)
d13 = dilate(ink, 13)
zones = [("fill<=2px", d2), ("halo 3..13px", d13 & ~d2), ("far>13px", ~d13)]
for name, zone in zones:
    c_o = int(sig_o[zone].sum())
    c_n = int(sig_n[zone].sum())
    print(f"{name}: objfx={c_o} ({c_o/total_px*100:.4f}%) nofx={c_n} ({c_n/total_px*100:.4f}%) zone_px={int(zone.sum())}")

# Strip-aligned residual: per 12px strip best integer shift (dx -6..6),
# count channel sig inside strip interiors (exclude 2px at strip edges).
lm = np.abs(leg_o - BG).sum(axis=2) > 60
ys, xs = np.where(lm)
by0, by1 = max(0, int(ys.min()) - 16), min(h, int(ys.max()) + 17)
bx0, bx1 = max(0, int(xs.min()) - 16), min(w, int(xs.max()) + 17)
tot_before = 0
tot_after = 0
for sx in range(bx0, bx1, 12):
    ex = min(bx1, sx + 12)
    if ex - sx < 6:
        continue
    ref = leg_o[by0:by1, sx:ex]
    best = (rms(ref, ski_o[by0:by1, sx:ex]), 0)
    for dx in range(-6, 7):
        if dx == 0:
            continue
        xa, xb = max(0, sx - dx), min(w, ex - dx)
        lo, hi = max(sx, xa + dx), min(ex, xb + dx)
        if hi - lo < 3:
            continue
        r = rms(leg_o[by0:by1, lo:hi], ski_o[by0:by1, lo - dx:hi - dx])
        if r < best[0]:
            best = (r, dx)
    dx = best[1]
    xa, xb = max(0, sx - dx), min(w, ex - dx)
    lo, hi = max(sx, xa + dx), min(ex, xb + dx)
    inner_lo, inner_hi = lo + 2, hi - 2
    if inner_hi - inner_lo < 2:
        continue
    before = (np.abs(leg_o[by0:by1, inner_lo:inner_hi] - ski_o[by0:by1, inner_lo:inner_hi]) > 4).sum()
    after = (np.abs(leg_o[by0:by1, inner_lo:inner_hi] - ski_o[by0:by1, inner_lo - dx:inner_hi - dx]) > 4).sum()
    tot_before += int(before)
    tot_after += int(after)
band_px = (by1 - by0) * (bx1 - bx0)
print(f"band channel-sig before={tot_before} after-strip-align={tot_after}")
print(f"band frac before={tot_before/total_px*100:.4f}% after={tot_after/total_px*100:.4f}% (frame basis)")
