"""Frame-by-frame word-level analysis of motion-caption demo videos.

Reads each MP4 at full resolution, segments the four caption lines, extracts
per-word geometry/colour/highlight, panel geometry, effect signatures and
per-word entry timing. Emits durable JSON evidence; no preset logic here.
"""
import json
import os
import subprocess
import sys

import numpy as np

FFMPEG = r"C:\ffmpeg\ffmpeg-8.1.2-essentials_build\bin\ffmpeg.exe"
VIDEOS = r"C:\Users\jishu\AppData\Local\Temp\opencode\motioncaption_presets\presets"
HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(os.path.dirname(HERE), "frame_evidence")
os.makedirs(OUT, exist_ok=True)
FW, FH = 500, 310


def decode(index):
    path = os.path.join(VIDEOS, f"{index}.mp4")
    cmd = [FFMPEG, "-v", "error", "-i", path, "-vf", f"scale={FW}:{FH}",
           "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]
    raw = subprocess.check_output(cmd)
    return np.frombuffer(raw, np.uint8).reshape(-1, FH, FW, 3).copy()


def hx(c):
    return "#" + "".join(f"{int(v):02X}" for v in c)


def lum(px):
    return 0.299*px[..., 0] + 0.587*px[..., 1] + 0.114*px[..., 2]


def sat(px):
    p = px.astype(float)
    return (p.max(axis=-1) - p.min(axis=-1)) / np.maximum(p.max(axis=-1), 1)


def bg_of(frame):
    p = np.concatenate([frame[:8, :8].reshape(-1, 3), frame[-8:, -8:].reshape(-1, 3),
                        frame[:8, -8:].reshape(-1, 3), frame[-8:, :8].reshape(-1, 3)])
    return np.median(p, axis=0)


def text_mask(frame, base, light_panel):
    d = np.max(np.abs(frame.astype(np.int16) - base.astype(np.int16)), axis=2)
    l, s = lum(frame), sat(frame)
    if light_panel:
        return (d > 48) & (l < 0.62)
    # Dark saturated pixels are usually a coloured pill/caption background,
    # not glyphs. Bright saturated pixels are coloured text and stay.
    return (d > 52) & ((l > 0.42) | (s > 0.22)) & ~((s > 0.30) & (l < 0.60))


def runs(vals, gap=3):
    out, start, last = [], None, None
    for i, v in enumerate(vals):
        if v:
            if start is None:
                start = i
            last = i
        elif start is not None and i - last > gap:
            out.append((start, last))
            start = None
    if start is not None:
        out.append((start, last))
    return out


def bands_1d(counts, minsum, gap=2):
    """Runs of active indices, merging gaps of at most `gap` samples."""
    out, start, last = [], None, None
    for i, c in enumerate(counts):
        if c > minsum:
            if start is None:
                start = i
            last = i
        elif start is not None and i - last > gap:
            if last - start + 1 >= 3:
                out.append((start, last))
            start = None
    if start is not None and last - start + 1 >= 3:
        out.append((start, last))
    return out


def panel_of(frame, bg):
    q = np.clip(np.round(frame.astype(float) / 12) * 12, 0, 255).astype(int)
    keys, counts = np.unique(q.reshape(-1, 3), axis=0, return_counts=True)
    order = np.argsort(-counts)
    for i in order[:8]:
        c = keys[i]
        diff = np.max(np.abs(c.astype(int) - bg.astype(int)))
        if diff < 18:
            continue
        pm = np.max(np.abs(frame.astype(np.int16) - c.astype(np.int16)), axis=2) <= 22
        n = int(pm.sum())
        if n < 0.06 * frame.shape[0] * frame.shape[1]:
            continue
        yy, xx = np.nonzero(pm)
        x0, x1, y0, y1 = int(xx.min()), int(xx.max()), int(yy.min()), int(yy.max())
        fill = n / max(1, (x1-x0+1)*(y1-y0+1))
        if fill > 0.62 and (x1-x0) > 60 and (y1-y0) > 20:
            return {"color": hx(c), "bbox": [x0, y0, x1, y1], "fill": round(float(fill), 3),
                    "share": round(n / (frame.shape[0]*frame.shape[1]), 3)}
    return None


def words_of(mask, band, xrange):
    x0, x1 = xrange
    col = mask[band[0]:band[1]+1, x0:x1+1].sum(axis=0)
    active = np.nonzero(col)[0]
    gaps = [int(b-a-1) for a, b in zip(active[:-1], active[1:]) if b-a > 1]
    gap = int(min(20, max(6, 2.5*np.median(gaps)+3))) if gaps else 10
    parts = bands_1d(col, 1, gap=gap)
    words = []
    for a, b in parts:
        a, b = int(a), int(b)
        sub = mask[band[0]:band[1]+1, x0+a:x0+b+1]
        yy, xx = np.nonzero(sub)
        if len(yy) < 12:
            continue
        words.append({"box": [x0+a, band[0]+int(yy.min()), x0+b, band[0]+int(yy.max())],
                      "pixels": int(sub.sum())})
    return words


def colour_at(frame, box, mask):
    x0, y0, x1, y1 = box
    px = frame[y0:y1+1, x0:x1+1][mask[y0:y1+1, x0:x1+1]]
    if not len(px):
        return "#FFFFFF", 0.0, 0.0
    s = float(sat(px).mean())
    l = float(lum(px).mean() / 255)
    return hx(np.median(px, axis=0)), s, l


def effects_of(frame, m, base_color, light_panel):
    d = np.max(np.abs(frame.astype(np.int16) - base_color.astype(np.int16)), axis=2)
    halo = (d > 8) & (d <= 46)
    strong = int((d > 62).sum())
    halo_ratio = round(min(20.0, halo.sum() / max(1, strong)), 3)
    # Shadow: dark copy offset from glyph mask on a dark canvas
    shadow = None
    if not light_panel:
        dark = lum(frame) < 42
        best = (0, 0, 0)
        for dy in (4, 8, 12):
            for dx in (-8, 0, 8):
                shifted = np.zeros_like(dark)
                ys = slice(0, FH-dy); yd = slice(dy, FH)
                xs = slice(max(0, -dx), FW-max(0, dx))
                xd = slice(max(0, dx), FW-max(0, -dx))
                shifted[yd, xd] = dark[ys, xs]
                overlap = int((shifted & (d > 62)).sum())
                if overlap > best[2]:
                    best = (dx, dy, overlap)
        if best[2] > 0.18 * strong:
            shadow = {"x": best[0], "y": best[1], "overlapShare": round(best[2]/max(1, strong), 3)}
    # Edge softness (blur): mean one-pixel gradient on glyph boundaries
    m8 = m.astype(np.uint8) * 255
    gx = np.abs(np.diff(m8.astype(np.int16), axis=1)).sum() / max(1, m.sum())
    gy = np.abs(np.diff(m8.astype(np.int16), axis=0)).sum() / max(1, m.sum())
    return {"haloRatio": halo_ratio, "shadow": shadow,
            "edgeGradient": round(float((gx+gy)/2), 3)}


def analyze(index):
    frames = decode(index)
    bg = bg_of(frames[0])
    panel = panel_of(frames[len(frames)//2], bg)
    base = np.array([int(panel["color"][i:i+2], 16) for i in (1, 3, 5)]) if panel else bg
    light_panel = bool(panel and lum(base) > 150)
    masks = [text_mask(f, base, light_panel) for f in frames]
    counts = [int(m.sum()) for m in masks]
    peak = max(counts)
    segs = [s for s in runs([c > 0.18*peak for c in counts], gap=4) if s[1]-s[0] >= 3]
    if not segs:
        segs = [(max(range(len(frames)), key=lambda i: counts[i]),) * 2]
    primary = max(segs, key=lambda s: max(counts[s[0]:s[1]+1]))
    f0 = primary[0] + int(np.argmax(counts[primary[0]:primary[1]+1]))
    if counts[f0] == 0:
        f0 = max(range(len(frames)), key=lambda i: counts[i])
    frame, m = frames[f0], masks[f0]
    if not m.any():
        return {"index": index, "empty": True, "background": hx(bg)}
    eff = effects_of(frame, m, base, light_panel)
    yy, xx = np.nonzero(m)
    x0, x1, y0, y1 = int(xx.min()), int(xx.max()), int(yy.min()), int(yy.max())
    rows = bands_1d(m.sum(axis=1), max(3, (x1-x0)*0.02))
    lines = []
    for band in rows:
        ws = words_of(m, band, (x0, x1))
        if not ws:
            continue
        rec = []
        for w in ws:
            c, s, l = colour_at(frame, w["box"], m)
            bx0, by0, bx1, by1 = w["box"]
            sm = (sat(frame[by0:by1+1, bx0:bx1+1]) > 0.32)
            pill = float(sm.sum() / max(1, (bx1-bx0+1)*(by1-by0+1)))
            under = 0.0
            for uy in range(by1+1, min(FH, by1+5)):
                under = max(under, float((sat(frame[uy, bx0:bx1+1]) > 0.32).sum()
                                         / max(1, bx1-bx0+1)))
            rec.append({"box": w["box"], "color": c, "saturation": round(s, 3),
                        "lightness": round(l, 3), "pillDensity": round(pill, 3),
                        "underlineDensity": round(under, 3)})
        lines.append({"band": band, "words": rec})
    base_col = hx(bg) if not light_panel else "#000000"
    # dominant non-saturated light/dark text colour across all words
    cols = [w["color"] for ln in lines for w in ln["words"] if w["saturation"] < 0.25]
    if not cols:
        cols = [w["color"] for ln in lines for w in ln["words"]]
    if cols:
        vals = np.array([[int(c[i:i+2], 16) for i in (1, 3, 5)] for c in cols])
        base_col = hx(np.median(vals, axis=0))
    hi = [w for ln in lines for w in ln["words"]
          if (w["saturation"] > 0.32 and w["lightness"] > 0.20)
          or w["pillDensity"] > 0.45 or w["underlineDensity"] > 0.6]
    hi_col = hi[0]["color"] if hi else base_col
    # case + alignment
    heights = [w["box"][3]-w["box"][1]+1 for ln in lines for w in ln["words"]]
    fill = []
    for a, b in rows:
        sub = m[a:b+1, x0:x1+1]
        ext = sub.sum(axis=0)
        ext = ext[ext > 0]
        if len(ext):
            fill.append(float(np.median(ext)/(b-a+1)))
    uppercase = bool(fill and np.median(fill) > 0.75)
    center_dx = (x0+x1)/2 - FW/2
    align = "center" if abs(center_dx) < 22 else ("left" if center_dx < 0 else "right")
    # per-word first-visible timing across all segments
    timing = []
    for seg in segs:
        per_word = []
        if lines:
            for w in lines[0]["words"]:
                bx0, by0, bx1, by1 = w["box"]
                series = [int(mm[by0:by1+1, bx0:bx1+1].sum()) for mm in masks]
                mx = max(series[seg[0]:seg[1]+1] or [1])
                first = next((seg[0]+i for i, v in enumerate(series[seg[0]:seg[1]+1])
                              if v >= 0.25*mx), seg[0])
                steady = seg[0] + int(np.argmax(series[seg[0]:seg[1]+1]))
                cy_at = []
                w_at = []
                for ff in (first, steady):
                    yy2, xx2 = np.nonzero(masks[ff][by0:by1+1, bx0:bx1+1])
                    cy_at.append(float(yy2.mean()) if len(yy2) else None)
                    w_at.append(int(xx2.max()-xx2.min()+1) if len(xx2) else 0)
                dy = (cy_at[0]-cy_at[1]) if None not in cy_at else 0.0
                gw = w_at[1]/max(1, w_at[0])
                per_word.append({"first": first, "steady": steady,
                                 "rampFrames": steady-first,
                                 "dy": round(dy, 2), "widthGrowth": round(gw, 3)})
        timing.append({"segment": seg, "words": per_word})
    return {
        "index": index, "background": hx(bg), "panel": panel,
        "primaryFrame": f0, "segments": segs,
        "bbox": [x0, y0, x1, y1], "align": align,
        "lineCount": len(lines),
        "lineHeights": [b-a+1 for a, b in rows],
        "fillRatio": round(float(np.median(fill)), 3) if fill else None,
        "uppercase": uppercase,
        "baseColor": base_col, "highlightColor": hi_col,
        "highlight": {"count": len(hi),
                      "pill": bool(hi and max(w["pillDensity"] for w in hi) > 0.45),
                      "underline": bool(hi and max(w["underlineDensity"] for w in hi) > 0.6),
                      "coloredText": bool(hi and any(w["saturation"] > 0.32 for w in hi))},
        "lines": lines, "effects": eff, "timing": timing,
    }


if __name__ == "__main__":
    lo, hi = int(sys.argv[1]), int(sys.argv[2])
    ids = sorted(int(f[:-4]) for f in os.listdir(VIDEOS) if f.endswith(".mp4"))
    for i in ids:
        if not (lo <= i <= hi):
            continue
        rec = analyze(i)
        with open(os.path.join(OUT, f"{i:03d}.json"), "w", encoding="utf-8") as fh:
            json.dump(rec, fh, indent=1)
        print(i, flush=True)
