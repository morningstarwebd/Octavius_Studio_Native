# Timeline spec — 4h30m complex sequence

## Shape

| Property | Target |
|---|---|
| Sequence duration | 04:30:00 (16,200,000 ms) |
| Video tracks | 20 (V1–V20) |
| Audio tracks | 18 (A1–A12 stereo, A13–A15 5.1, A16–A18 adaptive/mono) |
| Subtitle tracks | 8 (S1–S8) |
| Text tracks | 6 (T1–T6) |
| Submix tracks | 4 (SM1–SM4) |
| **Total tracks** | **56** (accept 50–60) |
| Clips | ~1,100–1,400 across all tracks |
| Markers | 36, with labels, notes and all 10 colours |
| Transitions | ≥60 on video cuts, including complex/adopted ones |
| Effects | every catalog entry applied at least once; 100+ simultaneous instances at peak |
| Audio effects | every catalog entry applied at least once |
| Keyframes | ≥400 across transform/opacity/volume/effect params |
| Curves | ≥20 animated properties with ≥6 interior handles each |
| Masks | 12 clips with masks; 4 with native matte staging attempt |
| Text layers | 40 with animations/presets from the real catalog |
| Subtitles | one caption every 1 s for the first 10 min (600), plus a 30 s burst with 1-per-100 ms changes (300) |

## Track layout

```
V20  adjustment / grain overlays        (note: loader drops adjustment clips in web lane)
V19  effect / matte layers
V18  text layers T1-T6
V17  subtitles S1-S8 (burn-in candidates)
V16  picture-in-picture (vertical M13/M14)
V15  PiP 2 (square M44)
V14  slow-motion reuse (M10, M45, M46)
V13  drone / landscape (M11, M12)
V12  screen recordings (M07, M08)
V11  animation (M19, M20)
V10  stills + sequences (M31-M36)
V9   cinematic B-roll (M01-M03, M22, M43)
V8   podcast cameras (M04-M06)
V7   alternate takes
V6   music-video grade A (M09)
V5   music-video grade B (M10)
V4   archival (M15, M16, M39-M42)
V3   documentary (M21, M23, M24)
V2   main A-roll (M48 repeated)
V1   safety / backup full mix
A1-A12 stereo beds and dialogue (M25, M27, M28, M30)
A13-A15 5.1 (M26)
A16-A18 adaptive/mono (M29, M23)
S1-S8 subtitle tracks (M37/M38 generated cues)
SM1-SM4 submix buses
```

## Temporal distribution

- 0:00–0:30 — cold-start section, many short clips (0.5–2 s), 20 transitions.
- 0:30–10:00 — dialogue-dense section, captions every 1 s, 8 text animations.
- 10:00–40:00 — cinematic montage, heavy effects and keyframes.
- 40:00–2:00:00 — mixed-FPS stress: alternate 24/25/30/50/60/120 fps sources.
- 2:00:00–3:30:00 — high track count: 14 simultaneous visible layers.
- 3:30:00–4:00:00 — subtitle burst (100 ms changes) and mask-heavy segment.
- 4:00:00–4:30:00 — render-in/out work area, export source region.
- Markers every ~7.5 min plus editorial markers at each section boundary.

## Construction method (honest labelling)

1. Build a base project by **fixture injection** (write `acs_project_v1` via CDP with a
   typed project object). Log the exact injection payload hash at CK1.
2. Every action *under test* after that is a real UI or native action: import, drag,
   split, cut, ripple, effect apply, keyframe add, transition apply, save, export.
3. Record which clips came from injection vs UI actions in `steps/P04-*.json`.
4. Do not inject state to make a failing action appear to pass.

## Work area

`markIn = 03:58:00`, `markOut = 04:00:00` for the bounded render/export tests. This
range contains the maximum simultaneous effects/masks/subtitles so the export is
representative of worst case rather than average.

## Integrity checkpoints

| Checkpoint | Expected |
|---|---|
| CK1 after injection | track count 56, clip count ≥1,000, duration 16,200,000 ms |
| CK2 after timeline edits | changed clip ids recorded; no unlogged deletions |
| CK3 after effects/subtitles | effect/keyframe/caption counts recorded |
| CK4 after native save | persisted project hash stable |
| CK5 after crash | candidate project unchanged or explicitly recovered |
| CK6 after fresh reopen | same track/clip/effect counts as CK4 |
