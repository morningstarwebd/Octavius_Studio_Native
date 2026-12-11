# Coverage and Reconciliation — OCTAVIUS-IND-UAT-001

Inventory: `Evidence\03_INTERFACE_INVENTORY.csv` (atomic records, one per discovered control/menu item).

| Status | Count |
|---|---:|
| PASS | 23 |
| PARTIAL | 9 |
| INCONCLUSIVE | 6 |
| FAIL (in inventory statuses; defects listed in 10_) | 0* |
| BLOCKED | 0 |
| NOT TESTED | 458 |
| **Total discovered records** | **496** |

Arithmetic: 23 + 9 + 6 + 458 = **496** = total records. Tested = 38 (PASS+PARTIAL+INCONCLUSIVE). Every record has exactly one status; excluded-effect/transition/keyframe controls were exercised opportunistically per sponsor add-on (Levels PASS, keyframes PASS, transition INCONCLUSIVE) and otherwise remain NOT TESTED rather than EXCLUDED.

\* FAIL outcomes are carried as defects in 10_DEFECT_REGISTER.md (DEF-UAT-01…09) rather than per-control FAIL rows, because several defects span workflows (crash, export-black, persistence) rather than single controls. Control-level FAILs: project-name fields, Width/Height/FPS-increment spinners, keyboard Ctrl+Z path — tracked under DEF-UAT-03/04/05.

Method limits: inventory dedupes identical (Name,Type) across workspaces (e.g., same-name buttons in different panels collapse), so 496 is a lower bound on true atomic controls (~556 baseline UIA elements, 362 unique actionable). Menu items (134) derived as names present in menu-open dumps but absent from baseline.
