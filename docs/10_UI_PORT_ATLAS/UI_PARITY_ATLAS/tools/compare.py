#!/usr/bin/env python3
"""
Alignment-aware React <-> GPUI visual comparison for the UI Parity Atlas.

The React capture is a 1600x900 (or 1536x864) viewport screenshot with no OS
chrome. The GPUI capture is the WINDOW CLIENT area (~1539x844) and may be
DPI-scaled. Naive full-frame subtraction would therefore report a huge false
delta. This tool:

  1. Takes a named crop from the React reference (exact rect from measurements).
  2. Searches for that crop inside the GPUI image using FFT phase correlation,
     testing a small scale ladder to absorb DPI/window-chrome differences.
  3. Extracts the aligned GPUI region and produces:
       - a 50/50 superimposition blend,
       - an amplified absolute-difference map,
       - MAE, pixel-parity %, and dominant-colour delta,
  4. Writes JSON metrics to measurements/ and images to captures/.

Usage:
  python docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/tools/compare.py \
      <react.png> <gpui.png> <cropName> <x> <y> <w> <h> [outPrefix]

Nothing is guessed: the React rect must come from a measurement JSON.
"""
import json
import os
import sys

import numpy as np
from PIL import Image, ImageChops, ImageEnhance

ATLAS = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
SUPER = os.path.join(ATLAS, "captures", "superimpose")
DIFF = os.path.join(ATLAS, "captures", "diffmaps")
MEAS = os.path.join(ATLAS, "measurements")
for d in (SUPER, DIFF, MEAS):
    os.makedirs(d, exist_ok=True)


def phase_offset(template, search):
    """Return (dy, dx) translation of template within search via phase correlation."""
    t = np.asarray(template.convert("L"), dtype=np.float32)
    s = np.asarray(search.convert("L"), dtype=np.float32)
    t = t - t.mean()
    s = s - s.mean()
    h = max(t.shape[0], s.shape[0]) * 2
    w = max(t.shape[1], s.shape[1]) * 2
    T = np.fft.fft2(t, s=(h, w))
    S = np.fft.fft2(s, s=(h, w))
    R = T * np.conj(S)
    R /= np.abs(R) + 1e-9
    r = np.fft.ifft2(R).real
    peak = np.unravel_index(int(np.argmax(r)), r.shape)
    dy = peak[0] if peak[0] < h // 2 else peak[0] - h
    dx = peak[1] if peak[1] < w // 2 else peak[1] - w
    return int(dy), int(dx), float(r[peak])


def dominant_color(img):
    a = np.asarray(img.convert("RGB"), dtype=np.float32)
    small = a[:: max(1, a.shape[0] // 64), :: max(1, a.shape[1] // 64)]
    return small.reshape(-1, 3).mean(axis=0)


def compare(react_path, gpui_path, name, x, y, w, h, prefix=None):
    react = Image.open(react_path).convert("RGB")
    gpui = Image.open(gpui_path).convert("RGB")
    x, y, w, h = int(x), int(y), int(w), int(h)
    crop = react.crop((x, y, x + w, y + h))

    best = None
    # Scale ladder: grow GPUI to absorb window chrome / DPI differences.
    for scale100 in range(100, 111):
        sc = scale100 / 100.0
        gw = max(1, int(gpui.width * sc))
        gh = max(1, int(gpui.height * sc))
        candidate = gpui.resize((gw, gh), Image.Resampling.LANCZOS) if sc != 1.0 else gpui
        dy, dx, score = phase_offset(crop, candidate)
        if best is None or score > best[0]:
            best = (score, sc, dx, dy, candidate)
    score, sc, dx, dy, aligned = best

    # dx/dy locate the crop inside `aligned`. Clamp to valid bounds.
    ax0 = max(0, min(dx, aligned.width - w))
    ay0 = max(0, min(dy, aligned.height - h))
    gpui_crop = aligned.crop((ax0, ay0, ax0 + w, ay0 + h))

    blend = Image.blend(crop, gpui_crop, 0.5)
    diff = ImageChops.difference(crop, gpui_crop)
    diff_amp = ImageEnhance.Brightness(diff).enhance(3.0)

    prefix = prefix or f"{name}"
    blend.save(os.path.join(SUPER, f"{prefix}_blend.png"))
    diff.save(os.path.join(DIFF, f"{prefix}_diff.png"))
    diff_amp.save(os.path.join(DIFF, f"{prefix}_diff_x3.png"))
    crop.save(os.path.join(SUPER, f"{prefix}_react_crop.png"))
    gpui_crop.save(os.path.join(SUPER, f"{prefix}_gpui_crop.png"))

    a = np.asarray(crop, dtype=np.float32)
    b = np.asarray(gpui_crop, dtype=np.float32)
    mae = float(np.abs(a - b).mean())
    parity = 100.0 * (1.0 - mae / 255.0)
    dom_r, dom_g = dominant_color(crop), dominant_color(gpui_crop)
    color_delta = float(np.abs(dom_r - dom_g).mean())

    result = {
        "crop": name,
        "react_rect": {"x": x, "y": y, "w": w, "h": h},
        "alignment": {
            "gpuiscale": round(sc, 3),
            "phase_score": round(score, 5),
            "matched_origin_in_scaled_gpui": {"x": ax0, "y": ay0},
            "note": "translation+scale solved by FFT phase correlation; client-area vs viewport offset absorbed",
        },
        "metrics": {
            "mean_absolute_error_0_255": round(mae, 3),
            "pixel_parity_percent": round(parity, 2),
            "dominant_color_react": [round(v, 1) for v in dom_r.tolist()],
            "dominant_color_gpui": [round(v, 1) for v in dom_g.tolist()],
            "dominant_color_delta_0_255": round(color_delta, 2),
        },
        "evidence": {
            "blend": f"captures/superimpose/{prefix}_blend.png",
            "diff": f"captures/diffmaps/{prefix}_diff.png",
            "diff_x3": f"captures/diffmaps/{prefix}_diff_x3.png",
            "react_crop": f"captures/superimpose/{prefix}_react_crop.png",
            "gpui_crop": f"captures/superimpose/{prefix}_gpui_crop.png",
        },
    }
    with open(os.path.join(MEAS, f"{prefix}_compare.json"), "w", encoding="utf-8") as f:
        json.dump(result, f, indent=2)
    return result


def main():
    if len(sys.argv) < 8:
        print(__doc__)
        sys.exit(1)
    react, gpui, name, x, y, w, h = sys.argv[1:8]
    prefix = sys.argv[8] if len(sys.argv) > 8 else None
    r = compare(react, gpui, name, x, y, w, h, prefix)
    print(json.dumps(r, indent=2))


if __name__ == "__main__":
    main()
