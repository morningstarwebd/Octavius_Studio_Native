import re

base = "apps/editor-ui/src/features/editor/data/adopted-transitions/"
react = {}
for name in ["catalog-base.ts", "catalog-legacy.ts", "catalog-extended.ts"]:
    text = open(base + name, encoding="utf-8").read()
    for donor, label, group in re.findall(
        r'\b(?:ready|partial|pending)\(\s*"([^"]+)"\s*,\s*"([^"]+)"\s*,\s*"([^"]+)"', text
    ):
        react.setdefault(group, []).append((donor, label))

gpui_text = open("apps/native-gpui/src/ui/transitions_panel.rs", encoding="utf-8").read()
gpui = {}
for label, group, badge, donor in re.findall(
    r'TransitionItem\s*\{\s*name:\s*"([^"]+)"\s*,\s*group:\s*"([^"]+)"\s*,\s*badge:\s*([^,]+)\s*,\s*id:\s*"([^"]+)"',
    gpui_text,
):
    gpui.setdefault(group.lower(), []).append((donor, label))

for group in ["Dissolve", "Wipe", "Lights", "Grunge", "Transformers", "Immersive"]:
    r = react.get(group, [])
    g = gpui.get(group.lower(), [])
    print(f"=== {group}: react={len(r)} gpui={len(g)}")
    if [x[1] for x in r] != [x[1] for x in g]:
        for i in range(max(len(r), len(g))):
            rn = r[i][1] if i < len(r) else "<none>"
            gn = g[i][1] if i < len(g) else "<none>"
            if rn != gn:
                print(f"  {i}: React={rn!r} GPUI={gn!r}")
