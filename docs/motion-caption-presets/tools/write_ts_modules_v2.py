"""Emit compact line-limited TS data modules from staging_v2 presets."""
import json
import os

DATA = r"D:\Octavius_Studio_Native\apps\editor-ui\src\features\editor\data"
STAGE = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "staging_v2")
HEADER = ("// GENERATED from docs/motion-caption-presets/staging_v2 — frame-level reconstructions.\n"
          'import type { CaptionTemplate } from "./caption-template-types";\n\n')

index = [HEADER]
exports = []
for b in range(1, 11):
    data = json.load(open(os.path.join(STAGE, f"batch_{b:02d}", "presets.json"), encoding="utf-8"))
    name = f"motionCaptionTemplatesBatch{b:02d}"
    lines = [HEADER, f"export const {name}: CaptionTemplate[] = [\n"]
    for t in data:
        lines.append("  " + json.dumps(t, separators=(",", ":"), ensure_ascii=False) + ",\n")
    lines.append("];\n")
    open(os.path.join(DATA, f"caption-templates-motion-{b:02d}.ts"), "w",
         encoding="utf-8", newline="\n").writelines(lines)
    index.append(f'import {{ {name} }} from "./caption-templates-motion-{b:02d}";\n')
    exports.append(f"  ...{name},\n")

index.append("\nexport const motionCaptionTemplates: CaptionTemplate[] = [\n")
index.extend(exports)
index.append("];\n")
open(os.path.join(DATA, "caption-templates-motion.ts"), "w", encoding="utf-8", newline="\n").writelines(index)
print("wrote 10 TS modules from v2 staging")
