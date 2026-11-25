# Phase 3 — React-source-grounded alignment

This pass replaced guessed geometry, invented panels and arbitrary placements
with values read from the React/TypeScript editor source. The complete measured
reference is `17_REACT_LAYOUT_GROUND_TRUTH.md`. **All changes remain uncommitted.**

## Important finding: the golden screenshot is stale

`verify/n1-react-golden.png` was captured from an older React build. The current
source disagrees with it on several visible strings and dimensions:

| Golden capture | Current React source |
|---|---|
| "Download" button | "Export" button |
| single cycling "Edit" pill | four pills Edit / Agenting / Color / Audio |
| "Preview" label | "Program Monitor" at left 12px / top 8px |
| "Drop media here" | "Select a media asset to open in Source" |
| timecode `00:00:00:00` + `Frame 0 / 0` | `--:--:--:--` + `Frame -- / --` |
| "Import videos, images, and audio…" / "Click to import" | "Import media to get started" / "Import media" |
| "Transition" tab | "Transitions" tab |
| 3 Effect Controls tabs + "Effect Controls Panel" | 4 tabs + "Select a clip to see properties" |
| ruler `00:00`, `00:10` | ruler `00:00:00:00`, `00:00:10:00` |

Per the directive to read the React frontend properly and keep the product as
it actually is, this alignment pass follows **the current source**, not the
stale screenshot. Pixel comparison against the golden remains structurally
useful for panel geometry but is not authoritative for text.

## What changed (all sourced from `17_REACT_LAYOUT_GROUND_TRUTH.md`)

- `geometry.rs`: added `LAYOUT_TOP_PAD` 8, `PANEL_GAP` 8 (React handle `w-2`),
  `TIMELINE_HEADER_HEIGHT` 50, `TIMELINE_QUICK_BAR_HEIGHT` 24, `PX_PER_SECOND`
  10 (default zoom 0.1), playhead 14/12/10, expansion 800/1440×700, keyframe
  strip 176/210/150/320/30/26/22/5, Video Scopes 600×500 at (80,80).
- `design_tokens.rs`: added exact literals `#9A9AA3`, `#1B1B22`, `#0D0E0F`,
  `#0B0C0C`, `#B9B9C4`, `#111214`, `#1B1430`.
- `shell.rs`: panel gaps 2px→8px, `pt-2` top padding, video-surface placement
  updated; double-click expansion now uses the centred React rect with a
  `bg-black/40` scrim and a top-right close button instead of filling the
  workspace; Keyframe Editor strip rebuilt to 210px with 176px gutter, 30px
  header, 22px ruler and 26px lanes; Video Scopes moved to the shell root as a
  viewport-fixed 600×500 window; media toolbar rebuilt with the exact 10-tool
  order and the React Keyframes toggle; Agent X dock added.
- `navbar.rs`: "Export" button, four workspace pills, Window menu checkmarks on
  the right with the exact React labels (including Keyframe Panel, Video Scopes,
  Rotoscope Panel, Browser).
- `panels.rs`: "Program Monitor" label positioned absolutely at (12,8);
  "Transitions" tab; 4th Effect Controls tab; React empty-state strings for
  Source, Media and Effect Controls; 10-button icon strip styling.
- `timeline_view.rs`: `HH:MM:SS:FF` timecode everywhere; 50px header; 24px quick
  bar with snap+marker only; tool-rail separators before indices 4 and 6;
  playhead rebuilt as a 14px root with 1px line + 12×10 triangle; tool toggles
  moved out of the timeline.

## Verification

- `cargo test --manifest-path apps/native-gpui/Cargo.toml` → **31 passed; 0 failed**.
- `cargo build --manifest-path apps/native-gpui/Cargo.toml` → `BUILD_EXIT=0`.
- Captures: `verify/gpui-final-source.png`, `verify/gpui-final-expand-timeline.png`,
  `verify/gpui-final-keyframes.png`, `verify/gpui-final-both2.png`.

## Still not faithful (tracked, not faked)

- Real clip lanes, waveforms, transitions, drag/trim/snap, scroll sync anchors,
  effect controls property rows, scopes rendering, and the Color/Audio/Agenting
  workspaces are not implemented. Toggles that have no backing model yet are
  present as chrome only and are labelled as such in code comments.
- Unicode glyphs stand in for Lucide icons (GPUI 0.2.2 has no icon font in this
  port). Geometry and ordering are exact; glyph shapes are not.
- The stall in the native video surface following parent move/resize and the
  deferred Fill compose pass are unchanged from `15_FRAME_PIPELINE_FINDINGS.md`.
