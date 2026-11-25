#!/usr/bin/env python3
"""
Manual-rect React <-> GPUI superimposition (honest, documented alignment).

Why manual rects: the React capture is a 1600x900 viewport with no OS chrome;
the GPUI capture is the window client area (~1539x844) with different panel
proportions. Automatic phase correlation produced false peaks on dark panels,
so alignment is instead performed by a human-visible landmark match: the rect
of the SAME logical surface is recorded on BOTH sides, and the GPUI crop is
resampled to the React crop size before comparison.

Usage:
  python compare_manual.py <react.png> <gpui.png> <name> \
      <rx> <ry> <rw> <rh> <gx> <gy> <gw> <gh> [prefix]

Outputs (into ../captures): 50/50 blend, absolute diff, x3 diff, both crops.
Metrics: MAE, indicative pixel parity %, dominant-colour delta, and an explicit
alignment note. The number is indicative only — it is NOT proof of <=1px
geometry; geometry is verified separately against measurements/*.json.
"""
import json
import os
import sys

import numpy as np
from PIL import Image, ImageChops, ImageEnhance

ATLAS = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
OUTS = {
    "blend": os.path.join(ATLAS, "captures", "superimpose"),
    "diff": os.path.join(ATLAS, "captures", "diffmaps"),
    "meas": os.path.join(ATLAS, "measurements"),
}
for d in OUTS.values():
    os.makedirs(d, exist_ok=True)


def dom_color(img):
    a = np.asarray(img.convert("RGB"), dtype=np.float32)
    s = a[:: max(1, a.shape[0] // 48), :: max(1, a.shape[1] // 48)]
    return s.reshape(-1, 3).mean(axis=0)


def run(react_p, gpui_p, name, rx, ry, rw, rh, gx, gy, gw, gh, prefix=None):
    react = Image.open(react_p).convert("RGB")
    gpui = Image.open(gpui_p).convert("RGB")
    rc = react.crop((int(rx), int(ry), int(rx) + int(rw), int(ry) + int(rh)))
    gc = gpui.crop((int(gx), int(gy), int(gx) + int(gw), int(gy) + int(gh)))
    resampled = gc.size != rc.size
    if resampled:
        gc = gc.resize(rc.size, Image.Resampling.LANCZOS)

    prefix = prefix or name
    blend = Image.blend(rc, gc, 0.5)
    diff = ImageChops.difference(rc, gc)
    ImageEnhance.Brightness(diff).enhance(3.0)
    blend.save(os.path.join(OUTS["blend"], f"{prefix}_blend.png"))
    diff.save(os.path.join(OUTS["diff"], f"{prefix}_diff.png"))
    ImageEnhance.Brightness(diff).enhance(3.0).save(os.path.join(OUTS["diff"], f"{prefix}_diff_x3.png"))
    rc.save(os.path.join(OUTS["blend"], f"{prefix}_react_crop.png"))
    gc.save(os.path.join(OUTS["blend"], f"{prefix}_gpui_crop.png"))

    a = np.asarray(rc, dtype=np.float32)
    b = np.asarray(gc, dtype=np.float32)
    mae = float(np.abs(a - b).mean())
    parity = 100.0 * (1.0 - mae / 255.0)
    dr, dg = dom_color(rc), dom_color(gc)
    result = {
        "surface": name,
        "react_rect": [int(rx), int(ry), int(rw), int(rh)],
        "gpui_rect": [int(gx), int(gy), int(gw), int(gh)],
        "gpui_crop_resampled": resampled,
        "alignment_note": "manual landmark match of the same logical surface; GPUI is window-client capture at different scale, so MAE is indicative only",
        "metrics": {
            "mae_0_255": round(mae, 3),
            "indicative_pixel_parity_percent": round(parity, 2),
            "dominant_color_react": [round(v, 1) for v in dr.tolist()],
            "dominant_color_gpui": [round(v, 1) for v in dg.tolist()],
            "dominant_color_delta": round(float(np.abs(dr - dg).mean()), 2),
        },
        "evidence": {
            "blend": f"captures/superimpose/{prefix}_blend.png",
            "diff": f"captures/diffmaps/{prefix}_diff.png",
            "react_crop": f"captures/superimpose/{prefix}_react_crop.png",
            "gpui_crop": f"captures/superimpose/{prefix}_gpui_crop.png",
        },
    }
    with open(os.path.join(OUTS["meas"], f"{prefix}_compare.json"), "w", encoding="utf-8") as f:
        json.dump(result, f, indent=2)
    return result


def main():
    if len(sys.argv) < 12:
        print(__doc__)
        sys.exit(1)
    args = sys.argv[1:12]
    prefix = sys.argv[12] if len(sys.argv) > 12 else None
    print(json.dumps(run(*args, prefix), indent=2))


if __name__ == "__main__":
    main()
