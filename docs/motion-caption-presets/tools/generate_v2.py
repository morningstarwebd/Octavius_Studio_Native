"""Map frame-by-frame evidence to CaptionTemplate objects (v2).

Uses word-level geometry, colours, panel shape and per-word timing measured
by analyze_frames.py. Deterministic and auditable: every inferred field has
its source measurement copied into evidence.json.
"""
import json
import os
import sys

import numpy as np
from PIL import Image, ImageDraw
from video_io import decode

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
STAGE = os.path.join(ROOT, "staging_v2")
EVIDENCE = os.path.join(ROOT, "frame_evidence")
RANGES = [(0, 49), (50, 99), (100, 149), (150, 199), (200, 249),
          (250, 299), (300, 349), (350, 399), (400, 449), (450, 464)]


def lum(h):
    r, g, b = (int(h[i:i+2], 16) for i in (1, 3, 5))
    return (0.299*r + 0.587*g + 0.114*b) / 255


def sat(h):
    r, g, b = (int(h[i:i+2], 16) for i in (1, 3, 5))
    return (max(r, g, b) - min(r, g, b)) / 255


def clamp(v, a, b):
    return max(a, min(b, v))


def font_of(e):
    fill = e["fillRatio"] or 0
    h = max(e["lineHeights"], default=20)
    panel = e["panel"]
    if e["uppercase"] and fill > 0.70:
        return "Bebas Neue", 400, "condensed uppercase"
    if panel and lum(panel["color"]) > 0.7:
        return ("Poppins" if fill > 0.65 else "Inter"), (700 if fill > 0.65 else 400), "dark on light panel"
    if fill > 0.72:
        return "Luckiest Guy", 700, "rounded display"
    if fill > 0.60:
        return "Poppins", 700, "geometric medium"
    return "Inter", 400, "neutral regular"


def category_of(e, hi):
    p = e["panel"]
    if e["effects"]["haloRatio"] > 1.5 and sat(hi) > 0.25:
        return "neon"
    if p and lum(p["color"]) > 0.7:
        return "creator"
    if sat(hi) > 0.35:
        return "viral"
    if e["uppercase"]:
        return "bold"
    if lum(e["baseColor"]) > 0.8:
        return "minimal"
    return "creator"


def timing_of(e):
    words = []
    for seg in e["timing"]:
        words.extend(seg["words"])
    if not words:
        return "none", 200, 40, {}
    firsts = sorted(w["first"] for w in words)
    ramps = [w["rampFrames"] for w in words]
    dys = [w["dy"] for w in words]
    grows = [w["widthGrowth"] for w in words]
    med = lambda v: float(sorted(v)[len(v)//2])
    dy, gw, ramp = med(dys), med(grows), med(ramps)
    stagger = med([b-a for a, b in zip(firsts[:-1], firsts[1:])]) if len(firsts) > 1 else 0
    if dy > 3:
        entry = "slideUp"
    elif gw > 1.18:
        entry = "scalePop"
    elif e["effects"]["haloRatio"] > 4 and sat(e["highlightColor"]) > 0.25:
        entry = "pulseGlow"
    elif ramp > 3:
        entry = "fadeIn"
    else:
        entry = "none"
    if len(firsts) > 2 and (firsts[-1]-firsts[0]) > 3 and e["highlight"]["count"]:
        entry = "wordReveal"
    dur = int(clamp(round(ramp*1000/24), 120, 420))
    st = int(clamp(round(stagger*1000/24), 20, 160))
    return entry, dur, st, {"medianDy": round(dy, 2), "medianWidthGrowth": round(gw, 3),
                            "medianRampFrames": round(ramp, 2), "wordFirsts": firsts}


def remeasure_colors(e):
    """Dominant quantized colours from the actual primary frame.

    Word-box medians can land between two gradient stops; a quantized mode of
    the frame's saturated / neutral glyph pixels is closer to what is shown.
    """
    frame = decode(e["index"])[e["primaryFrame"]]
    p = frame.astype(float)
    s = (p.max(axis=2)-p.min(axis=2)) / np.maximum(p.max(axis=2), 1)
    v = p.max(axis=2)
    hi_px = frame[(s > 0.32) & (v > 100)]
    panel = e.get("panel")
    light_panel = bool(panel and lum(panel["color"]) > 0.7)
    neutral = frame[(s < 0.22) & ((p.max(axis=2) < 90) if light_panel else (v > 150))]
    def mode(px, default):
        if not len(px):
            return default
        q = np.clip(np.round(px.astype(float)/12)*12, 0, 255).astype(int)
        keys, counts = np.unique(q, axis=0, return_counts=True)
        c = keys[int(np.argmax(counts))]
        return "#" + "".join(f"{int(z):02X}" for z in c)
    base = mode(neutral, e.get("baseColor") or "#FFFFFF")
    hi = mode(hi_px, e.get("highlightColor") or base)
    return base, hi


def build(e, ordinal):
    idx = e["index"]
    if e.get("empty"):
        t = {"id": f"motion-caption-{idx:03d}", "name": f"Motion Caption {ordinal:03d}",
             "category": "minimal",
             "typography": {"fontFamily": "Inter", "fontWeight": 400, "fontSize": 64,
                            "lineHeight": 1.2},
             "colors": {"text": "#FFFFFF", "highlight": "#FFFFFF"},
             "wordBehavior": {"mode": "plain"},
             "animation": {"entry": "fadeIn", "easing": "ease-out", "durationMs": 200,
                           "perWordStaggerMs": 40}}
        return t, {"id": t["id"], "sourceVideo": f"{idx}.mp4",
                   "measurement": e, "mapping": {"note": "no visible caption in source demos"}}
    base, hi = remeasure_colors(e)
    if e["highlight"]["count"] == 0:
        hi = base
    font, weight, font_why = font_of(e)
    entry, dur, stagger, tm = timing_of(e)
    p = e["panel"]
    t = {
        "id": f"motion-caption-{idx:03d}",
        "name": f"Motion Caption {ordinal:03d}",
        "category": category_of(e, hi),
        "typography": {
            "fontFamily": font, "fontWeight": weight,
            "fontSize": int(clamp(round(max(e["lineHeights"], default=20)*3), 60, 120)),
            "lineHeight": 1 if e["uppercase"] else 1.15,
            "textTransform": "uppercase" if e["uppercase"] else "none",
        },
        "colors": {"text": base, "highlight": hi},
        "wordBehavior": {"mode": "plain"},
        "animation": {"entry": entry, "easing": "ease-out",
                      "durationMs": dur, "perWordStaggerMs": stagger},
    }
    layout = {"align": e["align"]}
    if p:
        # Panel padding measured from the actual text bbox inside the panel.
        bx = e["bbox"]
        px0, py0, px1, py1 = p["bbox"]
        layout["containerPaddingX"] = int(clamp(min(bx[0]-px0, px1-bx[2])/3, 6, 40))
        layout["containerPaddingY"] = int(clamp(min(bx[1]-py0, py1-bx[3])/3, 6, 30))
        layout["borderRadius"] = 14 if p["fill"] > 0.85 else 8
        layout["lineGap"] = 0.2
        t["colors"]["background"] = p["color"]
    t["layout"] = layout
    h = e["highlight"]
    if h["pill"] and sat(hi) > 0.2:
        t["wordBehavior"] = {"mode": "bubbleHighlight", "activeWordColor": base,
                             "highlightBackground": hi}
    elif h["coloredText"] and sat(hi) > 0.2:
        t["wordBehavior"] = {"mode": "keywordHighlight", "activeWordColor": hi}
    elif h["underline"]:
        t["wordBehavior"] = {"mode": "keywordHighlight", "activeWordColor": hi}
    elif 0.3 < lum(base) < 0.65 and e["highlight"]["count"]:
        t["wordBehavior"] = {"mode": "blurInactive", "inactiveWordOpacity": 0.45,
                             "activeWordColor": hi}
    sh = e["effects"]["shadow"]
    if sh and sh["overlapShare"] > 0.18:
        t.setdefault("effects", {})["shadow"] = {
            "x": sh["x"], "y": sh["y"], "blur": 7, "color": "#000000"}
    full_panel = bool(p and p.get("share", 0) > 0.8)
    if e["effects"]["haloRatio"] > 1.3 and not full_panel:
        glow_col = hi if sat(hi) > 0.2 else base
        t.setdefault("effects", {})["glow"] = {
            "radius": int(clamp(8 + e["effects"]["haloRatio"]*6, 8, 32)),
            "color": glow_col,
            "intensity": round(clamp(0.5 + e["effects"]["haloRatio"]*0.25, 0.5, 1.6), 2)}
    if e["effects"]["haloRatio"] > 3 and (e["fillRatio"] or 0) < 0.6 and not full_panel:
        t.setdefault("effects", {})["blur"] = {"amount": 4, "activeWordOnly": True}
    limitations = []
    if h["underline"]:
        limitations.append("underline accent bar is not representable in CaptionTemplate")
    if e["effects"]["haloRatio"] > 6:
        limitations.append("heavy bloom / motion blur approximated")
    if p and sat(p["color"]) > 0.35:
        limitations.append("coloured panel may be a gradient")
    ev = {"id": t["id"], "sourceVideo": f"{idx}.mp4", "sourceFrame": e["primaryFrame"],
          "measurement": e, "mapping": {
              "fontBasis": font_why, "timing": tm,
              "wordModeBasis": {k: h[k] for k in ("count", "pill", "underline", "coloredText")},
              "effectBasis": e["effects"]}}
    return t, ev


def preview(records, out):
    sw, sh, cols = 250, 155, 5
    cv = Image.new("RGB", (cols*sw, ((len(records)+cols-1)//cols)*(sh+18)), (20, 20, 20))
    d = ImageDraw.Draw(cv)
    for k, (t, e) in enumerate(records):
        idx = int(t["id"].split("-")[-1])
        frame = e.get("measurement", e).get("primaryFrame", 45)
        img = Image.fromarray(decode(idx)[frame]).resize((sw, sh))
        x, y = (k % cols)*sw, (k//cols)*(sh+18)
        cv.paste(img, (x, y))
        d.text((x+2, y+sh+2), f"{t['id']} {t['wordBehavior']['mode']}/{t['animation']['entry']}",
               fill=(210, 235, 210))
    cv.save(out)


if __name__ == "__main__":
    ids = sorted(int(f[:-4]) for f in os.listdir(
        r"C:\Users\jishu\AppData\Local\Temp\opencode\motioncaption_presets\presets")
        if f.endswith(".mp4"))
    for b, (lo, hi) in enumerate(RANGES, 1):
        folder = os.path.join(STAGE, f"batch_{b:02d}")
        os.makedirs(folder, exist_ok=True)
        recs = []
        for idx in ids:
            if not (lo <= idx <= hi):
                continue
            e = json.load(open(os.path.join(EVIDENCE, f"{idx:03d}.json"), encoding="utf-8"))
            recs.append(build(e, ids.index(idx)+1))
        json.dump([r[0] for r in recs], open(os.path.join(folder, "presets.json"), "w", encoding="utf-8"),
                  indent=2)
        json.dump([r[1] for r in recs], open(os.path.join(folder, "evidence.json"), "w", encoding="utf-8"),
                  indent=1)
        preview(recs, os.path.join(folder, "preview.png"))
        print(f"batch {b:02d}: {len(recs)} presets", flush=True)
