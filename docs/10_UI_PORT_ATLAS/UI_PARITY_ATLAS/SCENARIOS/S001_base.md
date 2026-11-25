# S001 — Base edited project (the reference frame)

**React evidence:** `../captures/react/S001_base.png`
**GPUI evidence:** `../captures/gpui/G000_base_1600x900.png`, `G000_base_1536x864.png`
**Measurement:** `../measurements/S001_base.json`
**Superimpositions:** `../measurements/{source_content,program_content,transitions_list,navbar,media_panel,timeline_header}_compare.json`

## Setup (reproducible)

The harness injects a realistic project into `localStorage['acs_project_v1']` and reloads:
3 tracks (V1 video, A1 audio, T1 text), 5 clips (2 video with 3/0 applied effects, 1 audio,
1 text, 1 caption with 7 timed words), 3 media assets, 3 markers, playhead at 2500 ms, clip 1
selected. The injection satisfies the storage quirks (non-`blob:` `details.src`,
`mediaAssets` array, `text://` token, `caption://` for the caption clip).

## What the frame proves

- The three-column layout and its exact rects (from the DOM measurement): left sidebar
  `(0,56,396×844)`, centre `(404,56,871.2×844)`, right sidebar `(1283.2,56,316.8×844)`.
  Horizontal seams are 8 px; the 16 px vertical seams are preserved as a quirk.
- The default tab bar selection: Transitions `(1022.2,59,81×29)` and Effect Controls
  `(1287.2,59,89.1×29)` are selected; the other five tabs are unselected.
- A selected video clip renders its applied effects (Lumetri Color with Basic Correction,
  Gaussian Blur, Crop) in the Effect Controls panel — proof that the data-binding path works in
  React and is the target for GPUI WP-1/WP-8.
- Whole-viewport control counts at this state: **227 buttons, 53 inputs, 7 role=tabs**.

## Geometry vs GPUI

The GPUI capture is the window client area (1539×844 at the "1600×900" setting), so the panel
proportions differ: GPUI source panel ≈470 px wide vs React 396 px. This is recorded as a
`Near`/geometry-drift finding, not hidden by the indicative pixel metric. See registry 06 §3–4.

## Honest limitations

No real media: thumbnails, waveforms and preview frames are absent (native ingest excluded).
The Program Monitor shows the native-unavailable message in React and a different preview surface
in GPUI; that delta is the known native-only gap, not a theme error.
