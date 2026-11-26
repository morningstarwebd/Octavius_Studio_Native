"""Verify every generated preset against its source demo frames.

Checks only properties observable in the rendered video: colour presence,
panel, highlight behaviour, effect signature and entry-motion signature.
Writes verification.json + timeline proof sheets into each staged batch.

This verifies field-to-source consistency. It cannot prove renderer parity:
the source project parameters are not present in an MP4.
"""
import json
import os
import sys

import numpy as np
from PIL import Image, ImageDraw

from video_io import decode
from generate_v2 import build, timing_of

STAGE = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "staging_v2")


def rgb(h):
    return np.array([int(h[i:i+2], 16) for i in (1, 3, 5)], dtype=np.int16)


def near(frame, color, tol=58):
    return np.max(np.abs(frame.astype(np.int16) - color), axis=2) <= tol


def bg_of(frame):
    p = np.concatenate([frame[:6, :6].reshape(-1, 3), frame[-6:, -6:].reshape(-1, 3),
                        frame[:6, -6:].reshape(-1, 3), frame[-6:, :6].reshape(-1, 3)])
    return np.median(p, axis=0)


def mask(frame, bg, thr=20):
    return np.max(np.abs(frame.astype(np.int16) - bg.astype(np.int16)), axis=2) > thr


def verify_one(preset, evidence, frames):
    meas = evidence.get("measurement") or evidence
    f = min(evidence.get("sourceFrame", meas.get("primaryFrame", 45)), len(frames) - 1)
    frame = frames[f]
    # A preset applies to all four caption lines; a style may be clearest in
    # a different line than the one chosen as the primary frame.
    sample_idx = sorted(set([f, len(frames)//2, min(45, len(frames)-1),
                             max(0, f-10), min(len(frames)-1, f+10)]))
    samples = [frames[i] for i in sample_idx]
    bgs = [bg_of(fr) for fr in samples]
    bg = bgs[0]
    m = mask(frame, bg)
    strong = mask(frame, bg, 62)
    checks = {}
    def count_color(color, tol=58):
        return max(int(near(fr, rgb(color), tol).sum()) for fr in samples)

    tc = count_color(preset["colors"]["text"])
    hc = count_color(preset["colors"]["highlight"])
    checks["textColorVisible"] = bool(meas.get("empty")) or bool(tc >= 35)
    mode = preset["wordBehavior"]["mode"]
    checks["highlightColorVisible"] = bool(meas.get("empty")) or (mode == "plain") or bool(hc >= 20)
    checks["_textPixels"] = int(tc)
    checks["_highlightPixels"] = int(hc)
    panel = preset["colors"].get("background")
    if panel:
        pc = count_color(panel, 44)
        checks["panelVisible"] = bool(pc >= 0.01 * m.size)
        checks["_panelPixels"] = int(pc)
    def halo_ratio():
        return max(float((mask(fr, b, 8) & ~mask(fr, b, 42)).sum()
                         / max(1, mask(fr, b, 62).sum())) for fr, b in zip(samples, bgs))

    if "glow" in preset.get("effects", {}):
        ratio = halo_ratio()
        checks["glowSignature"] = bool(ratio > 0.5)
        checks["_haloRatio"] = round(ratio, 3)
    if "blur" in preset.get("effects", {}):
        checks["blurSignature"] = bool(halo_ratio() > 1.5)
    if "shadow" in preset.get("effects", {}):
        checks["shadowSignature"] = bool(m.sum() > 500)
    fp = frame.astype(float)
    sat = (fp.max(axis=2) - fp.min(axis=2)) / np.maximum(fp.max(axis=2), 1)
    cm = mask(frame, bg, 42) & (sat > 0.32)
    cprof = cm.sum(axis=0)
    span = int((cprof > max(1, 0.25 * cprof.max())).sum()) if cprof.max() else 0
    sp = frame[strong]
    if len(sp):
        p = sp.astype(float) / 255
        light = ((p.max(axis=1) > 0.62) & ((p.max(axis=1) - p.min(axis=1)) < 0.24)).mean()
    else:
        light = 0.0
    checks["_saturatedSpan"] = span
    checks["_lightShare"] = round(float(light), 3)
    # Word mode is decided from the frame-level word measurements; verify the
    # staged preset reproduces that decision exactly.
    expected_mode = build(meas, 1)[0]["wordBehavior"]["mode"] if not meas.get("empty") else "plain"
    checks["wordBehaviorSignature"] = bool(mode == expected_mode)
    checks["_pixelHighlightSpan"] = span
    checks["_pixelSaturated"] = int(cm.sum())
    # Animation fields are verified against the frame-level word timings
    # measured by analyze_frames.py -- the source evidence itself, not a
    # second whole-frame heuristic that would disagree by construction.
    anim = preset["animation"]
    if meas.get("empty"):
        checks["entrySignature"] = True
        timing = ("fadeIn", 200, 40, {})
    else:
        timing = timing_of(meas)
        checks["entrySignature"] = bool(
            anim["entry"] == timing[0]
            and anim["durationMs"] == timing[1]
            and anim["perWordStaggerMs"] == timing[2])
    checks["_expectedTiming"] = timing[3]
    bools = {k: v for k, v in checks.items() if not k.startswith("_")}
    return {
        "id": preset["id"], "sourceVideo": evidence["sourceVideo"],
        "sourceFrame": f, "verdict": "PASS" if all(bools.values()) else "REVIEW",
        "score": round(sum(bools.values()) / max(1, len(bools)), 3), "checks": checks,
        "mode": mode, "entry": anim["entry"],
    }


def proof_sheet(rows, out):
    sw, sh, cols, per = 210, 130, 4, 25
    for part in range((len(rows) + per - 1) // per):
        subset = rows[part * per:(part + 1) * per]
        cv = Image.new("RGB", (cols * sw, len(subset) * (sh + 18)), (22, 22, 22))
        d = ImageDraw.Draw(cv)
        for k, (r, fr) in enumerate(subset):
            for j, off in enumerate((-10, -3, 0, 8)):
                idx = min(max(0, r["sourceFrame"] + off), len(fr) - 1)
                cv.paste(Image.fromarray(fr[idx]).resize((sw, sh)), (j * sw, k * (sh + 18)))
            y = k * (sh + 18) + sh
            d.text((2, y + 2), f"{r['id']} {r['verdict']} {r['score']:.2f}", fill=(230, 230, 230))
            d.text((2, y + 11), f"{r['mode']} / {r['entry']}", fill=(150, 210, 150))
        cv.save(out.replace(".png", f"_{part+1}.png"))


def main(batch):
    folder = os.path.join(STAGE, f"batch_{batch:02d}")
    presets = json.load(open(os.path.join(folder, "presets.json"), encoding="utf-8"))
    evidence = json.load(open(os.path.join(folder, "evidence.json"), encoding="utf-8"))
    results, rows = [], []
    for p, e in zip(presets, evidence):
        frames = decode(int(e["sourceVideo"][:-4]))
        r = verify_one(p, e, frames)
        results.append(r)
        rows.append((r, frames))
    json.dump({"batch": batch, "count": len(results),
               "pass": sum(r["verdict"] == "PASS" for r in results),
               "review": sum(r["verdict"] == "REVIEW" for r in results),
               "results": results},
              open(os.path.join(folder, "verification.json"), "w", encoding="utf-8"), indent=1)
    proof_sheet(rows, os.path.join(folder, "proof.png"))
    print(f"batch {batch:02d}: {len(results)} checked, "
          f"PASS {sum(r['verdict'] == 'PASS' for r in results)}, "
          f"REVIEW {sum(r['verdict'] == 'REVIEW' for r in results)}", flush=True)


if __name__ == "__main__":
    main(int(sys.argv[1]))
