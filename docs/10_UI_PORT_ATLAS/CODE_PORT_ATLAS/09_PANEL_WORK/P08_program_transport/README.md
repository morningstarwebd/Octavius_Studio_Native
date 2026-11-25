# P08 — Program monitor transport (work index)

## 1. Read

`scene/preview-transport.tsx:73-357` (seek pointer handling, frame-snapped step, volume targets,
timecode); `engine/selectors/part_01.ts:179-214,388-407,458-468` (audible targets, duration, fps,
natural end); `commands.rs:762-768` (`set_volume`, 0–200 percent).

## 2. Dataset (before implementation)

Check card `../04_CHECK_CARDS/P08_program_transport_check.json`. Existing captures
`UI_PARITY_ATLAS/captures/react/S001_base.png` + `captures/gpui/G000_base_1600x900.png`;
`measurements/program_content_compare.json` recorded before code.

## 3. Implemented

- New `ui/program_transport_model.rs` (222) — typed duration/fps resolution, frame-snapped step,
  `selectAudibleVolumeTargets` with extracted-audio companion redirection, volume clamp/wrap.
- `transport.rs` (275) — click-to-seek on the progress track, frame stepping from project fps,
  engine-derived clip volume/mute broadcast through `set_volume`, engine-derived total duration.
- `ui/mod.rs` registered the new module. No master-fader writes on this path.

## 4. Verified

`../verify/P08_program_transport_test.txt` — four mutations RED→GREEN (frame-snap guard rebuilt
after a vacuous GREEN). Final suite `140 passed; 0 failed`; `Finished dev profile ... in 40.23s`.

## 5. Compared

`UI_PARITY_ATLAS/measurements/p08_program_transport_compare.json` — MAE 17.513, 93.13% indicative.
Logic-only; no render geometry changed.

## 6. Independent audit

`INDEPENDENT_AUDIT.md`.

## 7. Deferred / limitations

Display-mode/guides/quality/scale controls keep their stub entry points. Native transport driver,
native audio-sink seek and real preview frames remain Deferred. The 120px progress fill is the
pre-P08 approximation; click mapping uses that span because GPUI 0.2.2 has no relative-width
readback inside a click handler. Timecode stays `MM:SS` (pre-existing golden-era `fmtTime`) rather
than React's full `HH:MM:SS:FF`.
