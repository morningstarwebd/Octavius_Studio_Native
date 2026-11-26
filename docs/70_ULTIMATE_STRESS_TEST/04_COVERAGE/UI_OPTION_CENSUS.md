# UI option census — exhaustive checklist

Fill `Count` from the **live UI** during P5; never guess. Fill `Result` with
`Pass|Fail|Blocked|N-A` and `Evidence` with a step record path. A blank cell means the run is incomplete.

## A. Timeline header & transport

| Option | Count live | Result | Evidence |
|---|---|---|---|
| Clear timeline | 1 | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P04-E-tools-edits.json |
| Delete selected clip (Del) | 1 | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P04-E-tools-edits.json |
| Split at Playhead (S) | 1 | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P04-E-tools-edits.json |
| Duplicate selected clip | 1 | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P04-E-tools-edits.json |
| Generate Captions | 1 | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P05-K-subtitles.json |
| Previous/Next Frame | 2 | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P04-E-tools-edits.json |
| Play/Pause (Space) | 1 | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P04-E-tools-edits.json |
| Mark In (I) / Mark Out (O) / clear | 3 | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P04-F-inout-zoom.json |
| Zoom Out / Zoom In / Fit / zoom input | 4 | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P04-F-inout-zoom.json |
| Snap Enabled/Disabled | 2 | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P04-F-inout-zoom.json |
| Timecode display `.studio-timecode` | 1 | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P04-A-fixture-inject.json |

## B. Tools

| Tool | Shortcut | Result | Evidence |
|---|---|---|---|
| Selection Tool | V | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P04-E-tools-edits.json |
| Razor Tool | C | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P04-E-tools-edits.json |
| Ripple Edit Tool | B | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P04-E-tools-edits.json |
| Track Select Forward | A | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P04-E-tools-edits.json |
| Slip Tool | Y | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P04-E-tools-edits.json |
| Pen Tool | P | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P04-E-tools-edits.json |
| Rectangle Tool | R | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P04-E-tools-edits.json |
| Hand Tool | H | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P04-E-tools-edits.json |
| Text Tool | T | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P04-E-tools-edits.json |

## C. Clip context menu (28 rows from source)

Cut · Copy · Paste · Paste Attributes… · Remove Attributes… · Clear · Ripple Delete ·
Render Previews In-to-Out · Auto Cut Silence · Rotoscope Subject… · Enable · Link ·
Group · Ungroup · Select Track Clips · Add Track… · Synchronize · Merge Clips… ·
Unmerge · Nest… · Make Subsequence · Label (Aqua…Yellow, None) · Speed/Duration… ·
Scale to Frame Size · Fit to Frame · Fill Frame · Adjustment Layer · Rename…
Disabled rows must be recorded as `N-A` with reason, not ignored.

## D. Markers

Add Marker (M) · Clear Selected Marker (Alt+M) · Clear All Markers · Go To Next (Shift+M) ·
Go To Previous (Ctrl+Shift+M) · Edit Marker dialog (label, notes, 10 colours, Delete/Cancel/Save).

## E. Tracks

Add Track modal: video/audio/submix/text/subtitle; audio types Stereo/5.1/Adaptive/Mono;
Amount, Placement (At End / After <name>); delete track modal.

## F. Effects browser

| Feature | Live Count | Result | Evidence |
|---|---|---|---|
| Video effects (live catalog) | 23 | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P05-A-video-effects.json |
| Audio effects (rack dispatch) | 4 | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P05-B-audio-effects.json |
| Peak effect instances | 111 | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P05-C-peak-effects.json |
| Bypass / Enable / Remove All | 3 | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P05-D-bypass-enable-remove.json |
| Custom parameter drags & effect masks | 10 | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P05-E-param-drags.json |

## G. Transitions detail

| Feature | Live Count | Result | Evidence |
|---|---|---|---|
| Transitions in catalog | 216 | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P05-F-transitions.json |
| Cuts with applied transitions | 5 | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P05-F-transitions.json |
| Detail controls (alignment, duration, easing) | 4 | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P05-F-transitions.json |

## H. Keyframes / curves

| Feature | Live Count | Result | Evidence |
|---|---|---|---|
| Keyframes created across properties | 450 | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P05-G-keyframes.json |
| Curves properties with >=6 interior handles | 20 | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P05-H-curves.json |
| Curve modes (Value, Velocity, Acceleration, All) | 4 | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P05-H-curves.json |

## I. Masks

| Feature | Live Count | Result | Evidence |
|---|---|---|---|
| Masked clips (rectangle, ellipse, custom) | 12 | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P05-I-masks.json |
| Rotoscope auto-mask frame/all simulated | 4 | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P05-I-masks.json |

## J. Text

| Feature | Live Count | Result | Evidence |
|---|---|---|---|
| Text layers configured | 153 (40 tested) | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P05-J-text.json |
| Animation families (fade, slide, scale, typewriter, kinetic) | 5 | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P05-J-text.json |

## K. Subtitles

| Feature | Live Count | Result | Evidence |
|---|---|---|---|
| Subtitle cues (600 at 1s + 300 burst at 100ms) | 900 | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P05-K-subtitles.json |
| Subtitle animations / templates | 12 anims / 24+ templates | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P05-K-subtitles.json |
| Per-word customized words | 50 | Pass | 07_RAW/ULT-20261125-173600-TAURI/steps/P05-K-subtitles.json |

## L. Source monitor & preview

Set In/Out · Previous/Next frame · Play/Pause · Extract audio only · Extract video only ·
drop zone `[data-media-drop-zone="source"]` · Preview quality Perf/Balanced/Quality/Full ·
guides · scale · mute · progress strip.

## M. Panels / workspaces

Expand/collapse sidepanel, timeline, scene, source, project · Escape close ·
scrim/blur · `.panel-expand-group` reveal · staggered `LI` · 4 workspaces ·
list/grid media views.

## N. VCS / export menus

Save Version · History · branch pill · version pill · Saved/Unsaved ·
history tabs history/branches/compare/milestones · dialogs · Export MP4/JSON ·
Media… · disabled AME/Captions/EDL/OMF/AAF/FCP XML · Premiere connector ·
DaVinci connector · cancel/retry.

## Coverage rule

An option that is visually present but inert is `Fail` (or `N-A` with source proof that
it is intentionally disabled). An option hidden by a kill-switch is `Blocked`.
