# 14. Visual parity progress (Phase 1/3 static chrome)

Date: 2026-11-23. No commit made (explicit user instruction).

## Scope

Brought the GPUI shell from "structurally faithful placeholders" to a close
static match of `verify/n1-react-golden.png`. This round changed presentation
only — the engine bridge, transport commands and video surface remain as they
were. No product behaviour was faked.

## What changed

### `src/ui/panels.rs` — full panel chrome rewrite

- **Source monitor**: header, near-black stage with film placeholder,
  `00:00:00:00` timecode, rounded scrub track with playhead, `0 / Frame 0 / 0`
  labels, and the `[ ◀ ▶ ▶| ] | ♪ ▣ | ◖` transport row with separators.
- **Preview**: exact `Preview` label, centred dashed 9:16 upload box with the
  purple `+` square, `Click to upload`, `Import media from the Media panel`.
- **Transition**: `Transition / Keyframes / Curve` tabs, search field,
  `Apply at  Auto Start End Between`, DISSOLVE rows with right-aligned
  durations, four collapsed FILM IMPACT groups with counts, and the
  `Click to apply at clip end` footer.
- **Effect Controls**: `Effect Controls / Text / Subtitle` tabs, three-slider
  glyph, `Effect Controls Panel`, and `Here you can edit or control the effects.`
- **Media**: `Media / Effects` tabs, search + Import + view toggles, empty
  import hint, `Click to import`, and the pill `+ Create New` footer.
- **New `media_toolbar()`**: the eight-button icon strip above the timeline.

### `src/transport.rs` — engine-backed transport restyled

Keeps the authoritative `EngineBridge` play/playhead commands, but now renders
the golden-era Program Monitor strip: seek progress track, step/play/step,
volume icon + slider, `MM:SS / MM:SS` readout, grid glyph and `100%` pill.
Added a pure `short_time()` unit test.

### `src/timeline_view.rs` — full timeline chrome

- Header toolbar with Clear / Delete / Split / Clone / **Auto Caption**
  (primary), transport chevrons, in/out marks, `00:00 | 00:10 | F: 0` and a
  zoom slider — all still reading playhead from the Store.
- Secondary snap/marker row.
- 44px vertical tool rail (select / track / ripple / razor / pen / rectangle /
  hand / text) with separators.
- Ruler rebuilt as 10-second groups so labels never wrap into neighbours.
  `ruler_label()` and `MM:SS` formatting are pure and tested.
- Track rows from the Store projection with V1/A1 label, eye / lock / mute
  glyphs and a Store-driven playhead line.

### `src/ui/navbar.rs`

Workspace pill now shows the pencil glyph (`✎ Edit`) as in the golden.

### `src/design_tokens.rs`

Added the exact CSS tokens the new chrome needs: `STAGE_HEX 0x0A0A0D`,
`PANEL_MUTED_HEX 0x141419`, `MUTED_DIM_HEX 0x6E6E79`, with assertions.

## Defects found and fixed in capture

1. Transition durations rendered flush against names (`Dissolve0s`) because
   `justify_between` did not distribute as expected — replaced with an explicit
   `flex_1` spacer.
2. Ruler labels wrapped (`00:`, `00:1`) because a 1-second cell was narrower
   than its label — rebuilt as 10-second groups.
3. Ruler label column was being compressed by flex shrink — added
   `flex_shrink_0()` to the label column and tick groups.
4. Ruler scale calibrated so `00:00 … 01:00` is visible in the captured
   client (`PX_PER_SECOND = 8.0` at this DPI).

## Verification

```
cargo test --manifest-path apps/native-gpui/Cargo.toml
  → 25 passed; 0 failed

cargo build --manifest-path apps/native-gpui/Cargo.toml
  → BUILD_EXIT=0
```

Captures: `verify/gpui-phase3-parity.png` (first pass),
`verify/gpui-phase3-parity2.png`, `verify/gpui-phase3-parity3.png`,
`verify/gpui-phase3-parity4.png` (final). The final capture matches the golden
panel-for-panel in structure, order, colour and typography.

## Eight states

- Implemented: static panel chrome, transport restyle, timeline chrome, tokens.
- Unit-tested: 25/25.
- Contract-tested: timecode / ruler / token tests pass.
- Integration-tested: not implemented (no frame source, no interaction E2E).
- E2E-tested: not implemented.
- Independently audited: not implemented.
- Deferred: real engine frame source, Fill compose pass, drag/trim/snap,
  waveform, scopes, clip rendering, audio mixer, color workspace.
- Not implemented: Phases 4–6.

## Honest limitation

This is static visual parity, not pixel-perfect identity and not behavioural
parity. Icons are Unicode glyphs standing in for the React icon font; gradients
are approximated with solid tokens; the captured client is 1231x675 logical
at DPI 1.25, so proportions differ slightly from the 1600x900 golden. No
claim of full parity is made.
