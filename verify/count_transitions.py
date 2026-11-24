import re
from collections import Counter

base = "apps/editor-ui/src/features/editor/data/adopted-transitions/"
all_calls = []
for name in ["catalog-base.ts", "catalog-legacy.ts", "catalog-extended.ts"]:
    text = open(base + name, encoding="utf-8").read()
    calls = re.findall(r'\b(?:ready|partial|pending)\(\s*"([^"]+)"\s*,\s*"([^"]+)"\s*,\s*"([^"]+)"', text)
    print(name, len(calls), dict(Counter(c[2] for c in calls)))
    all_calls.extend(calls)
print("TOTAL", len(all_calls))
print("GROUPS", dict(Counter(c[2] for c in all_calls)))
