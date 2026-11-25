# P07 — Source monitor (work index)

## 1. Read

`source-control-panel.tsx:39,121-126,600-918`; `lib/format/time.ts:39-49`
(`formatFrameTimecode`); `upload-store.ts` (`placeMediaDrop`); Rust
`timeline_ops/drop.rs:95-163,395` (`DropIntent`, `DropOutcome`,
`commit_external_drop`), `model.rs:517-571,949-995` (`UiState` marks, `Project`).

## 2. Dataset (before implementation)

Check card `../04_CHECK_CARDS/P07_source_monitor_check.json`. Existing captures
`UI_PARITY_ATLAS/captures/react/S001_base.png` and
`UI_PARITY_ATLAS/captures/gpui/G000_base_1600x900.png`; React source-monitor rect
`[0,56,396,486.2]` (`UI_PARITY_ATLAS/measurements/R07_check.json`), content pair
`[8,82,390,340]` vs `[28,110,470,380]`.

## 3. Implemented

- New `ui/source_monitor_model.rs` — typed `SourceMonitorDto`, React-exact empty strings,
  `format_frame_timecode` (`Math.max(1, round(fps))`), frame-derived timecodes/counter,
  React `insertToTimeline` guards, typed `DropIntent` with `drop_time_ms`/`target_track_id` = None,
  engine-decline notice. Native binding: one selected engine clip with non-blob `details.src`.
- New `ui/source_monitor.rs` — `render_source_panel` (restores the pre-P07 empty-state chrome
  byte-for-byte) and `apply_source_action` (mark in/out, frame stepping, play, insert, mute).
- `ui/panels.rs` — state fields and delegated `source()`; `ui/mod.rs` — module registration.
- 133 unit tests including an engine-level `commit_external_drop` contract test; `cargo check` green.

## 4. Verified

`../verify/P07_source_monitor_test.txt` — nine mutations: timecode rollover, source-out guard,
blob-source guard, video-only guard, audio-kind mapping, refined video-only guard, full source
duration, audio type gate, source-relative frames — all RED→GREEN. Final suite `133 passed; 0 failed`.

## 5. Compared

`UI_PARITY_ATLAS/measurements/p07_source_monitor_compare.json` — MAE 1.459, indicative
99.43%, Δcolour 0.49. Logic-only for the empty state: no render geometry changed.
Indicative triage only; not a ≤1 px geometry proof.

## 6. Independent audit

`INDEPENDENT_AUDIT.md`.

## 7. Deferred / limitations

No GPUI click-driver E2E. Real WAV/WebM extraction (`extractAudioOnly`/`extractVideoOnly`) remains
Deferred; audio/video buttons insert the existing asset type rather than performing extraction.
Full-source insert via pointer drag is unavailable in GPUI 0.2.2; the typed `InsertKind::Full`
path exists in the model but is not rendered. Selected-clip binding is a documented native-only
mapping because React's source is drop-local.
