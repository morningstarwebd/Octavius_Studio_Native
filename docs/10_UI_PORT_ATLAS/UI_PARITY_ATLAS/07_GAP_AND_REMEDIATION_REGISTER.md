# 07 — Gap and remediation register

> This is the **work order**. It turns every measured gap in
> [`06_SUPERIMPOSITION_REGISTRY.md`](06_SUPERIMPOSITION_REGISTRY.md) into a concrete Rust change,
> with its evidence path and priority. It does not modify source; it tells the implementation
> agent exactly what to change and what proves the change worked.

Priority: **P0** = largest visible gap / wrong model; **P1** = high-visibility geometry and chrome;
**P2** = fidelity details; **D** = Deferred native-only.

---

## 1. Top offenders (fix in this order)

| # | Offender | Current GPUI state | Target (React built export) | Evidence | WP |
|---:|---|---|---|---|---|
| 1 | Right sidebar tabs | Static `Enter text...`, `0 characters`, `Caption text content...`; Recording is one line | Data-bound DTOs; Text 791 chars/44 buttons/5 checkboxes/2 inputs/1 slider; Subtitle 317 chars/37 buttons; Animations 12 cards; Presets 24+; Recording `Scene` + `Add recording overlays` | `S004`–`S008`, `text.json`, `subtitle.json`, `research/01`, `research/02` | WP-1/2 |
| 2 | Transitions panel | `Apply at Auto/Start/End/Between` + durations + FILM IMPACT group (all invented) | Plain grouped list, 112 entries, exact group order, instructional banner | `S001_base.png`, `transitions_list_blend.png`, `transitions_panel.rs` | WP-3 |
| 3 | Keyframes | 5 hardcoded lanes | 7 lanes: Position X, Position Y, Scale, Rotation, Anchor X, Anchor Y, Opacity; `0 animated`, `SELECTED KEYFRAME (AUTO)`, `TIMELINE` | `S009_keyframes.png`, `keyframe_panel.json` | WP-4 |
| 4 | Context menus | 29-row clip menu, Label submenu, track-header menu absent | Exact rects/z/rows/checked/disabled | `S011_clip_context.png`, `G009`–`G011` | WP-5 |
| 5 | Timeline toolbar | Text-labelled buttons (`Clear`, `Delete`, `Split…`) | Icon-only 32 px set; 10 media buttons + 8 editing tools + 2 separators | `media_toolbar.json`, `editing_toolbar.json`, `S001_base.png` | WP-6 |
| 6 | Keyframe Editor strip | Always visible | Hidden by default, wired to panel-visibility flags | `keyframe_strip.json`, `G013` | WP-6 |
| 7 | Checklist overclaim | `GPUI_PORT_CHECKLIST.md §4` says "Implemented" for placeholders/wrong models | Statuses match source (`Placeholder`, `Wrong model`, `Deferred`, `Not implemented`) | `panels.rs`, `DEEP_UI_AUDIT_AND_GPUI_GAP.md §4` | WP-10 |

---

## 2. P0 work packages

### WP-1 — Data-bind Text / Subtitle / Recording (largest visible gap)
**Gap:** `ui/text_tab.rs`, `ui/subtitle_tab.rs`, `panels.rs` render static literals.
**Target:** typed DTOs for all three tabs, exact strings and control counts.
- Text tab (active rect `1376.3,59,73.2×29`): live text + `N characters` (e.g. `Title Text` →
  `14 characters`); Font `Inter`, Weight `400`, Face `Regular`, Size `px`; Presets groups
  `TITLE` (Heading, Subtitle, Body) and `IMPACT` (Elegant, …); Treatments (Bold White,
  UPPERCASE, Glow Border, Yellow Highlight, Red Border); sections Format, Style, Decor, Align,
  Case (As Typed), Colors (Fill, Gradient), Effects (Text Shadow, Glow, Stroke), Background,
  Transform, Animation (12 cards).
- Subtitle ▸ Edit: Caption Preview, Text Box (live count), Font/Weight/Face/Size, Transform,
  Layout + Mode (Straight / Break), Format/Style/Decor/Align/Case,
  Colors/Fill/Gradient/Background/Spacing, Effects/Text Shadow/Glow/Stroke.
- Recording: no Recordly data → exact `Scene` description + `Add recording overlays` button
  (9 buttons). With Recordly data → the Vol.4 §4 rail.
**Files:** `ui/text_tab.rs`, `ui/subtitle_tab.rs`, `ui/panels.rs` (decompose), new DTO module.
**Proof:** exact character/button/checkbox/input/slider counts; `cargo test` tails; fresh
`S004`, `S005`, `S008` ↔ GPUI captures.

### WP-2 — Subtitle Animations + Presets catalogues
**Gap:** sub-tabs at y=103 h=36 have no typed content.
**Target:** Animations = exactly 12 typed cards — None, Slide Up/Down/Left/Right, Pop Up/Down,
Zoom In/Out, Typewriter, Spin, Flip, Rotation — each with preview label `Your Text Here` and type.
Presets = 24+ typed templates in exact groups: Neon (Kalakar Glow, Neon, Deep Glow, Kalakar
Word, Kalakar Shadow), Bold (Hormozi Style, Double Trouble, Devin Jatho, Black Punch, Tabahi,
Seedha Saadha, Ziada, Mota, Ali Abdaal), Minimal (Clean Motion, Clean Glow Style, Kalakar Clean,
Search Bar, Dull, Bubble Style), Viral (Editing Skool, Mr Beast Style 1/2, Highlighted Word, Top
Up, Zero Gravity, Delhi), Cinematic (Iman Gadzhi), Creator (Pixelated Word), Retro, Glass (Liquid
Glass).
**Files:** `ui/subtitle_catalog.rs` (typed enums), `ui/subtitle_tab.rs`.
**Proof:** card/template counts exact; `S006`, `S007`.

### WP-3 — Correct the Transitions model
**Gap:** wrong interaction model invented in `ui/transitions_panel.rs`.
**Target:** remove `Apply at Auto/Start/End/Between`, per-row durations (`0s`, `0.33s`) and the
FILM IMPACT group. Implement search field + plain grouped list in exact order DISSOLVE, WIPE,
LIGHTS, GRUNGE, TRANSFORMERS, IMMERSIVE, all 112 entries with exact strings (including `Morph Cut
Soon`, legacy variants, VR entries), instructional banner, and sub-tab bar Transitions
`(1022.2,59,81×29)`, Keyframes `(1105.2)`, Curve `(1188.2)`.
**Proof:** 112 entries, group order, zero invented controls; `transitions_list_blend.png`.

### WP-4 — Correct Keyframes fields
**Gap:** `ui/keyframes_panel.rs` hardcodes 5 lanes (`Position`, `Scale`, `Rotation`, `Opacity`,
`Time Remap`).
**Target:** 7 React properties in exact order; reproduce `0 animated`, `SELECTED KEYFRAME
(AUTO)`, `TIMELINE` and empty-state copy verbatim.
**Proof:** lane list diff; `S009_keyframes.png`, `keyframe_panel.json`.

### WP-5 — Context menus and submenus
**Gap:** `ui/context_menus.rs` chrome exists but row sets/rects need audit.
**Target:**
- Clip menu rect **(670,262,220×623.5), z=10001**, 29 rows, 1 px separators, exact strings from
  `DEEP_UI_AUDIT_AND_GPUI_GAP.md §3.4`, checked/disabled states. Verified React capture:
  `S011_clip_context.png` shows Cut, Copy, Paste (disabled), Paste Attributes… (disabled),
  Remove Attributes… (disabled), Clear, Ripple Delete, Render Previews In → Out, Auto Cut
  Silence, Rotoscope Subject…, Enable (checked), Link, Group, Ungroup, Select Track Clips, Add
  Track…, Synchronize (disabled), Merge Clips (disabled), Unlink (disabled), Nest…, Make
  Subsequence (disabled), Label ▸, Speed/Duration…, plus the remaining rows below the fold.
- Label submenu **(893,834,140×355), z=110 — RE-MEASURE**, 14 swatches Aqua, Blue, Cyan, Green,
  Magenta, Olive, Orange, Purple, Red, Rose, Sky Blue, Tan, Yellow, None.
- Track-header menu **(460,738,160×115), z=10001**: Add Track, Delete Track, Toggle Video
  Output, Toggle Audio Output.
**Z ladder:** above navbar (200), below modal (10060).
**Proof:** `S011_clip_context.png` ↔ `G009`, `G010`, `G011`.

### WP-6 — Timeline chrome defaults
**Gap:** text-labelled timeline buttons; Keyframe strip always visible.
**Target:** hide the strip by default and wire to panel-visibility flags; replace text buttons
with icon-only 32 px; align Source/Program transport icon sets and the exact copy
`Preview is available in the desktop app`.
**Proof:** `media_toolbar.json`, `editing_toolbar.json`, `G013` ↔ `S001_base.png`.

---

## 3. P1/P2 work packages

### WP-7 — Expansion / scrim / FLIP (Approximation)
Formula: `w = min(800|1440, max(360, vw-56|32))`, `h = min(700, max(320, vh-120))`,
`left = (vw-w)/2`, `top = max(60, (vh-h)/2)`; timeline expands to `(80,100,1440,700)` at
1600×900. Scrim `bg-black/40 backdrop-blur-[6px]` 480 ms
`cubic-bezier(0.16,1,0.3,1)`; flight 420 ms; content hidden via clip-path/opacity/translateY
180/200 ms; genie hide 420 / show 380 ms; reduced-motion honoured.
GPUI 0.2.2 has no `backdrop-blur`, `clip-path` or FLIP → implement the closest native
approximation, record the exact deviation in `DECISIONS_GPUI_PORT.md`, never claim pixel-exactness
for those three features.
**Evidence:** `05_ANIMATION_AND_MOTION_ATLAS.md`, `S012_expand_timeline.png`, `G008`.

### WP-8 — Effects catalogue and custom panels
Build typed catalogues: 122 video effects in 21 categories, 45 audio definitions (32 shown),
112 transitions, 12 text animations, per-effect presets; and the ten custom panels with every
control (Lumetri 58 controls in six sections, ASC CDL, Color Balance, Tint, Extract, Camera Blur,
Directional Blur, Gaussian Blur, Reduce Flicker, Unsharp Mask). Applied-effects section: BYPASS,
reorder, per-row FX/Reset/Remove, mask editor, stopwatch, context menu. Gate to
video/image/adjustment/colormatte/audio clips.
**Evidence:** `EFFECTS_CATALOG.md`, `research/03_EFFECT_CONTROLS.md`, `S003_media_effects.png`.

### WP-9 — Native ingest boundary
Implement the typed DTO/bridge surface; preserve exact native-unavailable messages
(`silence analysis requires the native audio engine...`, `Preview is available in the desktop
app`); mark every dependent surface `Deferred` in the ledger until a real Tauri run with a real
file import proves it. Excluded native-only surfaces stay out of scope.

### WP-10 — Verification harness and honest bookkeeping
- Fresh GPUI build + captures at both viewports (done for this atlas: 30 captures, all OK).
- Per-panel diff table in this atlas (done for six surfaces; extend to all 32 registry rows).
- Correct `GPUI_PORT_CHECKLIST.md` statuses to match source; keep in tree, no commit.
- Maintain `docs/10_UI_PORT_ATLAS/all-about-front-end/PARITY_LEDGER.md` and the §5 table in registry 06.
- Independent audit sign-off.

---

## 4. Binding rules for the implementation agent

1. Typed models only — structs/enums for panel ids, tabs, effect kinds, control descriptors,
   catalogue entries, menu items, z-layers. No untyped string dictionaries as authoritative state.
2. Rust owns state; UI renders DTOs. A static placeholder is a defect.
3. Fail closed: invalid DTO → typed error → preserve last good state → publish nothing.
4. One module = one responsibility, ≤320 lines. Decompose grandfathered `shell.rs` (1,912),
   `panels.rs` (984), `timeline_view.rs` (700) rather than expanding them.
5. No new dependencies without written justification; GPUI pinned `=0.2.2`; zero Rune.
6. No git commits/pushes/PRs unless explicitly authorized.
7. Reproduce quirks, never fix them (16 px seams, off-viewport Rotoscope, stubs, Label z=110
   pending re-measure).
8. Match the deployed build, not source-only features.
9. Excluded native-only surfaces stay out of scope.

---

## 5. Known GPUI traps (do not re-learn)

- `rgba()` in GPUI 0.2.2 is `0xRRGGBBAA` (cyan borders came from `0x10FFFFFF`).
- No `on_double_click`; use `on_mouse_down` with `click_count == 2`.
- `Rgba` has no `.opacity()`; use a literal like `gpui::rgba(0xA78BFA26)`.
- `.overflow_y_scroll()` / `.overflow_x_scroll()` need `.id(...)`.
- `viewport_size()` is device px while `px()` is logical × `scale_factor()`.
- Video surface must be an owned `WS_POPUP`; `WS_CHILD` hides behind GPUI's D3D surface.
- `designcombo-scene-moveable` z-values (10000/9999/10) belong to the scene subsystem, distinct
  from the app z-ladder.
- No CSS `backdrop-blur`, `clip-path`, or FLIP equivalent (WP-7).

---

## 6. Definition of done (acceptance gate)

1. Every surface in `PARITY_LEDGER.md` and registry 06 is `Implemented · Unit-tested ·
   Contract-tested · Integration-tested · Independently audited`, or `Deferred` with a recorded
   native blocker.
2. Measured parity ≥85% overall, ≥90% for shell/navbar/frames; Text/Subtitle/Recording ≥85%;
   context menus 100% of rows/rects/z; expansion approximation recorded.
3. All rects within 1 px at both viewports; strings/counts exact; z-order re-measured.
4. `GPUI_PORT_CHECKLIST.md` statuses match source.
5. Quirks still reproduced; stubs still stubbed; source-only controls still absent.
6. `cargo check`, targeted tests, affected-crate tests and final workspace suite pass with
   verbatim tails; independent audit signs off.
