"""Validate staged presets against the CaptionTemplate closed vocabularies."""
import json
import os
import re
import sys

STAGE = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "staging_v2")
ENTRY = {"none", "fadeIn", "slideUp", "scalePop", "bounce", "pulseGlow", "wordReveal",
         "karaoke", "typeIn", "slideUpImpact", "staggeredLineReveal"}
MODES = {"plain", "keywordHighlight", "currentWord", "bubbleHighlight", "blurInactive",
         "splitBlocks", "doubleLine", "singleWordPunch", "retroPixel", "glass",
         "travellingPill", "stackedLines"}
CATS = {"neon", "bold", "minimal", "cinematic", "viral", "creator", "retro", "glass"}
total = errors = 0
for b in range(1, 11):
    p = os.path.join(STAGE, f"batch_{b:02d}", "presets.json")
    data = json.load(open(p, encoding="utf-8"))
    ids = set()
    for i, t in enumerate(data):
        total += 1
        for k in ("id", "name", "category", "typography", "colors", "animation", "wordBehavior"):
            if k not in t:
                errors += 1; print(f"batch{b} {i}: missing {k}")
        if t["id"] in ids:
            errors += 1; print(f"batch{b}: duplicate {t['id']}")
        ids.add(t["id"])
        if t["category"] not in CATS:
            errors += 1; print(f"batch{b} {i}: category {t['category']}")
        if t["animation"]["entry"] not in ENTRY:
            errors += 1; print(f"batch{b} {i}: entry {t['animation']['entry']}")
        if t["wordBehavior"]["mode"] not in MODES:
            errors += 1; print(f"batch{b} {i}: mode {t['wordBehavior']['mode']}")
        if "fontFamily" not in t["typography"]:
            errors += 1; print(f"batch{b} {i}: fontFamily")
        for c in ("text", "highlight", "background"):
            v = t["colors"].get(c)
            if v is not None and not re.fullmatch(r"#[0-9A-Fa-f]{6}", v):
                errors += 1; print(f"batch{b} {i}: colour {c}={v}")
    print(f"batch {b:02d}: {len(data)} presets validated")
print(f"TOTAL {total} presets, {errors} schema errors")
sys.exit(1 if errors else 0)
