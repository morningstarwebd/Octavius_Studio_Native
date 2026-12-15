import sys
import numpy as np
from PIL import Image

def load(p):
    return np.asarray(Image.open(p).convert("RGB")).astype(np.int32)

def rms(a, b):
    d = a.astype(np.float64) - b.astype(np.float64)
    return float(np.sqrt(np.mean(d * d)))

def resample_chain(p, box=(711, 400)):
    im = Image.open(p).convert("RGB")
    small = im.resize(box, Image.BILINEAR)
    return np.asarray(small.resize((1920, 1080), Image.BILINEAR)).astype(np.int32)

editor_p, legacy_p, skia_p = sys.argv[1], sys.argv[2], sys.argv[3]
editor = load(editor_p)
legacy = load(legacy_p)
skia = load(skia_p)
legacy_r = resample_chain(legacy_p)
skia_r = resample_chain(skia_p)
print(f"legacy_vs_legacy_resampled rms={rms(legacy, legacy_r):.2f}")
print(f"editor_vs_legacy rms={rms(editor, legacy):.2f}")
print(f"editor_vs_legacy_resampled rms={rms(editor, legacy_r):.2f}")
print(f"skia_vs_legacy rms={rms(skia, legacy):.2f}")
print(f"skia_vs_legacy_resampled rms={rms(skia, legacy_r):.2f}")
print(f"skia_resampled_vs_legacy_resampled rms={rms(skia_r, legacy_r):.2f}")
print(f"editor_vs_skia_resampled rms={rms(editor, skia_r):.2f}")
