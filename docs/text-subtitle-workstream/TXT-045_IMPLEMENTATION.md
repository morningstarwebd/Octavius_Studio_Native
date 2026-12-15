# TXT-045 — Undo/redo correction (verification; no app defect found)

Baseline `ff5158d91219` (ledger 363); freeze identity `44fdbaf24148`.

## Finding: D039-03 was a probe artifact

Engine-level tests (`tests/txt045-redo.test.ts`, red-first written):
size/text/fill undo→redo round-trips exact, redo cleared on new
edit, boundaries safe, shortcut combos normalize
(`mod+shift+z`, `mod+y`) — **21/21 pass** with
`engine-store` + `history-depth-contract` suites. No implementation
change was required or made.

Browser proof on the current production build (BUILD_ID
`w7C3ZXagyAJvhrJNfz5xE`, via exposed `__engineStore` + CDP keys):
initial `canUndo=true` → Ctrl+Z (`canRedo=true`) →
**Ctrl+Shift+Z (CDP modifiers 2+8=10) → redo applied**
(`canUndo=true, canRedo=false`) → Ctrl+Z → **Ctrl+Y → redo applied**.
TXT-039 used modifiers=6 (Ctrl+Meta), producing combo `mod+z`
(undo again on empty past = no-op) — the app behaved correctly;
the harness did not. D039-03 is reclassified from FAIL to
probe-artifact; regression protection now exists at engine level.

## Environment note (not TXT-045 scope)

Panel tab clicks (Subtitle tab) do not switch panels in the current
shared-tree build (hit-testing correct, programmatic `.click()` also
ineffective) following the concurrent session's 21:09 layout edits
(`editor-areas.tsx`, `sidebar-panels.tsx`). Dock panel-drive browser
checks were therefore performed at store/shortcut level this slice;
panel-click qualification belongs to whoever owns that in-flight
layout work. Recorded here so the limitation is visible, not hidden.

## Evidence

- `tests/txt045-redo.test.ts` (5 tests) + engine-store/history-depth
  suites: 21/21 pass. `tsc` not required (test-only slice; verified
  via tsx execution).
- `evidence/TXT-045-browser-check.json` (canUndo/canRedo transitions),
  `TXT-045-redo-store.png`.
- Golden untouched (no source changes at all in this slice).
