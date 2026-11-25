# S006 — Subtitle ▸ Animations gallery

**React evidence:** `../captures/react/S006_subtitle_animations.png`
**Measurement:** `../measurements/S006_subtitle_animations.json`
**Source:** `research/02_SUBTITLES.md`; `subtitle.json`; `ui/subtitle_catalog.rs` (GPUI counterpart)

## Setup

A caption clip (`type: 'caption'`, `details.src: 'caption://demo'`, 7 timed words) is selected,
then the Subtitle tab `(1449.5,59,73.2×29)` and the Animations sub-tab `(y=103,h=36)` are opened.
Without a selected caption clip the panel shows only `Select a caption clip to edit subtitles` —
this is why the harness injects one.

## Exact observed content

Cards are stacked vertically with a preview tile and a two-line caption:

| Card | Preview label | Type line |
|---|---|---|
| None (selected, violet border) | `None` | `No Animation` |
| Slide Up | `Your  Text  Here` | `Slide` |
| Slide Down | `Your  Text  Here` | `Slide` |
| Slide Left | `Your  Text  Here` | `Slide` |
| Slide Right | `Your  Text  Here` | `Slide` |
| (further cards: Pop Up, Pop Down, Zoom In, Zoom Out, Typewriter, Spin, Flip, Rotation) | `Your  Text  Here` | `Pop` / `Zoom` / etc. |

Total: exactly **12 typed cards**. The selected card carries a violet border (`#A78BFA`) and a
dimmer body; each card has a chevron control at its right edge.

## GPUI gap

`ui/subtitle_catalog.rs` must expose these as a typed enum, not loose strings, with exact preview
labels, type lines, card geometry and the selected-state border. Baseline parity for this surface
was ~10% (static placeholder). Status in registry 06 row R15: needs typed catalogue (WP-2).
