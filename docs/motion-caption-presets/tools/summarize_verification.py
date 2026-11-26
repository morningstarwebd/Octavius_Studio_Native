"""Aggregate the per-batch verification verdicts."""
import json
import os

STAGE = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "staging_v2")
total = passed = review = 0
for b in range(1, 11):
    p = os.path.join(STAGE, f"batch_{b:02d}", "verification.json")
    if not os.path.exists(p):
        print(f"batch {b:02d}: NOT VERIFIED")
        continue
    d = json.load(open(p, encoding="utf-8"))
    print(f"batch {b:02d}: {d['count']} checked, PASS {d['pass']}, REVIEW {d['review']}")
    total += d["count"]
    passed += d["pass"]
    review += d["review"]
print(f"TOTAL {total} PASS {passed} REVIEW {review}")
