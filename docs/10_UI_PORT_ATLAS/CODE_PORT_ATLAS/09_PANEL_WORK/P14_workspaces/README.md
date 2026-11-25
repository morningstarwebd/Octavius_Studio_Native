# P14 — Color / Audio / Agenting workspaces (work index)

## 1. Read

`navbar.tsx` workspace pills; `commands.rs:1090-1114` (`set_workspace` -> `SET_LAYOUT`);
`navbar.rs` (`WORKSPACE_PILLS`, `set_workspace_to`); `shell.rs:1426-1694,2093-2098`.

## 2. Dataset (before implementation)

Existing measurements `R15_cards_compare.json`, `R16_cards_compare.json`,
`S016_lumetri_panel.json`; no pixel change is claimed for this logic-only adoption.

## 3. Implemented

- New `ui/workspace_model.rs` (49) types the four React workspace names and the exact
  `{workspace: name}` `SET_LAYOUT` patch.
- `navbar.rs` (320) now dispatches `set_workspace(name)` through `EngineBridge` when a pill is
  clicked, keeping the local `SharedString` only as the immediate render latch.

## 4. Verified

`../verify/P14_workspaces_test.txt` — two mutations RED/GREEN (one GREEN re-run pending a concurrent
agent's transient compile break); full suite observed at `161 passed; 0 failed`.

## 5. Compared

`UI_PARITY_ATLAS/measurements/p14_workspaces_compare.json` — logic-only; pill and body geometry
unchanged. Indicative only.

## 6. Independent audit

`INDEPENDENT_AUDIT.md`.

## 7. Deferred / limitations

Color grading wheels/curves/HDR/warper, audio waveform/console/mixer, Agent X chat and all
workspace body interactions remain Deferred by user scope. No fake controls are claimed.
