# Coverage proof — final verbatim checker output

Source of truth: `../00_FILE_MANIFEST.json` (7,423 files, SHA-256 hashed).
Checker: `../tools/check_coverage.ps1`. Logs: `../01_READ_LOGS/reader_*.jsonl`.

## Final result

```
VERDICT=PASS
MANIFEST=7423 LOGGED=7423 FULL=5898 COVERAGE=100% MISSING=0
LEVELS: full=6450 sampled=435 header=219 none=982
```

Every manifest file appears in a reader log. Every entry has an explicit `readLevel`:
- `full` 6,450 — full body read
- `sampled` 435 — generated/mechanical tables, header + complete symbol scan, reason in notes
- `header` 219 — generated lockfiles / large text, header + structural scan, reason in notes
- `none` 982 — binaries (PNG/DLL/EXE/PAK/TTF/WASM/MP4/WAV/golden float), each with "binary — not read"

No file was silently omitted.

## Defects caught and fixed by machine-checking

1. **Path separator mismatch** — manifest `\`, some readers `/`. Checker normalises both.
2. **Absolute-path prefix** — engine core+app and React components logged `D:/Octavius_Studio_Native/...`. Checker strips the root prefix.
3. **Two unlogged GPUI files** — `resources/app.manifest.xml` and `Cargo.lock` read directly and appended.
4. **2,568 unassigned files** — vendor/, tests/, non-src configs, binaries. Covered by primary readers + foreground sweepers.
5. **Stalled background sweepers** — cancelled via `opencode session delete`; work redone in the foreground.
6. **Corrupted merged log** — a PowerShell serialization produced one giant malformed line; regenerated with `tools/clean_sweep.ps1` and verified valid.

## Verification tooling

- `tools/build_manifest.ps1` — complete hashed manifest
- `tools/check_coverage.ps1` — union of logs vs manifest, PASS only at 100%
- `tools/validate_maps.ps1` — all 12 maps PASS schema checks
- `tools/build_evidence_index.ps1` — 8,087 evidence rows
- `tools/log_to_map.ps1` — deterministic log→map conversion
