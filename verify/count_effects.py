import re, glob, os
from collections import Counter

base = "apps/editor-ui/src/features/editor/data/video-effects"
counts = Counter()
for path in glob.glob(base + "/**/*.ts", recursive=True):
    text = open(path, encoding="utf-8", errors="replace").read()
    for category in re.findall(r'category:\s*"([a-z-]+)"', text):
        counts[category] += 1
print("total", sum(counts.values()))
for key in sorted(counts):
    print(key, counts[key])
