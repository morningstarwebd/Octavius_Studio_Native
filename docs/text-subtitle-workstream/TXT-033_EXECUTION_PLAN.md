# TXT-033 — Execution plan (recommended order, separate authorisations)

Each step needs its own explicit authorisation. Investigation (I),
decision (D), implementation (Impl), qualification (Q) labelled.
No step below is started by TXT-033.

## Phase 0 — Decisions (zero code, do first)

| # | Action | Type | Unblocks |
|---|---|---|---|
| 0.1 | Rule: is the browser (non-Tauri) build a supported runtime for monitor text? | D | B2 classification (FAIL vs by-design close) |
| 0.2 | Confirm: dock static base-colour preview is intended (N2) | D | N2 closure |
| 0.3 | Authorise environment prerequisite: install libclang/LLVM (or restore whisper build cache) on the qualification machine | D (env) | N3 → GUI |

## Phase 1 — Cheap qualifications (no decisions needed)

| # | Action | Type | Closes |
|---|---|---|---|
| 1.1 | B1 drive: CDP with aria-label `"Font size"` + Fill popover flow; storage + dock read-back after reload | Q | B1 browser-runtime |
| 1.2 | Adopt artifact-preservation protocol: copy `.next`+`out/`+BUILD_ID snapshot before any future rebuild (record in slice baseline step) | process | PERF future baselines |
| 1.3 | Promote perf probe (`cdp_txt032e_perf.mjs`, currently Temp) into `tools/` under its own slice if app-level benchmarking is ever scheduled | I→Q prep | PERF reproducibility |

## Phase 2 — GUI qualification (after Phase 0.3)

| # | Action | Type | Closes |
|---|---|---|---|
| 2.1 | Build shell (debug, jobs=1) from frozen source; record binary identity; rebuild frontend (`pnpm build:tauri`) at session time (N4 process) | Q prep | N3/N4 |
| 2.2 | Launch; WebView2 CDP attach; run TXT-029/032D probe suite against native webview (migration load, dock computed, layered copies, B1 controls, persistence across app restart) | Q | GUI runtime (except monitor pixels) |
| 2.3 | Monitor surface capture at timestamps (window screenshot/PrintWindow; CDP screenshot of webview surface) vs TXT-031 export frames | Q | GUI monitor (B2-shipping) |

## Phase 3 — Only if Phase 0.1 = "browser supported"

| # | Action | Type | Notes |
|---|---|---|---|
| 3.1 | Browser timed-surface investigation: TS compositor options (DOM overlay following dock resolution vs canvas) — investigation slice first | I | Major surface; do not jump to implementation |
| 3.2 | Implementation + parity qualification vs native/export frames | Impl+Q | Separate authorisations per step |

## Explicitly not recommended

- **Forensic perf reconstruction** (inverse-diff scratch copy of
  pre-032D tree): fragile, expensive, low value — component-level
  evidence already bounds the cost. Revisit only if an app-level
  number becomes a release gate.
- **Card-specific visual work**: accept PARTIAL-by-design (tile scale);
  dock-scale evidence covers the same code paths.
- **Any TXT-032B/D reopening**: both accepted; remaining items are
  surfaces/decisions the stroke lifecycle never owned.

## Suggested slice sequence (each separately authorised)

1. `TXT-034` B1 drive + N2 confirmation record (qualification, tiny)
2. `TXT-035` Environment prerequisite (libclang) — may be ops-only, no slice needed if authorised as env change
3. `TXT-036` Tauri GUI qualification (after 035)
4. `TXT-037+` B2 compositor investigation — only if 0.1 says browser-supported

## Product decisions (post-TXT-033, APPROVED 2026-12-14)

Approved by the user at baseline `c42b18b64508` (verify-build-id PASS,
158 files, BUILD_ID `6gawhnCjFjQtu2SaTzQio`, ledger 281 before this record):

- **D1 — Browser deployment support: APPROVED YES.** Browser remains a
  supported configuration; B2 remains an architectural gap requiring
  separate investigation (TXT-036, only after its own authorisation);
  no compositor implementation authorised by this decision.
- **D2 — Native timed-colour semantics: APPROVED CONFIRM.** Existing
  intentional semantics stand (Rust timed evaluator = port of TS timed
  evaluator; dock static editor surface). No source changes authorised.
- **D3 — Native build environment: APPROVED AUTHORISE** environment
  provisioning for libclang + VS build prerequisites. No Whisper feature
  changes, source bypasses, or unrelated build modifications authorised.

Next slice prepared (requires its own explicit go-ahead before execution):
TXT-034 B1 control qualification (corrected control discovery + actual
browser interaction), then TXT-035 Tauri env/GUI, TXT-036 B2 investigation
only if D1=YES (now approved, still separately authorised), TXT-037 cards
visual, TXT-038 performance protocol. TXT-032 accepted lifecycle untouched.

## TXT-034 prepared scope (prepared, NOT started)

**Objective:** B1 browser-runtime qualification of font-size and fill
controls using corrected control discovery and actual browser interaction.
No product source changes expected; this is hypothesis: driven controls
work end-to-end (TXT-033 §B1 source trace), contradicted only by runtime
evidence gathered in this slice.

**Corrected discovery (from TXT-033 audit):**
- Size: icon-only Minus/Plus buttons (`text-section.tsx:446-490`) — do
  not search for text `+`; drive the `NumericField` aria-label
  `"Font size"` (`text-section.tsx:458-467`) or the icon buttons.
- Fill: hex input exists only inside the opened ColorRow popover
  (`colors-section.tsx:168-177`) — open the Fill popover first, verify
  caption-clip selection in the dock before and after each edit.

**Required read-back:** persisted `fontSize`/`color` in storage after
reload; dock computed font-size/colour change; before/after screenshots;
probe log JSON under `evidence/txt034-*/`.

**Gates:** storage + dock read-back match driven values after reload.
If the corrected drive still fails, escalate to an interaction-defect
investigation in a new authorisation — do not patch controls inside
TXT-034. Preserve `.next`/`out/`+BUILD_ID snapshot before any rebuild
(Phase 1.2 protocol). TXT-032A–E code and golden expectations untouched.

**Entry conditions:** explicit TXT-034 go-ahead; baseline identity
re-verified at slice start; contract entry created at slice start only.

## Stop conditions

- If libclang install is impossible/unavailable in the sanctioned
  environment, GUI stays NOT TESTED — do not work around by editing
  build configuration (forbidden without explicit authorisation).
- If B1 drive still fails with aria-label/popover-corrected harness,
  escalate from harness-gap to interaction-defect investigation
  (new evidence, new slice).
