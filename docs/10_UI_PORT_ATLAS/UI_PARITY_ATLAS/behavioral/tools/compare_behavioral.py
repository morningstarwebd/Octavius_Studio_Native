#!/usr/bin/env python3
"""Manual-landmark React <-> GPUI comparison for the behavioral program.

Writes all outputs under a caller-supplied output directory (never into the
older atlas dirs). Indicative triage metric only, not geometry proof.

Usage: python compare_behavioral.py <react.png> <gpui.png> <name> <outDir>
       <rx> <ry> <rw> <rh> <gx> <gy> <gw> <gh>
"""
import json
import os
import sys

import numpy as np
from PIL import Image, ImageChops, ImageEnhance

react_path, gpui_path, name, out = sys.argv[1:5]
rx, ry, rw, rh, gx, gy, gw, gh = map(int, sys.argv[5:13])
os.makedirs(out, exist_ok=True)
r = Image.open(react_path).convert('RGB').crop((rx, ry, rx + rw, ry + rh))
g = Image.open(gpui_path).convert('RGB').crop((gx, gy, gx + gw, gy + gh)).resize(r.size, Image.Resampling.LANCZOS)
blend = Image.blend(r, g, 0.5)
diff = ImageChops.difference(r, g)
a = np.asarray(r, dtype=np.float32)
b = np.asarray(g, dtype=np.float32)
mae = float(np.abs(a - b).mean())
parity = max(0.0, 100.0 * (1 - mae / 255.0))
dr = a.reshape(-1, 3).mean(axis=0)
dg = b.reshape(-1, 3).mean(axis=0)
blend.save(os.path.join(out, name + '_blend.png'))
r.save(os.path.join(out, name + '_react_crop.png'))
g.save(os.path.join(out, name + '_gpui_crop.png'))
diff.save(os.path.join(out, name + '_diff.png'))
ImageEnhance.Contrast(diff).enhance(3).save(os.path.join(out, name + '_diff_x3.png'))
metrics = {
    'name': name,
    'react': {'file': os.path.abspath(react_path), 'rect': [rx, ry, rw, rh]},
    'gpui': {'file': os.path.abspath(gpui_path), 'rect': [gx, gy, gw, gh]},
    'mae': round(mae, 3),
    'indicative_pixel_parity_percent': round(parity, 2),
    'dominant_colour_delta_rgb': [round(float(x), 2) for x in (dg - dr)],
    'note': 'Manual landmark alignment; indicative triage only. Not proof of <=1px geometry.',
}
with open(os.path.join(out, name + '_compare.json'), 'w', encoding='utf-8') as f:
    json.dump(metrics, f, indent=2)
print(json.dumps(metrics, indent=2))
