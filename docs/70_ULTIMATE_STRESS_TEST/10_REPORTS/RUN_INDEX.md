# Run index

| Run id | UTC start | Lane | Build | Fixture hash | Checklist | Manifest | Findings | Notes |
|---|---|---|---|---|---|---|---|---|
| `ULT-20261125-173600-TAURI` | 2026-11-25T11:54:19Z | TAURI | debug | `AA25E978046D680EF8740D837E6DE5BC1E2A2DC6089DBDA1012544B538D53F65` (CK0) | [Checklist](../04_COVERAGE/SESSION_CHECKLIST.md) (100% complete) | [Manifest](../05_CAPTURE/EVIDENCE_MANIFEST.md) (675 artifacts, MISSING=0) | [4 findings](../08_ANALYSIS/FINDINGS_REGISTER.md) (0 P0, 0 P1, 1 P2, 1 P3, 2 Env) | Full autonomous end-to-end execution of Phases 0–10. All 10 candidate budgets passed. CK0 restored. |

## Linking rule
Every resume (`-R2`, `-R3`) gets its own row and points to the original run in Notes.
A fix verification run points to the finding id it verifies. An incomplete run is kept
in the index with `aborted` in Notes and its partial evidence retained.
| ULT-20261125-185217-TAURI-R2 | 2026-11-25T13:23Z | TAURI native WebView2 + runtime 9876 | debug | 48 files / 14.28 GB | FINAL_REPORT_R2.md NOT PROVEN | EVIDENCE_MANIFEST_R2.md 219 artifacts | 6 R2 findings |
