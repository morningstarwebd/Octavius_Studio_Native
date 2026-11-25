# P16 — End-to-end wiring audit + sign-off

## 1. Method

Read-only independent audit of actual native source against `09_AUTONOMOUS_IMPLEMENTATION_PROMPT.md`
§6–§9, the parity ledger, progress state and all panel READMEs. No docs were treated as proof.

## 2. Production call paths verified

Real handler → `EngineBridge` → engine Store paths exist for **12/15 panels**:
P01 media bin (`panels.rs:285`), P02 timeline (`timeline_view.rs:108`), P03 effect controls
(`panels.rs:227`), P04 text (`text_tab_editable.rs:312`), P05 subtitle (`subtitle_editable.rs:143`),
P06 transitions (`transition_apply.rs:51`), P07 source (`source_monitor.rs:97`), P08 transport
(`transport.rs:54`), P09 shortcuts (`shell.rs:2084`), P10 context menus
(`context_menu_actions.rs:160`), P11 keyframes (`keyframes_actions.rs:272`), P14 workspaces
(`navbar.rs:75-77`).

Static/Deferred by user scope: P12 scopes, P13 recording bodies, P15 motion chrome.

## 3. Command coverage

Of 112 `EditorCommand` variants, 67 are not dispatched in native: 49 are explicitly Deferred by
prompt §5 (track modals, drag/trim, workspace bodies, crop/export, folder/import/fonts/guides,
masks/effect copy, master fader). **18 are real gaps**: `ApplyEffect`, `CloneClipToNewLane`,
`UnmergeClip`, `SetTrackEffects`, `SetPlaybackRate`, `SetScroll`, `SetCanvas`, `SetFps`,
`SetViewTimeline`, `AddMarker`/`RemoveMarker`/`UpdateMarker`/`MoveMarker`/`ClearMarkers`,
`ApplySegmentCache`, `InvalidateSegmentCache`, `ShapeAdd`.

## 4. §8 acceptance gates still open

- ≤1 px geometry at both viewports — no proof; GPUI client capture is 1539×844 for 1600×900.
- R05 export crop — 89.21% (<90) in `R05_export_compare.json:19`.
- Label submenu z=110 — structural constant + paint-order emulation; no re-measure capture.
- No-selection/no-decline notices — open for P02 click and P10 unsupported rows.
- Dual-bag behavioural logs — only the schema exists; no bag A/B artifacts.
- GPUI click-driver E2E — no driver in tree.
- Context menus 100% — all 46 rows mapped and audited PASS, but menus open only from verify state;
  no right-click handler exists in the GPUI shell.

## 5. Git / limits

HEAD `b4de35c38` unchanged; 113 uncommitted paths; no push. All touched files ≤320 total lines
after trimming `PANEL_48_menu_patch.rs` to 319, except grandfathered `shell.rs`, `panels.rs` and
`timeline_view.rs`.

## 6. Sign-off

**Not sign-off ready.** Production paths and unit/contract/mutation evidence are strong, but the
seven gate items above remain open and 18 real command gaps remain unwired. See
`INDEPENDENT_AUDIT.md` for the full auditor report.
