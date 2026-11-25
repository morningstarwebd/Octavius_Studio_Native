# Methodology — panel-by-panel code adoption

## The rule

> Never adopt a panel from memory. Read the source, capture the dataset, write the typed model,
> wire the commands, prove the guard reddens, superimpose, then register evidence.

Each panel passes five stages in order. A stage is never skipped.

| Stage | Artifact | Gate |
|---|---|---|
| 1 **CHECK** | `04_CHECK_CARDS/Pxx_<panel>_check.json` + source citations | every field filled from actual code/dataset; class assigned |
| 2 **DATASET** | React capture + measurement JSON (UI atlas `captures/react`, `measurements`) plus a GPUI capture for the matching verify state | strings/counts/rects recorded before any source edit |
| 3 **IMPLEMENT** | typed Rust model + renderer + command wiring; files ≤320 lines | `cargo check --manifest-path apps/native-gpui/Cargo.toml` green |
| 4 **VERIFY** | focused test tail + mutation evidence in `verify/Pxx_<panel>_test.txt` | guard RED when broken, GREEN restored; discriminating invariant |
| 5 **SUPERIMPOSE + REGISTER** | `compare_manual.py` blend/diff + `06_PARITY_LEDGER.md` row | rect pair recorded, strings/counts exact, eight-state classification |

## Dataset discipline

1. Serve the deployed export: `python -m http.server 3000 --bind 127.0.0.1 --directory apps/editor-ui/out`.
2. Chromium CDP on `127.0.0.1:9222`. `react_capture.mjs` now opens a **fresh tab** with
   `Network.setCacheDisabled(true)` — a stale tab produced `ERR_CACHE_READ_FAILURE` and a blank
   error page on 2026-11-24; cross-verified with `tools/_probe_nav.mjs`.
3. `node docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/tools/react_capture.mjs <scenario> <outName> 1600 900` injects the
   realistic `acs_project_v1` fixture, reloads, runs the action, writes PNG + JSON.
4. Capture GPUI with `verify/capture-native.ps1 -Exe D:\octavius-tauri-target\debug\octavius-gpui.exe
   -Width 1600 -Height 900 -Out … -Scenario <state>`. One verify state per run (no env leakage).
5. Superimpose by logical surface with `compare_manual.py` (manual rect pair). Crop parity is
   triage; ≤1 px geometry is proven from measured rects, not from the pixel metric.

## Verification discipline (non-negotiable)

- Suspiciously clean numbers are root-caused, never explained away.
- Every guard gets mutation-checked; a guard that stays green when broken is rebuilt.
- Every test asserts a discriminating invariant; vacuous passes are defects.
- Never claim green without the verbatim test tail. Killed/incomplete runs report "no result".
- Tiered checks: `cargo check` per edit → focused test → affected crate → workspace only at gate.

## Eight states (report exactly these)

`Implemented · Unit-tested · Contract-tested · Integration-tested · E2E-tested ·
Independently audited · Deferred · Not implemented`

## Global acceptance gate for this work stream

- Every non-Deferred panel has CHECK + DATASET + IMPLEMENT + VERIFY + REGISTER artifacts.
- All typed models have mutation-checked guards; zero vacuous guards.
- Exact user-visible strings, counts, z-order, defaults, and command payloads match the source.
- Recorded rect pairs are ≤1 px at both 1600×900 and 1536×864 where the capture client allows;
  otherwise the offset is recorded explicitly and crop parity is labelled indicative.
- No "Implemented" claim without a production call path from a GPUI handler to the engine.
- Independent audit written before declaring a panel adopted.
