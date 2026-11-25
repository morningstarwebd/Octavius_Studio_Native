# P01 — Independent audit

## Verdict: PASS (with documented limitations)

Source-inspected; no files modified by the auditor.

- Real write path: row click → `media_bin.rs:98-197` → `panels.rs:623-629` → typed `DropIntent`
  (`panels.rs:270-284`) → `bridge.drop_media` (`panels.rs:285`) → `commit_external_drop`
  (`bridge.rs:92-96`) → batched `add_track`/`add_clip` (`drop.rs:459-500`) → reducer.
- Not a hand-built `AddClip`; missing asset id returns early and `DropOutcome` failure is rendered
  (`panels.rs:259-291,604-615`). Engine fails closed on invalid ranges (`drop.rs:396-405`).
- Guards discriminating: `verify/P01_media_bin_test.txt:5-32` separator mutation RED(EXIT 101)/GREEN(5/5);
  blob exclusion and group order pinned in `media_bin_model.rs`.
- Geometry/strings match the check card; status claim matches source.

## Disclosed limitations

`AssetRowDto` carries no fps, so `panels.rs:280` sends `fps: 0.0` and the engine falls back to 30 fps
instead of the asset's real rate. `media_panel.rs` is 409 lines (pre-existing, untouched). No forced
decline test for the drop path.
