"""Apply the reviewed refinements to the 30 curated caption presets.

Source: caption_template_refiner.html (user-provided review). Only the listed
parameters are changed; all other fields stay byte-equal to the original.
"""
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
DATA_TS = os.path.join(ROOT, "apps", "editor-ui", "src", "features", "editor", "data", "caption-templates.ts")

R = {
    "kalakar-glow": {
        "typography.fontSize": 104, "animation.durationMs": 200,
        "effects.glow.radius": 22, "effects.glow.intensity": 1.2,
        "wordBehavior.breakRowScale": 0.55,
    },
    "kalakar": {
        "typography.fontSize": 100, "animation.entry": "slideUpImpact",
        "animation.durationMs": 180, "effects.glow.radius": 10,
        "effects.glow.intensity": 0.8,
    },
    "deep-glow": {
        "colors.glow": "#BF5FFF", "effects.glow.color": "#BF5FFF",
        "effects.glow.radius": 24, "animation.durationMs": 300,
        "typography.fontSize": 100,
    },
    "kalakar-word": {
        "wordBehavior.inactiveWordOpacity": 0.25, "effects.blur.amount": 6,
        "animation.durationMs": 300, "animation.perWordStaggerMs": 70,
        "wordBehavior.breakRowScale": 0.5,
    },
    "kalakar-shadow": {
        "effects.shadow.x": 4, "effects.shadow.y": 4, "effects.shadow.blur": 2,
        "animation.entry": "slideUpImpact", "animation.durationMs": 200,
        "colors.highlight": "#FF9500", "wordBehavior.activeWordColor": "#FF9500",
    },
    "hormozi-style": {
        "typography.fontSize": 112, "colors.text": "#A8E535",
        "effects.shadow.x": 8, "effects.shadow.y": 8,
        "animation.entry": "scalePop", "animation.durationMs": 180,
        "effects.stroke.width": 0.03,
    },
    "double-trouble": {
        "typography.fontSize": 88, "animation.durationMs": 260,
        "animation.perWordStaggerMs": 50, "layout.lineGap": 0.2,
        "layout.borderRadius": 8, "colors.background": "rgba(0,0,0,0.85)",
    },
    "devin-jatho": {
        "colors.text": "#B56DFF", "typography.fontSize": 108,
        "effects.shadow.blur": 16, "animation.durationMs": 160,
    },
    "black-punch": {
        "typography.fontSize": 110, "effects.stroke.width": 0.04,
        "effects.stroke.color": "#FFFFFF", "colors.text": "#111111",
        "animation.durationMs": 180,
    },
    "tabahi": {
        "typography.fontSize": 108, "effects.stroke.width": 0.05,
        "animation.entry": "slideUpImpact", "animation.durationMs": 180,
        "effects.shadow.x": 3, "effects.shadow.y": 3,
    },
    "seedha-saadha": {
        "typography.fontSize": 100, "effects.shadow.x": 4,
        "effects.shadow.y": 4, "effects.shadow.blur": 1,
        "animation.durationMs": 180,
    },
    "ziada": {
        "typography.fontSize": 80, "colors.background": "rgba(10,10,10,0.9)",
        "layout.borderRadius": 10, "animation.entry": "staggeredLineReveal",
        "animation.durationMs": 220, "animation.perWordStaggerMs": 60,
    },
    "mota": {
        "animation.durationMs": 100, "colors.highlight": "#86FF00",
        "wordBehavior.activeWordColor": "#86FF00", "typography.fontSize": 92,
    },
    "ali-abdaal": {
        "typography.fontWeight": 600, "animation.entry": "slideUp",
        "animation.durationMs": 160, "layout.borderRadius": 10,
        "colors.background": "rgba(255,255,255,0.95)",
    },
    "clean-motion": {
        "typography.fontSize": 68, "typography.fontWeight": 500,
        "typography.lineHeight": 1.15, "animation.durationMs": 120,
    },
    "clean-glow-style": {
        "effects.glow.radius": 10, "effects.glow.intensity": 0.7,
        "typography.fontWeight": 500, "animation.durationMs": 130,
    },
    "kalakar-clean": {
        "typography.fontWeight": 500, "typography.fontSize": 68,
        "effects.shadow.blur": 3, "effects.shadow.color": "rgba(0,0,0,0.5)",
    },
    "search-bar": {
        "layout.borderRadius": 999, "layout.containerPaddingX": 24,
        "layout.containerPaddingY": 12, "animation.entry": "slideUp",
        "animation.durationMs": 160, "colors.background": "rgba(0,0,0,0.88)",
    },
    "dull": {
        "name": "Lobster Soft", "typography.fontSize": 84,
        "typography.lineHeight": 1.15, "effects.shadow.color": "rgba(0,0,0,0.5)",
        "animation.durationMs": 180, "animation.perWordStaggerMs": 50,
    },
    "bubble-style": {
        "animation.durationMs": 140,
        "wordBehavior.highlightBackground": "#3DB87A", "typography.fontSize": 92,
    },
    "editing-skool": {
        "animation.durationMs": 130, "typography.fontSize": 100,
        "colors.highlight": "#FF8C00", "wordBehavior.highlightBackground": "#FF8C00",
    },
    "mr-beast-style-1": {
        "typography.fontSize": 110, "effects.stroke.width": 0.055,
        "effects.shadow.blur": 2, "animation.durationMs": 180,
    },
    "mr-beast-style-2": {
        "colors.text": "#FFD600", "effects.shadow.y": 3,
        "animation.entry": "scalePop", "animation.durationMs": 180,
        "effects.stroke.width": 0.03,
    },
    "highlighted-word": {
        "animation.durationMs": 100, "colors.highlight": "#FF9F1C",
        "wordBehavior.activeWordColor": "#FF9F1C", "typography.fontSize": 92,
    },
    "top-up": {
        "animation.durationMs": 100, "colors.highlight": "#FFD600",
        "wordBehavior.activeWordColor": "#FFD600", "typography.fontSize": 92,
    },
    "zero-gravity": {
        "animation.durationMs": 200, "animation.perWordStaggerMs": 55,
        "colors.background": "#E5325E", "layout.containerPaddingX": 32,
    },
    "delhi": {
        "colors.text": "#999999", "effects.glow.intensity": 0.5,
        "animation.durationMs": 250, "typography.fontSize": 60,
        "typography.fontWeight": 300,
    },
    "iman-gadzhi": {
        "animation.entry": "slideUp", "animation.durationMs": 160,
        "typography.fontSize": 80, "typography.lineHeight": 1.1,
        "effects.shadow": {"x": 2, "y": 2, "blur": 12, "color": "rgba(0,0,0,0.5)"},
    },
    "pixelated-word": {
        "animation.durationMs": 90, "typography.fontSize": 92,
        "effects.glow": {"radius": 8, "color": "#00FF41", "intensity": 0.6},
        "colors.text": "#E0FFE0",
    },
    "liquid-glass": {
        "effects.backdropBlur": 16, "layout.borderRadius": 40,
        # width < 1 is a font-size fraction in apply patch: 0.0078125 * 64 = 0.5px
        "effects.stroke": {"width": 0.0078125, "color": "rgba(255,255,255,0.3)"},
        "animation.durationMs": 180, "typography.fontWeight": 400,
    },
}


def set_path(obj, path, value):
    parts = path.split(".")
    cur = obj
    for p in parts[:-1]:
        cur = cur.setdefault(p, {})
    cur[parts[-1]] = value


data = json.load(open(os.path.join(HERE, "curated-presets.json"), encoding="utf-8"))
templates = data["templates"]
assert len(templates) == 30
for t in templates:
    for path, value in R.get(t["id"], {}).items():
        set_path(t, path, value)
assert len(R) == 30, f"expected 30 refinement sets, got {len(R)}"

ts = open(DATA_TS, encoding="utf-8").read()
marker = "export const DEFAULT_TEMPLATE_ID"
tail = ts[ts.index(marker):]
lines = ['import type { CaptionTemplate } from "./caption-template-types";',
         "", "export const templates: CaptionTemplate[] = ["]
for t in templates:
    lines.append(json.dumps(t, indent="\t", ensure_ascii=False) + ",")
lines.append("];")
lines.append("")
lines.extend(tail.splitlines())
open(DATA_TS, "w", encoding="utf-8", newline="\n").write("\n".join(lines) + "\n")
json.dump(data, open(os.path.join(HERE, "curated-presets.json"), "w", encoding="utf-8"), indent=2)
print("refined 30 presets in", DATA_TS)
