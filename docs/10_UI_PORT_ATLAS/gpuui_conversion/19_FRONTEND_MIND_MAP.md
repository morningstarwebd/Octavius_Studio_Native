# 19 — Frontend mind map (complete context for the GPUI port)

This is the single navigation map for the Octavius editor frontend. It exists so
that **no panel, control, state, animation or backend connection is missed**.
Detailed evidence lives in `research/01..10_*.md`; exact geometry lives in
`17_REACT_LAYOUT_GROUND_TRUTH.md`; machine-readable contracts live in `schema/`.

Golden rule: **the current React/TypeScript source is the only truth**. The stale
`verify/n1-react-golden.png` disagrees with the source on visible strings and must
never override it.

---

## 1. Workspace topology

`apps/editor-ui/src/features/editor/editor.tsx` — four workspaces: **edit** (default),
**agenting**, **color**, **audio**. Each of the latter three is a full-screen
distinct workspace, not an overlay on Edit.

Edit shell: `studio-shell flex h-screen flex-col overflow-hidden`, navbar (48px),
then `flex flex-1 min-h-0 overflow-hidden z-0 pt-2` (8px top pad).

Outer horizontal split `25 / 55 / 20`, handles **8px** (`w-2`):

```
[ left sidebar 25% ] 8px  [ center 55% ] 8px  [ effect controls 20% ]
```

- Left sidebar vertical split: source monitor **59%** / project panel **41%**, 8px handle.
- Center vertical split: `center-top` **60%** / timeline **40%**, 8px handle.
- Center-top horizontal: preview **70%** (100% when keyframe panel hidden) / keyframe panel **30%**, 8px handle.
- AI chat panel **24%** (default off), min 15%.
- Left `minSize` = `min(40, 300/viewportWidth*100)%`.

Machine-readable version: `schema/editor-topology.json`.

## 2. Panel inventory (19 specs → `schema/panels/`)

| Panel | default | GPUI status | Research | Spec |
|---|---|---|---|---|
| Navbar (menus, 4 pills, Export) | on | partial | 08 | `navbar.json` |
| Window menu dropdown | off | partial | 08,16 | `window_menu.json` |
| Source Monitor | on | partial | source read | `source_monitor.json` |
| Program Monitor / Scene | on | partial | 17 | `program_monitor.json` |
| Project / Media panel | on | partial | source read | `media_project.json` |
| Media toolbar (10 buttons) | on | partial | 08 | `media_toolbar.json` |
| Editing toolbar (tool rail) | on | partial | 08,10 | `editing_toolbar.json` |
| Timeline (header/ruler/clips/playhead) | on | partial | 10,17 | `timeline.json` |
| Effect Controls (4 tabs, 8 sections) | on | partial | 03 | `effect_controls.json` |
| Text tab (8 sections) | off* | not implemented | 01 | `text.json` |
| Subtitle tab (3 tabs, 8 sections) | off* | not implemented | 02 | `subtitle.json` |
| Keyframe Panel (Transitions/Keyframes/Curve) | on | partial | source read | `keyframe_panel.json` |
| Keyframe Editor strip | off | partial | 16,17 | `keyframe_strip.json` |
| Video Scopes floating window | off | partial | 05,16 | `video_scopes.json` |
| Agent X dock | off | partial | 08 | `agent_x.json` |
| Menu rails + 9 side panels | off | not implemented | 08 | `menu_rails.json` |
| Color workspace | off | not implemented | 05 | `color_workspace.json` |
| Audio workspace | off | not implemented | 04,07 | `audio_workspace.json` |
| Agenting workspace | off | not implemented | 08 | `agenting_workspace.json` |

`*` hidden as a tab until its pill is selected; the parent Effect Controls panel is on.

## 3. Chrome / interaction model

- **Double-click expansion** (`resizable-panel-wrapper.tsx`, `use-panel-fullscreen-animation.ts`,
  `panel-expand-animation.ts`): floating ids `sidepanel`, `timeline`, `scene`, `source`,
  `project` expand to a centred rect — `w = min(800|1440, max(360, vw - 56|32))`,
  `h = min(700, max(320, vh - 120))`, `left=(vw-w)/2`, `top=max(60,(vh-h)/2)`.
  Scrim `bg-black/40 backdrop-blur-[6px]`, close button top-right, Escape closes.
  Non-floating panels use `fixed inset-0`. Flight 420ms `cubic-bezier(0.16,1,0.3,1)`.
- **Genie show/hide** (`genie-animation.ts`, `panel-animation-layer.tsx`): hide 420ms,
  show 380ms, 15-keyframe bow/scale/skew path, FLIP of sibling panels, geometry
  stability gate 1px/2frames/900ms, reduced-motion honoured.
- **Panel visibility**: 9 flags, defaults all true except `videoScopes`,
  `rotoscopePanel`, `aiChat`. One shared entity must back navbar menu + shell.
- **Resizable splits**: 8px drag handles, `cursor-col-resize`/`cursor-row-resize`.
- **Collapsible sections**: `StudioSection` defaultOpen=true; `SectionShell`
  defaultOpen=false; applied-effect rows collapsed; `keyframe-panel` TIMELINE
  collapsed=true; transition tabs stored at module scope so expansion keeps state.
- **Floating tools**: Video Scopes `fixed z-100 (80,80) 600x500 min 300x250`,
  draggable header, resize grip; Keyframe Editor strip slide-out under timeline.

Full timing/easing index: `research/06_ANIMATIONS.md`.

## 4. Control primitives (reuse, never re-invent)

`research/07_CONTROLS.md` is the geometry/drag-math bible:

- **Slider row** (`FieldRow`): label 56px, track 2px, numeric 52px, unit 12px,
  reset 16×16 `RotateCcw` 10×10, hover reveal when `|value-default|>0.001`.
- **Numeric scrub**: 3px dead zone, primary button only, Shift ×0.1 / Alt ×10,
  snap to step multiples, Enter commit / Escape cancel.
- **Radix slider**: 2px track, 7px thumb; Studio variant 3px track, 9px thumb,
  `#A78BFA` range, `#1B1430` thumb.
- **Rotary knob**: 52/68/88px diameters, −135°→+135° sweep, 27 ticks, vertical
  drag `value = quantize(start + (startY-clientY)*(range/150))`, wheel/keys.
- **Finite control**: raw → default → min → 0 priority; never [0,100].
- **Keyframe stopwatch**: 18×18 button, 9×9 Diamond, `kfEpsilon = max(8, 1000/fps/2)`ms;
  single click toggles, double click removes.
- **FX primitives**: badge 28×22, toggle 30×18, param row 26px (label 64px),
  input 56×24, unit 26px, segmented 24px, header 38px.

## 5. Graph & scope representations

- All graphs are **canvas 2D**; no SVG/WebGL. One rAF/tap owner at 20 Hz (50ms)
  drives every *measured* graph; *model* curves come from a native `effect_curve` probe.
  `research/04_AUDIO_GRAPHS.md`: heights 72–312px, `PAD_X=6/PAD_Y=3`, log 20Hz–20kHz,
  dB ranges ±18 / −60→0, RBJ biquads, GEQ31, 7 EQ nodes, only `EqResponseCurve`
  has draggable nodes (14px hit).
- Video scopes: Rec.709 Y/U/V, 320×256 density bins, IRE grid, parade thirds,
  256-bin histogram, CIE locus + 709 triangle, two distinct vectorscope variants.
  Defaults: Waveform/Parade/Vectorscope ON, Histogram OFF; layout 2×2.
  `research/05_SCOPES.md`.

## 6. Data / backend connection

`research/09_BACKEND.md` — exact chain:

```
UI handler → dispatch-facade.ts → EngineStore.dispatch (optimistic, skipHistory=true)
           → nativeContentRouter → invokeNative("octavius_dispatch", {command})
           → Rust reducer → octavius://project-changed {revision, changed[]}
           → engineStore.subscribe → useEngineSelector → re-render
```

- `EditorCommand` union ≈ 89 variants; `SET_SCENE_MOVEABLE_REF` is the only UI-only one.
- Authority default `native-authority`: Rust history (120) owns undo; web cap 10.
- Declines (`false`) → `reconcileNativeDecline` → `getProject()` → `LOAD_PROJECT`.
- Transport: 9 `octavius_playback_*` commands + sequence-monotonic events.
- Persistence: `octavius_pick_project_file/save/load/new/get_project/project_hydrate`.
- Preview: PNG event `octavius://preview-frame`, paused scrub `octavius_render_frame`,
  WebGPU attach/ack/detach, RGBA readback for scopes/AI.
- **GPUI port constraint**: the real frame chain lives in the Tauri process. The
  standalone GPUI process has no texture IPC; only the env-gated debug frame works
  today. See `15_FRAME_PIPELINE_FINDINGS.md`.

## 7. Default states / empty strings (quick audit)

| Surface | Exact default text |
|---|---|
| Source Monitor | `Source: No clip selected` / `Select a media asset to open in Source` / `--:--:--:--` / `Frame -- / --` |
| Program Monitor | `Program Monitor` at (12,8), 11px |
| Project panel | `Import media to get started`, `Videos, images and audio — or drag files anywhere in this panel.`, `Import media`, `Create New` |
| Effect Controls | `Select a clip to see properties` (Clock 16px, 9px text) |
| Text | `Select a text or caption clip`; caption → `edited in the Subtitle tab` |
| Keyframe Panel tabs | `Transitions` / `Keyframes` / `Curve` |
| Keyframe strip | `KEYFRAME EDITOR`, `No clip selected`, `00:00:00:00` |
| Timeline ruler | `00:00:00:00` (HH:MM:SS:FF) |
| Media toolbar | Upload, Type, Video, Captions, Images, Audio, Snapshot, Volume, Waveform, Diamond |
| Tool rail | V, A, B, C │ P, R │ H, T |

## 8. Known traps (do not re-learn)

1. Golden screenshot is stale — strings `Download`, `Preview`, `Drop media here`,
   `00:00` ruler disagree with source.
2. `rgba()` is `0xRRGGBBAA` in GPUI 0.2.2 (cyan borders came from `0x10FFFFFF`).
3. No `on_double_click`; use `on_mouse_down` + `click_count == 2`.
4. `Rgba` has no `.opacity()`; use literal `gpui::rgba(0xA78BFA26)`.
5. `.overflow_y_scroll()`/`.overflow_x_scroll()` need `.id(...)`.
6. `viewport_size()` is device px; GPUI `px()` is logical × `scale_factor()`.
7. Video surface must be an owned `WS_POPUP`; `WS_CHILD` hides behind GPUI's D3D surface.
8. `boxOpacity` 0.8 (DOM subtitle preview) vs 1 (native render) discrepancy.
9. `frameBlend` missing from `PROPERTY_DEFAULTS`; `band3` 2500 vs 4000 Hz mismatch.
10. SFX / VoiceOver / ControlAllItems menu panels are React stubs — do not fake them.

## 9. Index of evidence

- `17_REACT_LAYOUT_GROUND_TRUTH.md` — exact geometry/text/colors (Edit workspace).
- `18_GROUND_TRUTH_ALIGNMENT.md` — what was aligned, and the stale-golden finding.
- `20_FILE_INVENTORY.md` — all 1,134 source files with line counts.
- `research/01_TEXT.md` … `research/10_TIMELINE.md` — exhaustive per-domain reads.
- `schema/panel-spec.schema.json`, `schema/editor-topology.schema.json`,
  `schema/panels/*.json`, `schema/validate.py` — machine-readable contracts.
- `21_PANEL_BY_PANEL_PLAN.md` — execution order, one panel at a time.
- `22_SCHEMA_INDEX.md` — how to read and extend the schemas.
