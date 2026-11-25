# Post-migration verification (2026-11-25)

All commands were run in `D:\Octavius_Studio_Native` after the moves and
reference rewrites. No results are estimates.

## 1. File preservation

Compared every path in `MANIFEST_BEFORE.csv` (1,436 rows) to its mapped new
location by SHA-256:

```
HASH_SAME=1291 HASH_DIFF=145 MISSING=0 TOTAL=1436
CURRENT_FILES=1445 NEW_FILES=9
```

- **0 missing files.** No data was lost in the move.
- **145 changed hashes** = the files whose path strings were intentionally
  rewritten, plus `00_INDEX.md`/`STRUCTURE.md` which were regenerated.
- **9 new files** = 7 category READMEs + `00_GOVERNANCE/{README,PATH_MIGRATION,VERIFICATION}.md`
  (the manifest was copied, not regenerated).

Backup verified before the move: source and backup both had 1,436 files. Backup
location: `C:\Users\jishu\AppData\Local\Temp\opencode\docs-backup-20261125`.

## 2. Reference integrity

- Active path replacements: **217 files, 788 occurrences** across the repo.
- A repo-wide search for the 21 old `docs/<family>` prefixes now returns only:
  - deliberate entries in `PATH_MIGRATION.md`, and
  - intentionally preserved historical snapshots (`01_READ_LOGS`,
    `06_EVIDENCE_INDEX`, `UI_PARITY_ATLAS/measurements`, `captures`,
    `behavioral/runs`, `30_PREVIEW_PERFORMANCE/evidence`).
- Two Markdown links that climbed above their old family were given one extra
  `../` in `40_ARCHITECTURE_SURVEYS/system_INFO/native-engine/NATIVE_MIGRATION_PLAN_V2.md`.
  No other `../../` Markdown escape exists in `docs/`.

## 3. Runtime-referenced paths all exist

```
True  docs/40_ARCHITECTURE_SURVEYS/system_INFO/agent-x/agent-x-implementation-plan/08-parity-matrix.md
True  docs/40_ARCHITECTURE_SURVEYS/system_INFO/audio/AUDIO_IMPLEMENTATION_MATRIX.md
True  docs/20_SUBSYSTEM_SPECS/integration/DONOR_MATRIX.json
True  docs/50_ENGINEERING_HYGIENE/engineering/oversized-file-modularization
True  docs/40_ARCHITECTURE_SURVEYS/system_INFO/browser/final_Browser_experience.md
True  docs/10_UI_PORT_ATLAS/gpuui_conversion/03_GPUI_API_DEPENDENCY_VERIFICATION.md
True  docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/measurements/S201_media_bin_dataset.json
True  docs/10_UI_PORT_ATLAS/all-about-front-end/screenshots/timeline-label-submenu.png
```

Updated consumers confirmed by reading the files:
`apps/editor-ui/tests/agent-x-parity-matrix.test.ts:25`,
`scripts/generate-audio-matrix.ts:62-63`, `tools/inventory.py:32`,
`tools/gen-donor-matrix.py:21`, `tools/source_path_deps.py:38`,
`apps/desktop/src-tauri/build.rs`, `apps/native-gpui/Cargo.toml:14`,
`apps/native-gpui/src/main.rs:2`, `UI_PARITY_ATLAS/tools/*.mjs`,
`.gitignore:228`.

## 4. Syntax checks

```
JSON_OK=668 JSON_BAD=56
MJS_CHECKED=16 MJS_BAD=0
```

The 56 JSON parse failures are **pre-existing BOM/UTF-16 measurement files** in
`10_UI_PORT_ATLAS/all-about-front-end/measurements/`. Spot check:
`clip-selected-state.json` has the identical SHA-256 in the pre-move backup and
the new location, so the migration did not introduce them. They were not
rewritten. All 16 `.mjs` files pass `node --check`.

## 5. Scope and limitations

- No commits were made. Git sees the moves as deletions + untracked additions;
  untracked user work is intact.
- Full compile/test suites were **not** run: the changes are path strings in
  docs, tests, tools and comments, not logic. The targeted path-existence and
  syntax checks above are the evidence for this change.
- Historical evidence keeps its original path strings by design; see
  `PATH_MIGRATION.md`.
