# 03 — Component Profiles: the React editor UI, source-grounded

> **Volume 3 of the React↔GPUI UI Parity Atlas.**
> Scope: every significant React component of the Octavius editor UI, recorded so a
> reader who has never seen the screen can reconstruct each component's size,
> appearance, strings, value model, handlers, and wiring. **Documentation only.**
> No source code was modified and nothing was committed to produce this volume.

---

## 0. How to read this

This atlas is a *blind-person specification*: it deliberately records the literal
source text instead of summarizing it. Four conventions govern every claim below.

1. **Tailwind classes are recorded verbatim, with their pixel expansion.**
   When a source line says `className="px-1.5 py-1 text-[10px]"`, this document quotes
   that exact string and then spells out the computed geometry
   (`px-1.5` = 6 px left/right, `py-1` = 4 px top/bottom, `text-[10px]` = 10 px font).
   The expansion uses the Tailwind v3 default scale (`0.5`=2, `1`=4, `1.5`=6,
   `2`=8, `2.5`=10, `3`=12, `3.5`=14, `4`=16 px; `text-[Npx]` and `w-[Npx]` are
   literal). Fractional color suffixes are alpha (`border-white/[0.06]` =
   `rgba(255,255,255,0.06)`; `/35` = 35 % alpha).

2. **Strings are verbatim.** Text shown to the user is quoted exactly, including
   case (`SUBTITLE`, `CAPTION`), ellipses (`Import…`, `Speed/Duration…`) and
   deliberate typos (`controItemDrawerOpen`). Glyphs that appear as UTF-8 mojibake
   in the source (`â€”` for `—`, `â†•` for `↕`) are recorded as the *intended*
   glyph and the mojibake is noted.

3. **File:line citations are authoritative.** Every geometry, string, icon, value
   model and handler claim carries a `path:line` pointer. Two path forms are used:
   - `apps/editor-ui/src/...:NN` — the React/TypeScript source of truth.
   - `research/NN_NAME.md:NN` — shorthand for
     `docs/10_UI_PORT_ATLAS/gpuui_conversion/research/NN_NAME.md`; these files are themselves
     complete source-grounded reads and are cited where a source line number was
     not directly re-verified. `apps/...` citations were re-verified against the
     working tree while producing this volume; where they disagree with a research
     file, **the source wins** and the discrepancy is called out explicitly
     (see §12).

4. **Default state** is the state on first render with no user interaction and a
   typical selection (noted where selection changes the state).

GPUI counterpart paths are taken from `apps/native-gpui/src/ui/` (module list at
`apps/native-gpui/src/ui/mod.rs:1-12`) and the panel plan
`docs/10_UI_PORT_ATLAS/gpuui_conversion/21_PANEL_BY_PANEL_PLAN.md:36-57`. "not implemented" means
no GPUI file currently owns that surface.

---

## 1. Master component table

Legend for default state: **open/closed** = collapsible section; **hidden** = not
rendered until opened/selected; **selected** = active tab/tool; **empty** = empty
state shown; **visible** = mounted on load.

| # | Component | Source file:line | Role | Default state | GPUI counterpart |
|---|---|---|---|---|---|
| 1 | `Navbar` | `features/editor/navbar.tsx:33-196` (`research/08_MENUS_TOOLBARS.md:33-196`) | App top bar, VCS/export/workspace | visible, workspace `edit` | `apps/native-gpui/src/ui/navbar.rs:29` (`Navbar`) |
| 2 | `MenuBar` / `MenuDropdown` | `features/editor/menu-bar.tsx:200-424` | 9 Premiere-style menus | all closed | `ui/navbar.rs:112` (`menu`) |
| 3 | `MenuList` (vertical rail) | `features/editor/menu-list.tsx:466-498` | 9 media category buttons | no active item | `ui/menu_rails.rs:47` (`MenuRails`) |
| 4 | `MenuListHorizontal` | `features/editor/menu-list-horizontal.tsx:501-516` | 6 text buttons + mobile drawer | none active | `ui/menu_rails.rs:47` |
| 5 | `ActiveMenuItem` dispatcher | `features/editor/menu-item/menu-item.tsx:519-530` | maps id → side panel | `null` | `ui/menu_rails.rs:132` (`side_panel`) |
| 6 | `Texts` insert panel | `features/editor/menu-item/texts.tsx:250-285` | Add text clip | visible when Texts active | `ui/media_panel.rs` (media items) |
| 7 | `Audios`/`Videos`/`Images`/`Captions`/`Sfx`/`VoiceOver`/`Elements` | `features/editor/menu-item/*.tsx` (`research/08_MENUS_TOOLBARS.md:536-671`) | stock media / generators | visible when active | `ui/media_panel.rs:12` |
| 8 | `MediaToolbar` | `features/editor/media-toolbar.tsx:675-765` | 10-button insert strip | visible | `ui/media_panel.rs:62` (`render_media_toolbar`) |
| 9 | `EditingToolbar` | `features/editor/editing-toolbar.tsx:769-805` | 8-tool vertical rail | `select` | `timeline_view.rs` (plan:41) |
| 10 | `TimelineToolbar` | `features/editor/timeline-toolbar.tsx:809-842`, `research/10_TIMELINE.md:276-320` | 9-tool rail + Delete | `select` (local) | `timeline_view.rs` |
| 11 | `PanelVisibilityProvider` | `features/editor/panel-visibility-context.tsx:8-238` | 9 panel visibility flags | 6 on, 3 off (`:20-30`) | `ui/panel_visibility.rs:22` |
| 12 | `FullscreenProvider` / `PanelSelectionContext` | `features/editor/layout/editor-context.tsx:4-65` | fullscreen + selected floating panel | `null`/`null` | `ui/panels.rs:75` |
| 13 | `ResizablePanelWrapper` | `features/editor/layout/resizable-panel-wrapper.tsx` (`research/06_ANIMATIONS.md:6`) | panel shell / scrim / chrome | — | `shell.rs` (plan:39-40) |
| 14 | `Scene` / monitor grid | `features/editor/scene/scene.tsx`, `scene/monitor-grid.tsx` (`research/09_BACKEND.md:476-492`) | Program monitor host | visible | `shell.rs`, `video_surface.rs` (plan:37) |
| 15 | `NativePreviewSurface` | `features/editor/scene/native-preview-surface.tsx` (`research/01_TEXT.md:584-586`) | paints native WebGPU frame | live/waiting/off | `video_surface.rs` |
| 16 | `SourceControlPanel` | `features/editor/panels/source-control-panel.tsx` | Source monitor | open | `ui/panels.rs:195` |
| 17 | `ProjectPanel` | `features/editor/panels/project-panel.tsx` | Media/project bin | open | `ui/media_panel.rs:155` |
| 18 | `EffectControlsPanel` | `features/editor/panels/effect-controls-panel.tsx:70-79`, `effect-controls-inner.tsx:202-294` | Inspector | open | `ui/effect_controls.rs:11` |
| 19 | `PropertyRow` (effect) | `features/editor/panels/effect-controls-panel.tsx:90-155` | slider/numeric/reset row | — | `ui/effect_controls.rs:113` |
| 20 | `AppliedEffectRow` / `StudioEffectCard` | `features/editor/panels/effect-controls/applied-effect-row.tsx:525-696` | effect card | expanded | `ui/effect_controls.rs` |
| 21 | `AppliedEffectsSection` | `.../sections/applied-effects-section.tsx:429-522` | effect list + bypass | open | `ui/effect_controls.rs` |
| 22 | `MotionSection` | `.../sections/motion-section.tsx:307-320` | transform rows | open | `ui/effect_controls.rs` |
| 23 | `OpacitySection` | `.../sections/time-opacity-section.tsx:326-391` | opacity + mask + time remap | open / nested closed | `ui/effect_controls.rs` |
| 24 | `AdjustmentsSection` | `.../sections/adjustments-crop-section.tsx:397-408` | blur/brightness/contrast/sat | **closed** | `ui/effect_controls.rs` |
| 25 | `CropSection` | `.../sections/adjustments-crop-section.tsx:415-425` | crop L/R/T/B | **closed** | `ui/effect_controls.rs` |
| 26 | `ClipInfoSection` | `features/editor/panels/components/clip-info-section.tsx:908-918` | metadata | **closed** | `ui/effect_controls.rs` |
| 27 | `ParamStopwatch` | `features/editor/panels/components/effect-keyframe-control.tsx:334-358` | keyframe diamond | idle | `ui/keyframes_panel.rs` |
| 28 | `TextPropertiesPanel` | `features/editor/panels/text-properties-panel.tsx:26-201` | Text tab container | empty when nothing selected | `ui/text_tab.rs:8` |
| 29 | `TextSection` ("Edit") | `features/editor/panels/components/text-section.tsx` (`research/01_TEXT.md:116-246`) | text/f/font/size | **open** | `ui/text_tab.rs:8` |
| 30 | `PresetsSection` | `features/editor/panels/components/presets-section.tsx` (`research/01_TEXT.md:120-137`) | 6 type + 5 treatment chips | open | `ui/text_tab.rs` |
| 31 | `FormatSection` | `features/editor/panels/components/format-section.tsx:305-375` | B/I/U/align/case | **open** | `ui/text_tab.rs` |
| 32 | `SpacingSection` | `features/editor/panels/components/spacing-section.tsx:12` | letter/word/line H | **closed** (no `defaultOpen`) | `ui/text_tab.rs` |
| 33 | `LayoutSection` | `features/editor/panels/components/layout-section.tsx:68` | mode/power/break | **open** | `ui/text_tab.rs` |
| 34 | `AppearanceSection` ("Styling") | `features/editor/panels/components/appearance-section.tsx:440-545` | colors/effects/opacity | **closed** (dead in Text panel) | `ui/text_tab.rs` |
| 35 | `TransformSection` (text) | `features/editor/panels/components/transform-section.tsx:841-905` | legacy transform | **closed** | `ui/text_tab.rs` |
| 36 | `AnimationsSection` | `features/editor/panels/components/animations-section/{part_01,part_02}.tsx` (`research/06_ANIMATIONS.md:21`) | animation cards | open | `ui/text_tab.rs:8` |
| 37 | `SubtitlePanel` | `features/editor/panels/subtitle-panel.tsx:15-123` | 3-tab host | tab `edit` selected; empty if no captions | `ui/subtitle_tab.rs:8` |
| 38 | `SubtitleEditPanel` | `features/editor/panels/subtitle-edit-panel.tsx:144-198` | 8-section editor | caption-level selection | `ui/subtitle_tab.rs` |
| 39 | `CaptionPreview` | `features/editor/panels/caption-preview.tsx:255-417` | DOM caption thumbnail | rendered in Edit tab | `ui/subtitle_tab.rs` |
| 40 | `CaptionReviewPanel` | `features/editor/panels/caption-review-panel.tsx:420-513` | caption list | `null` if empty | `ui/subtitle_tab.rs` |
| 41 | `CaptionSettingsSection` | `features/editor/panels/components/caption-settings-section.tsx:517-556` | 4 button rows | **open** (dead) | — |
| 42 | `CaptionColorsSection` | `features/editor/panels/components/caption-colors-section.tsx:560-622` | 4 color rows | **closed** (dead) | — |
| 43 | `TransitionPanel` | `features/editor/panels/transition-panel.tsx` (`research/06_ANIMATIONS.md`, `21_PANEL_BY_PANEL_PLAN.md:48`) | transition gallery | open | `ui/transitions_panel.rs:150` |
| 44 | `KeyframePanel` | `features/editor/panels/keyframe-panel.tsx` (`research/07_CONTROLS.md:34`) | property tracks | open | `ui/keyframes_panel.rs:17` |
| 45 | `SelectedKeyframeDetail` | `features/editor/panels/components/selected-keyframe-detail.tsx:362-488` | keyframe editor | 86px empty state | `ui/keyframes_panel.rs` |
| 46 | `CurveGraph` / `CurveTab` | `features/editor/curves/graph/{curve-graph,curve-tab}.tsx` (inventory:410-412) | bezier curve editor | — | `ui/keyframes_panel.rs:220` |
| 47 | `VideoScopesPanel` | `features/editor/panels/video-scopes-panel/part_01.tsx` (`research/05_SCOPES.md:37-288`) | floating scopes window | **hidden**; 600×500 @ (80,80) | `shell.rs` (plan:51) |
| 48 | `AudioGraphPanel` | `features/editor/panels/audio-graph-panel.tsx` (`research/04_AUDIO_GRAPHS.md:388-400`) | floating audio graph | **hidden** | `shell.rs` |
| 49 | `AudioEffectGraph` | `features/editor/panels/components/audio-effect-graph.tsx` (`research/04_AUDIO_GRAPHS.md`) | 16 canvas renderers | inline | no direct counterpart |
| 50 | `Genie` / FLIP layer | `features/editor/panels/panel-animation-layer.tsx` (`research/06_ANIMATIONS.md:146-213`) | panel hide/show motion | imperative (renders null) | `shell.rs`, `ui/*` (plan:57) |
| 51 | `KeyboardShortcutsDialog` | `features/editor/layout/keyboard-shortcuts-dialog.tsx` (inventory:594) | help dialog | **hidden** | — |
| 52 | `FindDialog` | `features/editor/menu-bar.tsx:414-423` | clip search | **hidden** | — |
| 53 | `AutoCaptionModal` | `features/editor/timeline/auto-caption-modal.tsx` (`research/10_TIMELINE.md:256-272`) | caption generation | **hidden** | — |
| 54 | `AddTracksModal` / `DeleteTrackModal` | `features/editor/timeline/{add-tracks-modal,delete-track-modal}.tsx` (`research/10_TIMELINE.md:847-851`) | track management | **hidden** | `ui/context_menus.rs` (menus only) |
| 55 | `ClipContextMenu` / manager | `features/editor/timeline/{clip-context-menu,timeline-context-menu-manager}.tsx` (`research/10_TIMELINE.md:885-988`) | right-click menus | **hidden** | `ui/context_menus.rs:87` |
| 56 | `Timeline` coordinator | `features/editor/timeline/timeline.tsx:454-560` | whole timeline | visible | `timeline_view.rs` (plan:42) |
| 57 | `TimelineHeaderToolbar` | `features/editor/timeline/header.tsx:140-273` | transport + zoom | visible (50px) | `timeline_view.rs` |
| 58 | `Ruler` | `features/editor/timeline/ruler.tsx:324-409` | canvas ruler + scrub | visible (28px) | `timeline_view.rs` |
| 59 | `Playhead` | `features/editor/timeline/playhead.tsx:412-450` | draggable playhead | at 0, red | `timeline_view.rs` |
| 60 | `TimelineTracksLayer` | `features/editor/timeline/timeline-tracks-layer.tsx:563-614` | lanes + clips | empty-state text | `timeline_view.rs` |
| 61 | `TimelineClip` | `features/editor/timeline/items/timeline-clip.tsx:617-657` | clip body | selected border 1.5px | `timeline_view.rs` |
| 62 | `AudioWaveform` | `features/editor/timeline/items/audio-waveform.tsx:660-687` | SVG waveform | — | `timeline_view.rs` |
| 63 | `ClipSpectrogram` | `features/editor/timeline/items/clip-spectrogram.tsx:691-721` | canvas spectrogram | `"No PCM data"` | `timeline_view.rs` |
| 64 | `InteractiveWaveform` | `features/editor/timeline/interactive-waveform.tsx:725-784` | Auto Cut Silence editor | — | `timeline_view.rs` |
| 65 | `TrackHeaderRow` | `features/editor/timeline/track-headers/part_02.tsx:797-852` | hide/lock/solo/mute | — | `timeline_view.rs` |
| 66 | `PreviewRenderBar` | `features/editor/timeline/preview-render-bar.tsx:992-1009` | render-status strip | zero pixels | `timeline_view.rs` |
| 67 | `TimelineOverlaysLayer` | `features/editor/timeline/timeline-overlays-layer.tsx:856-881` | razor/mark/drop overlays | hidden | `timeline_view.rs` |
| 68 | `HistoryWorkspaceModal` | `features/editor/history/history-workspace-modal.tsx` (inventory:564) | VCS history | **hidden** | — |
| 69 | `SaveVersionDialog` / `RecoveryDialog` / `CombineDialog` / `CreateBranchDialog` | `features/editor/history/*.tsx` (inventory:557-566) | VCS dialogs | **hidden** | — |
| 70 | `NumericField` | `components/ui/numeric-field.tsx:209-278` | number + scrub | — | no direct counterpart |
| 71 | `Slider` / `StudioSlider` | `components/ui/slider.tsx:166-205`, `components/ui/studio.tsx` | Radix slider | — | no direct counterpart |
| 72 | `FieldRow` / `SliderInputRow` | `components/ui/field-row.tsx:85-157`, `panels/components/slider-input-row.tsx:50-81` | slider row | — | `ui/effect_controls.rs:113` |
| 73 | `ColorPicker` + popover | `components/color-picker/index.tsx` (inventory:97) | hex picker | — | no direct counterpart |
| 74 | `RotaryControl` / `RotaryBody` | `features/editor/panels/components/audio-fx/rotary-{control,body}.tsx` (`research/07_CONTROLS.md:514-694`) | audio knob | 68px regular | no direct counterpart |
| 75 | `PanelVisibility` (GPUI) | `apps/native-gpui/src/ui/panel_visibility.rs:22` | 9 visibility flags (Rust) | see §4 | — |

---

## 2. Master Tailwind → pixel expansion key

Used everywhere below (consolidated from `research/01_TEXT.md:20`,
`research/02_SUBTITLES.md:24-70`, `research/03_EFFECT_CONTROLS.md:38-62`,
`research/08_MENUS_TOOLBARS.md:5`, `research/10_TIMELINE.md:113-137`).

| Class | px | Class | px |
|---|---|---|---|
| `p-0` | 0 | `px-0.5`/`py-0.5`/`gap-0.5` | 2 |
| `px-1`/`py-1`/`gap-1`/`p-1` | 4 | `px-1.5`/`py-1.5`/`gap-1.5`/`p-1.5` | 6 |
| `px-2`/`py-2`/`gap-2`/`p-2` | 8 | `px-2.5`/`py-2.5`/`h-2.5`/`w-2.5` | 10 |
| `px-3`/`py-3`/`gap-3` | 12 | `px-3.5`/`gap-3.5` | 14 |
| `px-4`/`py-4`/`p-4`/`gap-4` | 16 | `px-5`/`gap-6` | 20 / 24 |
| `w-2`/`h-2`/`w-3`/`h-3` | 8 / 12 | `w-3.5`/`h-3.5`/`w-4`/`h-4`/`w-4` | 14 / 16 |
| `h-5`/`w-5` | 20 | `h-6`/`w-6`/`h-7`/`w-7` | 24 / 28 |
| `h-8`/`w-8` | 32 | `h-9`/`w-10`/`w-12` | 36 / 40 / 48 |
| `w-14`/`w-16`/`w-20` | 56 / 64 / 80 | `w-28`/`w-32`/`w-44` | 112 / 128 / 176 |
| `w-60`/`w-64` | 240 / 256 | `h-0.5`/`h-px`/`h-1` | 2 / 1 / 4 |
| `h-4.5` (custom) | 18 | `h-7.5`/`w-7.5` (custom) | 30 |
| `text-[7px]`…`text-[14px]` | literal | `text-xs`/`text-sm` | 12 / 14 |
| `rounded-sm`/`rounded`/`rounded-md` | 2 / 4 / 6 | `rounded-lg`/`rounded-2xl` | 8 / 16 |
| `rounded-full` | 9999 | `z-[100]`/`z-[300]`/`z-[10000]` | literal z |
| `w-[52px]`/`w-[64px]`/`w-[72px]` | literal | `w-[280px]`/`w-[560px]` | literal |

Color tokens: accent `#A78BFA`, hover `#C4B2FF`, surfaces `#101014`/`#141419`/
`#17171C`/`#202027`, borders `#34343E`/`#2E2E37`, graph bg `#0D0E14`
(`research/03_EFFECT_CONTROLS.md:64-66`, `research/07_CONTROLS.md:736-765`).

---

## 3. Navbar, menus and side rails

### 3.1 `Navbar` — `features/editor/navbar.tsx:33-196`

- Root: `style={{display:"grid", gridTemplateColumns: isLargeScreen ? "320px 1fr 320px" : "1fr 1fr 1fr"}}`,
  class `studio-panel pointer-events-none relative z-[200] flex h-12 items-center border-b border-[rgba(255,255,255,0.05)] px-3`
  → 48 px tall, 12 px horizontal padding, z-index 200 (`research/08_MENUS_TOOLBARS.md:58-65`).
- **Left cluster** (`flex items-center gap-2`, 8 px): logo `<LogoIcons.editor/>` in
  `pointer-events-auto flex h-10 w-8 items-center justify-center rounded-md invert dark:invert-0`
  (40×32 px); title literal **"Octavius Studio"** in
  `text-[14px] font-semibold tracking-[-0.01em] text-foreground`; undo/redo ghost
  icons `<Icons.undo width={16}/>`, `<Icons.redo width={16}/>` shown only at `2xl`,
  `opacity-70`, disabled state `opacity-40 cursor-not-allowed`
  (`research/08_MENUS_TOOLBARS.md:67-80`).
- **Center**: `<MenuBar>` + `<div className="mx-2 h-5 w-px bg-border/60"/>`
  (8 px margin, 20 px tall) + workspace pill group
  `flex items-center rounded-md bg-card border border-border/60 p-0.5 gap-0.5`
  (2 px pad/gap). Four buttons, each
  `flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium rounded-md transition-colors`
  (6 px gap, 12 px/6 px pad, 12 px font), active `bg-primary/15 text-primary`.
  Order: **Edit** (`Pencil`), **Agenting** (`Sparkles`), **Color** (`Palette`),
  **Audio** (`AudioWaveform`), icons 14 px (`w-3.5 h-3.5`)
  (`research/08_MENUS_TOOLBARS.md:82-109`).
- **Right cluster**: VCS strip `bg-[#17171C] border border-[#34343E] rounded-md px-2 py-1 text-xs`
  with branch badge (`GitBranch h-3 w-3`, color from `vcsState.current_branch.color || "#4ECDC4"`),
  version pill `v{head_commit.sequence_number}`, saved/unsaved dot
  `h-1.5 w-1.5 rounded-full` (`bg-amber-400 animate-pulse` / `bg-emerald-400`),
  **Save Version** and **History** buttons, then **Agent X** (`agentx-btn h-8 px-3.5 text-xs`)
  and `<DownloadPopover/>` (`research/08_MENUS_TOOLBARS.md:111-151`).
- VCS polling every **5000 ms**; `Ctrl/Cmd+S` captures a JPEG thumbnail
  (`canvas[data-scope-source="gpu"]` fallback `canvas`, `toDataURL("image/jpeg", 0.7)`)
  and calls `nativeVcsClient.saveVersion({thumbnailBase64})`
  (`research/08_MENUS_TOOLBARS.md:50-56`).
- Interconnections: dispatches `setWorkspace(KEY)`,
  `setPanelVisible("videoScopes", true)`, `togglePanel("aiChat")`; opens
  `ConnectorExportModal`, `HistoryWorkspaceModal`, `SaveVersionDialog`;
  listens `opentconnectorexport` (`research/08_MENUS_TOOLBARS.md:146-196`).

### 3.2 `MenuBar` / `MenuDropdown` — `features/editor/menu-bar.tsx:200-424`

- 9 headers in order: **File, Edit, Clip, Sequence, Markers, Graphics & Titles,
  View, Window, Help** (`research/08_MENUS_TOOLBARS.md:200-204`).
- Header button: `px-2.5 py-1 text-[11px] whitespace-nowrap rounded-sm transition-colors select-none pointer-events-auto`
  (10 px/4 px pad, 11 px); open `bg-white/15 text-white`, closed
  `text-muted-foreground hover:bg-white/5 hover:text-foreground`
  (`:218-227`). Hover opens; right-click opens; outside `mousedown` closes.
- Dropdown: `absolute left-0 top-full z-[10000] mt-0.5 min-w-[260px] bg-popover border border-border rounded-md shadow-2xl py-1 animate-in fade-in duration-100`
  (2 px top margin, 260 px min width, 4 px vertical pad); submenu `left-full`
  `min-w-[220px]` (`:228-253`).
- `na = "Currently not available"` is the disabled tooltip
  (`menu-bar.tsx:217`). Checkmark slot `flex w-3 items-center justify-center`,
  `<Check className="h-3 w-3 text-primary" strokeWidth={2.2}/>`; submenu arrow
  `<ChevronRight className="w-3 h-3 opacity-60"/>` (`:20-26`).
- Menu trees recorded in full at `research/08_MENUS_TOOLBARS.md:255-404`
  (File 32 items, Edit 18, Clip 11, Sequence 9, Markers 9, Graphics & Titles 6,
  View 8, Window 13, Help 5). Representative exact strings: `New ▸`, `Open
  Project…` (`Ctrl+O`), `Save As…`, `Import…` (`Ctrl+I`),
  `Octavius → Premiere Pro…`, `Undo` (`Ctrl+Z`), `Redo` (`Ctrl+Shift+Z`),
  `Speed/Duration…` (`Ctrl+R`, **STUB**), `Nest…` (**STUB**), `Label ▸` with
  14 colors (`Aqua…None`), `Add Tracks…`, `Render Previews In-to-Out` (`Enter`),
  `Add Marker` (`M`), `Zoom In`/`Zoom Out` with `<ZoomIn size={13}/>` `<ZoomOut
  size={13}/>` (the only icon-bearing menu), `Source Monitor`, `Project Panel`,
  `Preview`, `Effect Controls`, `Keyframe Panel`, `Timeline`, `Video Scopes`,
  `Rotoscope Panel`, `Browser`, `Keyboard Shortcuts` (`Ctrl+Alt+K`).
- Find dialog: backdrop `fixed inset-0 z-[10060] flex items-start justify-center pt-20 bg-black/30`
  (80 px top), panel `w-[360px] p-3`, title **"Find Clips (Ctrl+F)"**, input
  `placeholder="Clip name…"`, buttons **Find / Next / Close**
  (`:414-423`). Enter cycles, Escape closes.

### 3.3 Vertical media rail — `features/editor/menu-list.tsx:466-498`

- 9 buttons: `uploads`/**Uploads**, `texts`/**Texts**, `videos`/**Videos**,
  `captions`/**Captions**, `images`/**Images**, `audios`/**Audio**,
  `transitions`/**Transitions**, `ai-voice`/**AI Voice**, `sfx`/**SFX**
  (`:468-477`).
- `MenuButton`: `flex items-center justify-center flex-none h-7.5 w-7.5 cursor-pointer rounded-sm transition-[color,background-color] duration-200`
  → **30×30 px**, active `bg-white/10 text-white`, inactive
  `text-muted-foreground hover:bg-white/5 hover:text-white`; tooltip
  `side="bottom" align="center" sideOffset={8}`, icon `width={20} height={20}`.
  `ariaLabel` is in the data but **never applied** (`:480-487`).
- Container `relative flex items-center py-2 px-2 bg-primary/7`, scroll
  `overflow-x-auto scrollbar-hidden! w-full`, inner `flex items-center gap-2 w-fit mx-auto px-4`.
  Fade overlays `w-8` (32 px) conditional on `scrollLeft` (`:488-493`).
- Click sets `activeMenuItem`, opens drawer on small / side panel on large.
  **No `<Drawer>` is rendered in this file** despite imports (`:494-497`).

### 3.4 `MenuListHorizontal` — `features/editor/menu-list-horizontal.tsx:501-516`

- 6 text buttons: **Text, Video, Captions, Images, Audio, Transitions**; icons
  declared but **not rendered**; `Button variant={isActive?"default":"ghost"} size="sm" className="text-muted-foreground"`.
- Container `flex h-12 items-center border-t overflow-hidden` (48 px), inner
  `flex items-center overflow-x-auto px-4 space-x-4` (16 px). Mobile `<Drawer>`
  **is** rendered with `max-h-[80vh] min-h-[340px]`, `DrawerTitle` "Menu Options".

### 3.5 `MediaToolbar` — `features/editor/media-toolbar.tsx:675-765`

- `ToolButton`: `flex items-center justify-center flex-none h-8 w-8 cursor-pointer rounded-lg border border-[rgba(255,255,255,0.06)] bg-[#1B1B22] text-[#9A9AA3] transition-[color,background-color,border-color] duration-200 shrink-0 hover:bg-[#25252D] hover:text-foreground`
  → **32×32 px**; active adds `!bg-[#292932] !text-foreground !border-[rgba(167,139,250,0.4)]`
  (`:677-682`).
- Strip `relative flex items-center gap-2 py-2 px-2 bg-[#0d0e0f]/95 border-b border-border/30 w-full`
  (8 px); inner `flex items-center gap-2 w-fit mx-auto px-4`.
- 10 buttons, icons all `w-3.5 h-3.5` (14 px): **Upload Media** (`Upload`),
  **Text** (`Type`), **Videos** (`VideoIcon`), **Captions** (`CaptionsIcon`),
  **Images** (`ImageIcon`), **Audio** (`Music`), **Snapshot** (`Camera`, **STUB**),
  **Volume** (`VolumeX`/`Volume1`/`Volume2`), **Waveform** (`AudioWaveform`),
  **Keyframes** (`Diamond`) (`:690-704`).
- Dropdowns: `absolute top-full left-1/2 -translate-x-1/2 mt-1 w-56 bg-card border rounded-md shadow-lg z-50 p-2`
  (4 px top, **224 px** wide, 8 px pad), titles **Videos/Images/Audio**, empty
  strings **"No videos uploaded"** / "No images uploaded" / "No audio uploaded",
  footers **Upload Video / Upload Image / Upload Audio** (`:706-722`).
- Volume slider portal: `role="slider"`, `aria-label="Clip volume"`, `aria-valuemin=0`,
  `aria-valuemax=200`, track `relative w-[3px] rounded-full` 96 px tall, 12 px
  vertex (`#F2F0F5`), `VOLUME_RANGE=200`, `VOLUME_TRACK_H=96`; keyboard Up/Down
  step 1 (Shift 10), Home 0, End 200; writes `setVolume` in one native+local batch
  (`:724-751`). Waveform popover `w-36` (144 px), text **"Waveform Meter"** +
  **"Real-time dB meter shown on the right side of the timeline"** + **"Meter
  visible"** + **"Hide Meter"** (`:753-761`).

### 3.6 Two editing tool rails

- **EditingToolbar** (`features/editor/editing-toolbar.tsx:769-805`): 8 tools,
  icons 16 px (`w-4 h-4`): `select`/MousePointer2/**Selection Tool** (V),
  `trackSelect`/List/**Track Select Forward** (A), `rippleEdit`/ArrowRightLeft/**Ripple
  Edit Tool** (B), `razor`/Scissors/**Razor Tool** (C), `pen`/Pen/**Pen Tool** (P),
  `rectangle`/Square/**Rectangle Tool** (R), `hand`/Hand/**Hand Tool** (H),
  `text`/Type/**Text Tool** (T). Rail `w-11` (44 px), buttons 32 px, separators
  `h-px w-5 bg-white/10 my-0.5` after index 4 and 6. Active tool from
  `ui.activeTool`; writes `setToolCommand(id)`. Text click also `doAddText`
  (creates text with font **Inter**). `t` adds text without selecting tool.
- **TimelineToolbar** (`features/editor/timeline-toolbar.tsx:809-842` and
  `research/10_TIMELINE.md:276-320`): 9 tools, icons 14 px (`w-3.5 h-3.5`):
  `select`/MousePointer2/**Selection** (V), `cut`/Scissors/**Cut** (C),
  `rippleEdit`/ArrowRightLeft/**Ripple Edit** (B), `trackSelect`/List/**Track
  Select** (A), `slip`/MoveHorizontal/**Slip** (Y), `pen`/Pen/**Pen** (P),
  `rectangle`/Square/**Rectangle** (R), `hand`/Hand/**Hand** (H), `text`/Type/**Text** (T).
  Container `flex bg-[#0E0E12] border-r border-[rgba(255,255,255,0.05)] h-full overflow-hidden`;
  buttons same 32 px active/inactive classes as above; `title = \`${label} (${shortcut})\``.
  Separator `w-6 h-px bg-border my-1` then **Delete** (`Trash2 w-3.5 h-3.5`,
  `title="Delete (Del)"`, disabled when no selection). Active tool is **local**
  state; text creates clip with font **Roboto** (deliberate difference from the
  editing toolbar's Inter).

### 3.7 Side-panel contents (`menu-item/*`)

Summarized verbatim at `research/08_MENUS_TOOLBARS.md:536-671`:

- **Audios**: search `POST /api/audio/music` (`limit:30`), 500 ms debounce,
  `placeholder="Search stock audios..."`, `pl-10`, ghost search button `h-6 w-6`,
  **"No music found"**, **Load More**.
- **Captions**: groups captions by `metadata.sourceUrl`; strings **"Add video or
  audio and generate captions automatically."**, **"Recognize speech in the selected
  video/audio and generate captions automatically."**, button **Generate** /
  **Generating...**; `transcribeMedia(url,"ES")` hard-codes Spanish.
- **Elements**: header **"Elements"** `text-sm font-medium`, **Adjustment Layer**
  (`Layers w-5 h-5`) and **Color Matte** (`Palette w-5 h-5`), subtitles
  **"Apply effects to all layers below"** / **"Solid color layer"**, filter chips
  **All/Stickers/Shapes**, four 64 px placeholder tiles; `ControlAllItems` returns `null`.
- **Images/Videos**: Pexels grids `grid-cols-2 gap-2 p-4 pt-2`, 6 skeleton tiles,
  hover overlay `bg-black/40` + `<PlusIcon className="h-6 w-6 text-white"/>`.
- **SFX**: largely STUB — add flow only `console.log`s via a module-local dispatch.
- **VoiceOver**: STUB — **"Generate AI voice over"**, `placeholder="type your script here"`,
  empty speaker `<div/>`, button **Generate Voice** always throws
  ("Please select a voice and text.").
- **Transitions**: grid `grid-template-columns:repeat(auto-fit,minmax(80px,1fr))`,
  70×70 tiles with label `text-[12px] capitalize`.

---

## 4. Panel visibility, tabs and shared contexts

### 4.1 `PanelVisibilityProvider` — `apps/editor-ui/src/features/editor/panel-visibility-context.tsx:8-238`

- `PanelVisibility` has exactly 9 flags: `sourceMonitor`, `projectPanel`,
  `effectControls`, `preview`, `keyframePanel`, `timeline`, `videoScopes`,
  `rotoscopePanel`, `aiChat` (`:8-18`).
- **Defaults** (`:20-30`): `sourceMonitor: true`, `projectPanel: true`,
  `effectControls: true`, `preview: true`, `keyframePanel: true`, `timeline: true`,
  `videoScopes: false`, `rotoscopePanel: false`, `aiChat: false`.
  → six panels open on load; scopes/rotoscope/AI hidden.
- `ANIMATED` set omits `aiChat` only (`:32-42`) — note this differs from the
  research list at `research/06_ANIMATIONS.md:148-150`, which also omits
  `rotoscopePanel`; **source is authoritative**.
- API: `togglePanel`, `setPanelVisible`, `togglePanelAnimated(panel, sourceEl?)`,
  `revealing` (`:44-61`, `:95-101`, `:103-207`). `togglePanelAnimated` runs the
  genie hide/show + FLIP sequence and exposes itself as
  `window.__panelToggleAnimated` for non-React callers (`:209-219`).
- Consumed by: navbar (workspace + AI/scopes), menu-bar Window menu (all 9),
  floating video scopes (`close()`), timeline rotoscope action
  (`research/05_SCOPES.md:48-51`, `research/10_TIMELINE.md:979-980`).
- GPUI counterpart `apps/native-gpui/src/ui/panel_visibility.rs:7` (`PanelKey`),
  `:22` (`PanelVisibility`), default impl at `:54`, `toggle` at `:100`.

### 4.2 `FullscreenProvider` / `PanelSelectionContext` — `layout/editor-context.tsx:4-65`

- `fullscreenPanel: string|null` and `selectedPanel: string|null`, both default
  `null` (`:4-26`, `:28-34`). Escape shortcut exits fullscreen (`:32-34`).
- `FLOATING_PANEL_IDS = {sidepanel, timeline, scene, source, project}` (`:47-53`).
- `getPanelExpansionLayer()` lazily creates `<div id="panel-expansion-layer">`
  appended to `document.body` (`:55-63`); `SidePanelPhase = "idle"|"expanding"|
  "expanded"|"collapsing"` (`:65`).

### 4.3 Tab stores / engines

- Editor tab selection lives in engine state `ui.activeMenuItem`, `ui.showMenuItem`,
  `ui.showControlItem`, `ui.activeToolboxItem` (`research/09_BACKEND.md:253`);
  menu rail writes it through `SET_LAYOUT` (`:190`). Subtitle tabs are **local**
  Radix `Tabs` with `defaultValue="edit"` (`features/editor/panels/subtitle-panel.tsx:54`).
- Every panel reads clips through `useEngineSelector` (`engine-provider.tsx:81-148`)
  and writes through `useEngineDispatch` → `dispatch-facade` → TS reducer **and**
  (in the Tauri shell) the Rust engine (`research/09_BACKEND.md:32-60`, `:258-303`).
  Rust is the sole writer of record under native authority (`:57-60`).

---

## 5. Monitors: Source + Program

- The Program monitor is hosted by `scene/scene.tsx`, `scene/monitor-grid.tsx`,
  `scene/board.tsx` and drawn by `scene/native-preview-surface.tsx`
  (`research/01_TEXT.md:584-586`, `research/09_BACKEND.md:476-492`).
- `native-preview-surface.tsx` reads `getWebGPUPreviewSnapshot()`
  (`player/webgpu-preview-state.ts`) and paints the frame delivered by the native
  WebGPU renderer. `player/native-preview.ts` reports
  `live | waiting | off | no-shell | failed` from status and frame freshness
  (`research/01_TEXT.md:585`).
- Two pixel paths: **A** PNG event `octavius://preview-frame`
  (payload `png_base64`, bare base64, `installNativePreview` generation guard) and
  **B** WebGPU zero-copy stream (`octavius_preview_attach_stream`, fence by
  `(context_id, sequence)`, ack `octavius_preview_ack`) (`research/09_BACKEND.md:476-488`).
- Readback for scopes/AI: `octavius_preview_readback()` returns
  `rgba_base64` + `sequence` so "scopes frame N == monitor frame N"
  (`:490-492`).
- Scene chrome further includes `scene/scale-control.tsx`,
  `scene/preview-transport.tsx`, `scene/preview-quality-control.tsx`,
  `scene/display-mode-control.tsx`, `scene/guides/GuideLayer.tsx`,
  `scene/guides/GuidesPopover.tsx`, `scene/interactions.tsx`, `scene/droppable.tsx`,
  `scene/empty.tsx` (source glob under `features/editor/scene/`). These are the
  monitor's overlay controls; GPUI counterpart is `shell.rs`/`video_surface.rs`
  (plan:37).

---

## 6. Media / Project panel

- `features/editor/panels/project-panel.tsx` — the project bin; mounted when
  `panelVisibility.projectPanel` is true (default true, §4.1). GPUI counterpart
  `apps/native-gpui/src/ui/media_panel.rs:155` (`render_media_empty_state`).
- `features/editor/panels/source-control-panel.tsx` — source monitor panel,
  counterpart `ui/panels.rs:195` (source monitor row, plan:38).
- `components/uploads/uploads.tsx` (306 lines) — upload list used by the
  `uploads` menu item (`research/08_MENUS_TOOLBARS.md:525`), backed by
  `store/upload-store.ts` (1181 lines).
- `media-toolbar` (§3.5) and the 9 menu-item side panels (§3.7) together form the
  media/project workspace. GPUI consolidates these into `ui/media_panel.rs`
  (`render_media_tabs` `:12`, `render_media_toolbar` `:62`, `render_create_new_footer`
  `:213`, `render_effects_catalogue` `:286`).

---

## 7. Effect Controls panel

### 7.1 Container — `features/editor/panels/effect-controls-panel.tsx:70-79` + `effect-controls/effect-controls-inner.tsx:202-294`

- The exported `EffectControlsPanel` is only a re-export façade:
  `export const EffectControlsPanel: React.FC = EffectControlsInner;`
  (`:77-79`). `useEffectParamCoalescedGesture` and `finiteControlValue` also
  re-exported (`:70-76`).
- **Empty state** (no active clip), verbatim
  (`research/03_EFFECT_CONTROLS.md:238-247`):
  `<div className="flex flex-col items-center justify-center h-full text-muted-foreground text-[9px] gap-1 px-2 text-center"><Clock className="w-4 h-4 opacity-40"/><p>Select a clip to see properties</p></div>`
  → 9 px text, 4 px gap, 8 px side padding, `Clock` 16 px @0.4 opacity,
  exact string **"Select a clip to see properties"**.
- Populated root: `className="flex flex-col h-full overflow-hidden"`,
  inline `style={{color:"var(--pc-text-secondary)", fontSize:"10px", gap:"2px",
  lineHeight:"12px", padding:"0px 8px"}}` (`:249-255`).
- Header: `flex items-center justify-between px-1.5 py-1.5 border-b border-border/35 shrink-0 min-w-0`
  (6 px pad, 35 % bottom border); name `text-[10px] font-medium truncate flex-1 min-w-0`,
  title fallback **"Clip"**; type badge `text-[9px] font-medium text-muted-foreground border border-border/40 rounded px-1.5 py-0.5 shrink-0 ml-1.5`
  (uppercase clip type) (`:257-267`).
- Scroll body `flex-1 overflow-y-auto overflow-x-hidden no-scrollbar` (`:269-273`).
- **Section order** (conditional, `:275-294`): 1 ColormatteSection (only
  `type==="colormatte"`, open), 2 MotionSection (`!isAudioClip`, open),
  3 OpacitySection (`!isAudioClip`, open; nested Time Remapping closed),
  4 AdjustmentsSection (video/image/adjustment/colormatte, **closed**),
  5 AudioSection (video/audio, open), 6 CropSection (same as Adjustments,
  **closed**), 7 AppliedEffectsSection (video/image/adjustment/audio, open),
  8 ClipInfoSection (always, **closed**).
- Writes: `dispatchEdit` → `UPDATE_CLIP {details:{[property]:safeValue}}` per
  selected id; `handleVolumeChange` also calls `syncAudioClipVolume`;
  `handleAdjustment` dispatches `details[key]` + resynced `appliedEffects`
  (`:213-231`). `details = activeClip?.details ?? {}`; `clipLocalTime =
  max(0, currentTimeMs - from)` (`:232-235`).

### 7.2 `PropertyRow` — the live workhorse — `effect-controls-panel.tsx:90-155`

Verbatim root: `flex items-center gap-1.5 px-2 py-1 hover:bg-[rgba(255,255,255,0.025)] rounded-md group transition-colors`
→ 6 px gap, 8 px/4 px pad, 2.5 % white hover, 6 px radius (`research/03_EFFECT_CONTROLS.md:90-95`).

Children in order:
1. `<ParamStopwatch>` 18×18 px (§7.7), props `atPlayhead`, `animated`, `onAdd`,
   `onRemove` (`:99-101`).
2. Label `text-[10px] font-normal tracking-wide text-muted-foreground/80 w-[72px] flex-none truncate`
   → 10 px, 0.025 em tracking, **72 px fixed** (`:102-105`).
3. Slider wrapper `flex-1 min-w-0`; `<Slider className="h-0.5">` (2 px track;
   delegated Studio style: 3 px inner track, 9 px thumb, `#A78BFA` range/border,
   `#1B1430` thumb fill) (`:106-117`).
4. `<NumericField className="w-[52px] flex-none justify-end">` → **52 px** box,
   value from `finiteControlValue({raw:localValue, defaultValue:
   PROPERTY_DEFAULTS[property] ?? value, min, max})` (`:118-123`).
5. Unit span only if `unit`: `text-[9px] text-muted-foreground/80 w-6 shrink-0`
   → 9 px, **24 px** (`:124-125`).
6. Reset button `opacity-0 group-hover:opacity-100 transition-opacity text-muted-foreground hover:text-white shrink-0`,
   `title="Reset to default"`, icon `<RotateCcw className="w-2 h-2"/>` 8×8 px
   (`:126-129`).

Geometry triple: **label 72 / slider 2px-high flex-1 / numeric 52 / unit 24 /
reset 8 px hover-revealed** (`:131-132`).
State/handlers: rAF-throttled `onChange` (cancel pending frame, flush latest);
`autoKeyframe(v)` adds a KF when the property is animated; `handleReset` sets
`PROPERTY_DEFAULTS[property]` but **does not clear keyframe tracks**;
`currentTimeMs` prop is accepted but unused (`:134-157`). `frameBlend` has no
default → reset sets `undefined` (`:977-979`).
GPUI counterpart `ui/effect_controls.rs:113` (`render_property_row`).

### 7.3 `EffectParamRangeControl` — `effect-controls-panel.tsx:159-172`

Fragment: `<Slider className="flex-1 h-1">` (4 px), `<NumericField className="w-[52px] flex-none justify-end">`,
reset button `text-muted-foreground/50 hover:text-white opacity-0 group-hover:opacity-100 transition-opacity w-4 shrink-0`
(16 px slot) with `<RotateCcw className="w-2 h-2"/>` 8 px. `shown = draft ?? value`;
external value change clears draft (`:170-172`).

### 7.4 Section geometry (`research/03_EFFECT_CONTROLS.md`)

- **ColormatteSection** (`motion-section.tsx:299-305`): `<div className="flex items-center gap-2 px-3 py-2">`
  (8 px gap, 12 px/8 px pad), native `<input type="color">` `w-10 h-8 rounded border border-border/40 cursor-pointer bg-transparent`
  (40×32 px), `<Input>` `flex-1 h-8 text-xs font-mono`. Default color `#3B82F6`.
- **MotionSection** (`:307-320`): six rows, all `step=1`, `currentTimeMs=clipLocalTime`:
  Position X (`positionX`, `-4000…4000`, px), Position Y (`positionY`, -4000…4000, px),
  Scale (`scale`, 1…500, `%`), Rotation (`rotation`, -360…360, `°`),
  Anchor X/Y (`anchorX`/`anchorY`, 0…100, `%`). Writes dispatch both `details` and
  transform (e.g. scale `v/100` to `scaleX`/`scaleY`).
- **OpacitySection** (`:324-391`): Opacity row 0…100 `%` with `v/100` normalized;
  mask block `mt-2 pt-2 border-t border-border/30` (8 px) hosting `<MaskEditor>`
  with `masks`, `blendMode || "normal"`, canvas dims, `onEnterDrawingMode`;
  nested **Time Remapping** (`defaultOpen={false}`) with Speed `timeRemap`
  0…1000 `%` default 100 (emits **TRIM_CLIP** with recomputed display) and
  Frame Blend `frameBlend` 0…100 `%` default 0; **Reverse Playback** checkbox
  (`flex items-center justify-between px-2 py-1 text-xs`, exact string).
- **AdjustmentsSection** (`:397-408`): Blur 0…100 (no unit), Brightness/Contrast/
  Saturation 0…200 `%`, all default 100 except blur 0; each routed through
  `handleAdjustment` (syncs `appliedEffects`).
- **AudioSection** (`:410-413`): Volume 0…200 `%` default 100.
- **CropSection** (`:415-425`): Left/Right/Top/Bottom `cropLeft/Right/Top/Bottom`,
  0…100 `%` default 0.
- **ClipInfoSection** (`:908-918`): `px-3 py-2 space-y-1 text-xs text-muted-foreground`,
  four `flex justify-between` rows: **Type**, **Duration** (`X.XXs` or `—`),
  **Timeline In**, **Timeline Out**.

### 7.5 Applied effects — `applied-effect-row.tsx:525-696`, `sections/applied-effects-section.tsx:429-522`

- Section title `Applied Effects (N)`, `defaultOpen`. BYPASS button
  `inline-flex items-center gap-1 text-[9px] font-medium px-1.5 h-5 rounded border transition-colors cursor-pointer`
  → 6 px/20 px/9 px; icon `<Zap className="w-2.5 h-2.5" strokeWidth={2}/>` 10 px;
  labels **BYPASSED** / **BYPASS**, titles **"Enable all effects"** /
  **"Bypass all effects"**. `allBypassed` derived from every `params.__muted===true` (`:431-457`).
- Empty state: `px-1.5 py-1 text-[8px] text-muted-foreground` with strings
  **"No effects applied. Drag effects from the Effects tab or use keyboard shortcuts."**
  and **"Ctrl+Shift+C = Copy | Ctrl+Shift+V = Paste"** (7 px, 60 % opacity)
  (`:480-489`).
- `AppliedEffectRow` expanded by default (`useState(false)` for `collapsed`);
  three render branches: audio card, custom panel (`renderCustomEffectPanel` maps
  `lumetri-color`, `asc-cdl`, `color-balance`, `tint`, `extract`, `camera-blur`,
  `gaussian-blur`, `directional-blur`, `reduce-interlace-flicker`, `unsharp-mask`),
  generic `<StudioEffectCard>` (`:563-572`, `:700-724`).
- Generic card: `mx-1 my-1 overflow-hidden rounded-md border border-white/[0.05] bg-white/[0.02]`
  (4 px margin, 6 px radius), header `flex h-8 items-center gap-1 border-b border-white/[0.04] pr-1`
  (32 px); chevrons `h-3.5 w-3.5` 14 px strokeWidth 1.8, labels **"Expand effect"**
  / **"Collapse effect"**; inline lightning/reset SVGs 14 px; enable label **"Bypass
  effect"**/**"Enable effect"**; reset **"Reset parameters"** (`:574-611`).
- Param rows: `flex items-center gap-1 group` (4 px); stopwatch 18 px or 12 px
  spacer; label `text-[9px] text-muted-foreground/70 w-14 shrink-0` (56 px);
  controls by type — range (slider 4 px/numeric 52 px/reset 16 px), color, select
  (`text-[9px] … rounded px-1 py-0.5 flex-1`), toggle (`w-8 h-4 rounded-full`,
  knob `w-3 h-3` translated `translate-x-4`=16 px), text (`flex-1 h-5 text-[10px] px-1.5 py-0 bg-zinc-900/60`)
  (`:613-656`).
- Presets row: label **"Preset"** 56 px, select with first option **"Select..."**,
  title **"Applied: <name>"** / **"Choose a starting point"**, clear `×` with title
  **"Clear applied preset (keeps current values)"** (`:660-687`). Advanced controls
  `Advanced (N)` default **closed** (`:689-691`).
- Per-effect writes: `UPDATE_EFFECT {clipId, effectId, params}` (strip `__preset`,
  `setEffectParamValue`, 3-decimal `pvLog`), audio sync via
  `syncAudioEffectParam`, auto-keyframe (`:539-561`, `:985-1004`).
- **EffectContextMenu** (`:811-832`): portal to `document.body`, backdrop
  `fixed inset-0 z-[10001]`, menu `fixed z-[10002] min-w-[120px] rounded-md border bg-popover p-1 shadow-md`;
  entries (buttons `flex w-full items-center gap-2 rounded px-2 py-1.5 text-sm hover:bg-accent`)
  **Cut** (`Scissors h-4 w-4` 16 px), **Copy** (`Copy`), **Paste** (`Clipboard`,
  dimmed when no clipboard), separator `my-1 h-px bg-border`, **Delete**
  (`Trash2`, `hover:bg-red-500/20 text-red-500`). Escape closes.
- `AppliedEffectsContextMenu` is a **no-op wrapper** `<div className="effects-list">`
  (`:834-837`). `SimpleEffectList` arrow buttons `p-0.5 hover:bg-white/10 rounded`,
  icons `ChevronUp`/`ChevronDown` 12 px, content `pl-8` 32 px (`:801-809`).
- Keyboard: `Ctrl+Shift+C` copy all, `Ctrl+Shift+V` paste (`:476-478`).

### 7.6 Numeric value model — `PROPERTY_DEFAULTS` — `research/03_EFFECT_CONTROLS.md:950-979`

`opacity` 100 (0–100, %), `positionX/Y` 0 (-4000…4000, px), `scale/scaleX/scaleY`
100 (1…500, %), `rotation` 0 (-360…360, °), `anchorX/Y` 50 (0–100, %), `volume`
100 (0–200, %), `blur` 0 (0–100), `brightness/contrast/saturation` 100 (0–200, %),
`crop*` 0 (0–100, %), `timeRemap` 100 (0–1000, %). `frameBlend` absent from registry.

### 7.7 `ParamStopwatch` — `effect-keyframe-control.tsx:268-334` (`research/07_CONTROLS.md:331-358`)

18×18 px `w-[18px] h-[18px] … rounded-[4px]`; `Diamond w-[9px] h-[9px]`
9 px, filled iff a keyframe is within `kfEpsilon(fps)=max(8, 1000/fps/2)` ms.
States/colors and titles at `research/03_EFFECT_CONTROLS.md:174-188`:
at-playhead `text-[#A78BFA] … bg-[#A78BFA]/10`, title **"Keyframe at playhead —
click to remove"**; animated `text-[#A78BFA]/60`, title **"Animated — click to add
keyframe at playhead"**; idle `text-white/25`, title **"Enable keyframing — click
to add first keyframe"**; disabled `opacity-40 pointer-events-none`. Single click
debounced 220 ms then toggles; double-click removes; both stop propagation so
panel fullscreen is not triggered.

### 7.8 GPUI counterpart

`apps/native-gpui/src/ui/effect_controls.rs`: `render_effect_tabs` (`:11`),
`render_empty_state` (`:47`), `render_section_header` (`:81`),
`render_property_row` (`:113`). Panel plan marks Effect Controls "partial"
(`21_PANEL_BY_PANEL_PLAN.md:46`).

---

## 8. Text tab

### 8.1 `TextPropertiesPanel` — `features/editor/panels/text-properties-panel.tsx:26-201`

Reads `selectActiveClip`, `selectSelection`, all clips (`:27-29`); for multi-selection
`activeClip = clip ?? allClips[selection[0]]` (`:32`); `selectedClipIds = selection
or [clipId]` (`:36`). Dead locals: `rotoscopeSubject`, `sendBehind` (`:33-34`)
and dead imports `setTextBehindRotoscopeSubject`, `Switch`, all `Tooltip*`,
`AlertTriangle`, `Scissors` (`:5-16`) — **no rotoscope toggle is rendered**.

Three render branches:
1. **Empty** (`:104-110`): `flex flex-col items-center justify-center h-full text-muted-foreground text-[9px] gap-1 px-2 text-center`, `<Clock className="w-4 h-4 opacity-40"/>`, **"Select a text or caption clip"**.
2. **Caption** (`:116-134`): header `px-1.5 py-1.5 border-b border-border/35`, name `text-[10px] font-medium truncate max-w-[80px]` (fallback **"Subtitle"**), type `text-[8px]` uppercase (e.g. **CAPTION**); body **"Subtitle / caption layers are edited in the Subtitle tab."**
3. **Text** (`:138-197`): root `flex flex-col h-full overflow-hidden text-foreground text-[10px] gap-[2px] leading-[12px] px-[4px]`; same header, multi title `N clips` else name fallback **"Text"**; scroll `flex-1 overflow-y-auto overflow-x-hidden no-scrollbar`; 8 sections in order **TextSection → PresetsSection → FormatSection → ColorsSection → EffectsSection → BackgroundSection → TransformSection → AnimationsSection** (`:155-195`; matches `research/01_TEXT.md:110`).

Writes: `dispatchEdit` (`:48-92`) → `UPDATE_CLIP {details:{[property]:safeValue}}`;
`effects` merged via `mergeEffects` to preserve shadow/glow/stroke/outline (`:67-81`);
object patch form dispatches one `UPDATE_CLIP` with the whole patch (`:52-58`);
NaN numbers sanitized to 0 (`:60-63`). `handleTransform` → `updateTransform`
(`:94-102`). GPUI counterpart `ui/text_tab.rs:8`.

### 8.2 `TextSection` ("Edit") — `research/01_TEXT.md:116-246`

- `isOpen = useState(true)` → **open by default**. Header button
  `flex items-center gap-1 w-full px-1.5 py-1 text-[10px] font-medium text-muted-foreground hover:text-white transition-colors cursor-pointer`
  (4 px gap, 6 px/4 px pad); chevrons `w-2 h-2` 8 px; label **"Edit"**; body
  `pb-1 px-1.5` (4 px/6 px) (`:149-163`).
- **Text Box** row `flex flex-col gap-1.5 py-1 hover:bg-white/5 rounded group` (6 px gap, 4 px py);
  label `text-[10px]` **"Text Box"**; counter `text-[8px] tabular-nums text-muted-foreground/50`
  `${len} characters`; expand button `h-4 w-4` 16 px, title **"Expand editor"** /
  **"Collapse editor"**, icons `ChevronDown h-3 w-3` / `ChevronRight h-3 w-3 -rotate-90`
  (12 px, -90°) (`:165-179`).
- Textarea: `resize-none border border-white/[0.06] bg-[#1C1C21] px-2 py-1.5 text-[11px] leading-4 transition-colors focus-visible:border-[rgba(167,139,250,0.5)] focus-visible:ring-0`,
  min-height **84 px** collapsed / **180 px** expanded (`min-h-[84px]`/`min-h-[180px]`),
  placeholder **"Enter text"**. `onChange` calls `retokenizeCaptionText` then fires
  **three** writes: `text`, `words`, `lineBreaks` (`:180-199`).
- **Font row**: label **"Font"** `w-12` 48 px; trigger `h-7 w-full … rounded-md border border-white/[0.06] bg-[#202027] px-2 text-[11px] text-white/85`
  (28 px, 6 px radius, bg `#202027`) showing `currentFontName` default **"Inter
  Variable"** + `ChevronDown w-2 h-2` 8 px. Popover `z-[300] w-64 p-0` (256 px);
  search `<Input placeholder="Search fonts..." className="h-6 text-[10px] pl-6">`
  with `<Search className="absolute left-2 top-1/2 -translate-y-1/2 w-3 h-3">`
  12 px; category chips `h-5 px-2 text-[9px]`; list `max-h-[320px] overflow-y-auto`;
  font row `flex items-center gap-2 px-2 py-1`; swatch `w-[72px] h-8` (72×32 px)
  showing **"AaBbCcDd"**; name `text-[11px]`; category `text-[8px]`; star button
  `<Star className="h-3.5 w-3.5" strokeWidth={1.8}>` 14 px, filled `#A78BFA` when
  favorite, aria-labels **"Add to favorites"**/**"Remove from favorites"**
  (`:201-212`).
- **Weight row**: 9 options `"100"…"900"`, rows `h-6 text-[10px]` 24 px, popover
  `z-[300] w-28` 112 px (`:214-218`). **Face row**: options from
  `activeFontDef.weights × {regular, italic}`, popover `z-[300] w-44 p-0 max-h-72`
  (176 px wide, 288 px tall), active row `bg-emerald-500/15 text-emerald-300`,
  `<Check className="h-2.5 w-2.5" strokeWidth={2.2}>` 10 px (`:220-226`).
- **Size row**: label **"Size"**; minus `<Button className="h-7 w-7 p-0">` 28 px
  `<Minus className="h-3 w-3"/>` 12 px → `max(1, fontSize-1)`;
  `<NumericField className="w-[64px] flex-none justify-end" value={...||120} min={1} max={1000} step={1} unit="px">`
  64 px; plus button → `fontSize+1` (no upper clamp). Slider row
  `<Slider min={8} max={200} step={1} className="flex-1 h-0.5">` 2 px track —
  **numeric range 1–1000 differs from slider 8–200** (`:228-235`).
- **Presets/Treatments** (`showQuickStyles`, default true; subtitle panel passes false):
  presets grid `grid grid-cols-3 gap-1`, treatments `flex flex-wrap gap-1`;
  buttons `h-7 rounded-[5px] border px-1.5 text-[10px] font-medium` (28 px, 5 px
  radius); active `border-[rgba(167,139,250,0.55)] bg-[rgba(167,139,250,0.14)] text-white`,
  inactive `border-white/[0.06] bg-white/[0.03] text-white/65 …`. Chips:
  **Title, Heading, Subtitle, Body, Impact, Elegant** and **Bold White, Uppercase,
  Glow Border, Yellow Highlight, Red Border** with exact color/weight/effect
  patches (`:237-243`, `:120-137`).
- Icons: `ChevronDown`/`ChevronRight` 8/12 px, `Search` 12, `Star` 14 (sw1.8),
  `Minus`/`Plus` 12, `Check` 10 (sw2.2) (`:245-246`).

### 8.3 Other Text-tab sections

- **FormatSection** (`format-section.tsx`, `research/01_TEXT.md:305-375`):
  `<SectionShell title="Format" defaultOpen>` → open. Rows use
  `flex items-center gap-1 py-0.5 hover:bg-white/5 rounded group`, label `w-12` 48 px.
  Style row `ToggleGroup type="multiple" grid grid-cols-2 gap-1`, items
  `h-6 px-2` 24 px with `<Bold className="w-3 h-3"/>` / `<Italic/>` 12 px →
  `fontWeight "700"/"400"`, `fontStyle "italic"/"normal"`. Decor row `Underline`/
  `Strikethrough` 12 px → `textDecoration` joined or `"none"`. Align row
  `type="single" grid grid-cols-3`, `<AlignLeft/AlignCenter/AlignRight>` 12 px,
  default `"center"`. Case popover `z-[300] w-32` 128 px, options **"As Typed"**,
  `uppercase`, `lowercase`, `capitalize`, rows `h-6 text-[10px]`; `ChevronDown` 8 px.
- **SpacingSection** (`spacing-section.tsx:12`, `research/01_TEXT.md:379-402`):
  `title: "Spacing"` with **no `defaultOpen`** → **closed** (source verified).
  Fields: Letter `letterSpacing` -5…20 step .1 default 0 (`"${v}px"`),
  Word `wordSpacing` -5…20 step .1 default 0 (`"${v}px"`),
  Line H `lineHeight` .5…3 step .1 default 1.5 (`String(v)`; `"normal"` reads as 1.5).
- **LayoutSection** (`layout-section.tsx:68`, `research/01_TEXT.md:406-436`):
  `<SectionShell title="Layout" defaultOpen>` → open. Mode `<select className="h-6 w-full text-[10px] bg-zinc-900 border border-border/40 rounded px-1">`
  → **Straight/Break** default straight. Power button (word selection only) text
  **`"Power ?"`** (source `:106`) and **"Set Power"**; note research
  `02_SUBTITLES.md:728` says `"Power ★"` — **source wins**. When Break: Break select
  **Centre/Splash** default centre; switches **"Isolate Power Word"** (default true),
  **"Balance Lines"** (default true); **Power Size** `min 40 max 100 step 1 unit %`
  default 60 (`breakRowScale=0.6`). All writes → `wordBehavior` (or `words`).
- **AppearanceSection / "Styling"** (`appearance-section.tsx`, `research/01_TEXT.md:440-545`):
  `useState(false)` → **closed**, and **not rendered** by `text-properties-panel.tsx`
  (research `:561`). Rows in order with exact models: Fill (`#ffffff`), Gradient
  (`Off|linear|radial`, type buttons Linear/Radial, Color A/B, Angle 0–360 step 1 `°`
  default 90), Stroke (toggle forces ≥2 px; Width 0–48 step 1), Shadow (On/Off;
  x/y -60…60, blur 0–120 step 1), Inner (On/Off only), Glow (Blur slider 0–50 /
  numeric 0–100 default 18; **Alpha slider 0–100 / numeric 0–1 step .01 precision 2
  default 70 — a deliberate mismatch**), BG (transparent→`#000000`; Curve 0–100 px),
  Opacity 0–100 `%` default 100 (routes to `onOpacityChange`). `ColorRow` popover
  `z-[300] w-[280px] p-4`, header `w-[266px] text-sm font-bold`, `<X className="h-4 w-4"/>`,
  footer **Cancel** (`bg-zinc-800`) / **OK** (`bg-blue-600`), both `px-3 py-1 text-[10px]`.
  Transparent checkerboard `repeating-conic-gradient(#808080 0% 25%, transparent 0% 50%) 50% / 8px 8px`.
- **TransformSection (legacy)** (`research/03_EFFECT_CONTROLS.md:841-905`):
  `useState(false)` → closed; Position presets **Top/Center/Bottom** using
  `offsetRatio {top:-0.4, center:0, bottom:0.3}` × canvas height (1080); six rows
  X/Y (-4000…4000 px), Scale (1…500 %), Rotation (-360…360 °), Anchor X/Y (0…100 %).
  Legacy `PropertyRow` geometry **label 48 / slider 2 / numeric 52 / unit 12 / reset 8 px**.

---

## 9. Subtitle tabs

### 9.1 `SubtitlePanel` — `features/editor/panels/subtitle-panel.tsx:15-123`

- Empty state (`:39-46`): same `Clock` 16 px @0.4 + 9 px centered block; exact
  **"Select a caption clip to edit subtitles"**. No tabs render.
- Populated root `flex flex-col h-full min-h-0 overflow-hidden`; `<Tabs defaultValue="edit" className="flex flex-col h-full">`.
  `TabsList` `studio-tabbar flex-none px-3 justify-start gap-0 h-auto border-b border-[rgba(255,255,255,0.05)] rounded-none bg-transparent shrink-0`.
  Three triggers `text-[11px] h-9 px-4 rounded-none font-medium`: **Edit** (`edit`,
  default), **Animations** (`animations`), **Presets** (`presets`) (`:52-74`).
- Edit tab inner div inline style `color:"#d2c4b3", fontSize:"10px", gap:"0px",
  letterSpacing:"0", lineHeight:"12px", padding:"0px 0px"`; header
  `flex items-center justify-between px-3 py-1.5 border-b border-[rgba(255,255,255,0.04)] shrink-0`,
  name `text-[10px] font-medium truncate max-w-[80px]` → `N captions` or fallback
  **"Subtitle"**, type span **"SUBTITLE"** `text-[8px]` (`:75-105`).
- `captionClipIds` selection order: selected captions → active caption → all
  captions (`:21-37`); `clipDetails = firstClip.details || {}` (`:50`).
- No commands dispatched in this file (only selectors).

### 9.2 `SubtitleEditPanel` — `research/02_SUBTITLES.md:144-251`

- `ScrollArea flex-1 overflow-y-auto overflow-x-hidden no-scrollbar` → inner
  `flex flex-col gap-1 py-1` (4 px gap/pad). Selection state starts
  `{type:"caption", wordIndices:[]}`; three `useEffect`s clamp on multi-edit,
  template change, and word-count change (`:146-157`).
- Section order: **Text(+Caption Preview), Transform, Layout, Format, Colors,
  Background, Spacing, Effects** (`:194-198`). `TextSection` receives
  `showQuickStyles={false}` and `beforeContent` = block
  `border-b border-border/30 pb-2 mb-1` with label row **"Caption Preview"**
  (`px-1.5 py-1 text-[10px] font-medium text-muted-foreground`) wrapping
  `<CaptionPreview>` (`:170-192`).
- Writes: `updateProp` (string key or patch), `dispatchToAll`,
  `dispatchToAllTransform`, `handleTransform`, `handleOpacity` (÷100, clamp 0–1).
  Per-word map table at `:227-251` (`color→wordColors`, `fontWeight→wordWeights`,
  `fontSize→wordSizes`, `textAlign→wordTextAligns`, `textGradient→wordGradients`,
  `transform.x→wordXs`, box keys → `wordBackgrounds`, effects → `wordShadows/
  wordGlows/wordStrokes/wordOutlines`). `resolvedDetails` overlays first selected
  word's values. Commands: `updateDetails`/`updateTransform` → `UPDATE_CLIP`,
  `selectClip` → `SET_SELECTION`, `setPlayhead` → `SET_PLAYHEAD`.

### 9.3 `CaptionPreview` — `research/02_SUBTITLES.md:255-417`

- Stage `relative w-full rounded flex items-center justify-center`, inline
  `padding:"12px"`, `backgroundColor:"#171a21"`, `tabIndex=0`; Escape clears
  selection (`:265-274`). Fixed reference `PREVIEW_CAPTION_WIDTH=800`,
  `scale=min(1, containerWidth/800)`, `scaledFontSize=round(fontSize*scale)`
  (`:258-263`); fit-to-panel `fitScale=min(1, availW/neededW)` applied as
  `transform: scale(fitScale)` with `transformOrigin:"center center"` (`:279-282`).
- `panelMinHeight = max(120, min(200, contentNeededHeight))` (`:275-278`).
- Text block: when caption-level selected, `outline:"2px solid #4ea1ff"`,
  `borderRadius:"6px"`; align → `alignItems` center/flex-end/flex-start (`:311-328`).
- Word spans: 1 px solid `#4ea1ff` border when selected, radius 4 px, per-word
  font/color/gradient/shadow/stroke/box-background overrides (`:344-369`).
- Empty placeholder **"Caption preview"** in `text-zinc-400` (`:406-416`).
- Gutter button `cursor-pointer bg-transparent border-l-2 border-transparent hover:border-white/20`,
  inline `left:-20px, width:16px, padding:0 4px`, aria-label **"Select line N"** (`:302-309`).

### 9.4 `CaptionReviewPanel` — `research/02_SUBTITLES.md:420-513`

- Header **"Review (N)"** `text-[10px] font-medium text-zinc-400`; list
  `flex flex-col gap-1.5 p-2`; returns `null` when empty (`:422-440`).
- Row border active `border-blue-500/60 bg-blue-500/10 ring-1 ring-blue-500/30`,
  inactive `border-border/20 bg-white/[0.02] hover:bg-white/[0.05]`; time buttons
  8 px mono, titles **"Seek to start"**/**"Seek to end"**, separator `→`, fallback
  **"Empty caption"**, keyword color `isKeywordColor||activeColor||"#FFD700"` gold,
  weight 800 (`:442-503`).
- Commands: `selectClip` → `SET_SELECTION`, `setPlayhead` → `SET_PLAYHEAD`;
  no Lucide icons (`:505-513`).

### 9.5 Supporting subtitle sections

- **CaptionSettingsSection** (`caption-settings-section.tsx`, `research/01_TEXT.md:517-556`):
  `isOpen=true` (open) but **not imported** by the active editor. Four rows:
  **Lines** [1..5] default 2, **Words** Auto/`1`/`2` default `punctuationOrPause`,
  **Show** page/line/word default page, **Anim** none/fade/scale/slide default none;
  buttons `h-5 px-1 text-[9px]` 20 px.
- **CaptionColorsSection** (`caption-colors-section.tsx`, `research/02_SUBTITLES.md:560-622`):
  `isOpen=false` (closed), also dead. Four ColorRows **Appeared** (`#ffffff`),
  **Active** (`#ffffff`), **Fill** (`#ffffff`), **Emphasize** (`transparent`);
  popover `z-[300] w-[280px] p-4`, header `text-sm font-bold` + `X h-4 w-4`,
  `ColorPicker` live (no OK/Cancel).
- **Utils** `caption-text.ts` (retokenize, NaN for new words) and `per-word-effects.ts`
  (`normalizeEffectLayers`, `resolvePerWordEffect`, `applyEffectMaster`, `mergeEffects`)
  at `research/02_SUBTITLES.md:626-655`.
- GPUI counterparts: `ui/subtitle_tab.rs:8` (`render_subtitle_tab`,
  `render_recording_tab` `:133`), `ui/subtitle_catalog.rs:8/31` (cards),
  `:70` (animation grid), `:150` (presets grid). Plan marks "not implemented"
  (`21_PANEL_BY_PANEL_PLAN.md:48`).

---

## 10. Transitions, keyframes and curve

### 10.1 Transitions

- React: `features/editor/panels/transition-panel.tsx`, catalog
  `data/transitions.ts` (124 lines), `data/adopted-transitions/*` (inventory:417-425),
  `data/video-transitions/{transitions-base,transitions-extended}.ts` (443+228 lines).
  Gallery tiles 70×70 px with `text-[12px] capitalize` labels
  (`research/08_MENUS_TOOLBARS.md:641-649`). Timeline transition rendering math:
  `visualWidth = max(durationMs*pixelsPerMs, 8)`, top `trackTop+clipHeight*0.2`,
  height `clipHeight*0.6`, label `text-[8px]`, resize handles `w-1` (4 px),
  min duration on resize **100 ms** (`research/10_TIMELINE.md:520-536`, `:1113`).
- Drop: `handleTransitionDrop` snaps within **3000 ms** of a junction/edge, calls
  `applyTransition(...)`, else toast **"Transitions apply to video or image clips only"**
  (`:1056-1062`).
- GPUI counterpart `apps/native-gpui/src/ui/transitions_panel.rs:8` (`TransitionItem`),
  `:150` (`render_transitions_panel`), on-select callback at `:156`.

### 10.2 Keyframe panel + selected-keyframe detail

- `features/editor/panels/keyframe-panel.tsx` defines `MOTION_PROPERTIES`
  (`research/07_CONTROLS.md:392-402`): Position X/Y (-4000…4000 px), Scale (1…500 %),
  Rotation (-360…360 ° — note step 0.1 here vs 1 in Effect Controls), Anchor X/Y
  (0…100 %), Opacity (0…100 %).
- `SelectedKeyframeDetail` (`research/07_CONTROLS.md:362-488`):
  container `flex-none border-t border-white/[0.06] bg-[#16161B] panel-expand-group`,
  `--peg-delay:"48ms"`. Header `flex h-7 items-center gap-1.5 border-b border-white/[0.04] px-3`
  (28 px, 6 px gap, 12 px pad), `<Diamond className="h-3 w-3 text-primary" fill="currentColor" strokeWidth={1.6}/>`
  12 px, label **"Selected keyframe"** `text-[9px] font-medium uppercase tracking-[0.08em] text-white/40`.
  Auto toggle `h-5 … px-1.5 text-[8px] font-semibold uppercase tracking-[0.08em]`
  20 px, `<Zap className="h-3 w-3" strokeWidth={2}/>` 12 px, label **"Auto"**;
  title strings exact at `:443-444`.
  Empty state `flex h-[86px] flex-col items-center justify-center gap-1 px-4 text-center`,
  `<Diamond className="h-4 w-4 text-white/12"/>` 16 px, string
  **"Select a property track, then a keyframe, to edit it here."**
  Body `px-3 pb-2.5 pt-2`; numeric `min-w-[64px] flex-1` ariaLabel **"Keyframe value"**;
  reset 24×24 px `<RotateCcw className="h-3 w-3" strokeWidth={1.8}/>`;
  interpolation `<select aria-label="Interpolation">` `h-7 w-[92px]` 28×92 px,
  options **Linear/Bezier/Hold/Ease In/Ease Out/Ease In/Out** + `Preset (Easing)`.
  Readonly hints exact at `:486-488`.
- Gesture/undo: all keyframe writes wrapped in `beginKeyframeEdit()`/`endKeyframeEdit(label)`
  (`:411-420`, `:1029-1031`). Auto Keyframe stored in `localStorage` key
  `octavius.autoKeyframe`, on by default (`:366-368`).
- GPUI counterpart `ui/keyframes_panel.rs:17` (`render_keyframes_panel`),
  `:220` (`render_curve_panel`).

### 10.3 Curve editor

- `features/editor/curves/` (inventory:405-416): `bezier-core.ts` (18),
  `curve-math.ts` (49), `easing-catalog.ts` (141), `easing-wasm.ts` (73),
  `graph/curve-graph.tsx` (555), `graph/curve-tab.tsx` (429),
  `graph/curve-shape-controls.tsx` (97), `graph/param-strip.tsx` (82),
  `graph/preset-rail.tsx` (167), `graph/track-view.tsx` (107),
  `use-curve-staging.ts` (281). Easing catalog includes presets recorded at
  `research/06_ANIMATIONS.md:631-647` (`slideUp/Down/Left/Right`, `popUp/Down`,
  `zoomIn/Out`, `rotation`, `flipEntry`, `spin`, `flip`, `pulseAnimationLoop`,
  `waveAnimationLoop`, `heartbeat`, shake in/out) with exact transform math.
- GPUI counterpart `ui/keyframes_panel.rs:220`. Plan lists Keyframe Editor strip
  "partial" (`21_PANEL_BY_PANEL_PLAN.md:50`).

---

## 11. Timeline

All timeline facts from `research/10_TIMELINE.md` unless noted.

### 11.1 Canonical constants (`:38-111`)

`TIMELINE_RULER_HEIGHT=28`, collapsed 0 (`timeline-constants.ts:42-46`).
`TRACK_HEIGHT=36`, `TRACK_LABEL_WIDTH=140`, `GROUP_SEPARATOR_HEIGHT=4`
(`timeline-drop-helpers.ts:54-56`). Track-group hover tints
video `rgba(77,82,217,0.25)`, audio `rgba(84,227,168,0.25)`, text
`rgba(124,92,255,0.25)`, subtitle `rgba(163,163,163,0.25)`. Playhead color
`#EF4444`, head 14 px wide `translateX(-6px)`, diamond 12×10 px, line 1 px,
`DRAG_THRESHOLD=3`. Clip trim handles `w-1.5` 6 px z-20. Waveform LRU
`maxEntries=256`, `maxBytes=64 MiB`. Spectrogram `FMIN=20`, `FMAX=16000`,
DPR clamp 1–2. Render bar `BAR_HEIGHT=3`, `ROW_HEIGHT=3`. Context menu
`min-w-[220px] max-h-[70vh]`, `submenuWidth=140`, gutter 8.

### 11.2 `TimelineHeaderToolbar` — `header.tsx:140-273`

- Root `@container` with `height:"50px"`; inner flex groups; buttons
  `<Button variant="outline" size="sm">` with common class
  `flex items-center gap-1 px-2 h-7 text-[11px] font-medium border border-[#34343E] bg-[#202027] hover:bg-[#292932] hover:border-[#3F3F4B] transition-colors`
  (28 px, 8 px pad, 11 px) (`:142-154`).
- Left buttons in order: **Clear timeline** (`XCircle size={13}`, `doClearAll`),
  **Delete** (`Trash size={11}`), **Split at Playhead** (`Scissors size={11}`),
  **Duplicate** (`Copy size={11}`), **Generate Captions** (`Captions size={12}`) —
  labels hidden below `@[1100px]` (`:155-172`).
- Center transport: **Previous Frame** (`ChevronLeft size={14}`), **Play/Pause**
  (`IconPlayerPauseFilled`/`IconPlayerPlayFilled` size 14), **Next Frame**
  (`ChevronRight size={14}`), all `h-7 w-7 rounded-md … text-[#9A9AA3]`;
  Mark In `[` / Mark Out `]` `font-mono text-[10px] h-7 w-7`; LiveTimecode
  `minWidth:"82px"` id `video-current-time` class `studio-timecode font-medium text-zinc-100 tabular-nums`;
  duration timecode `minWidth:"50px"`; `Frame {n}` counter (`:173-209`).
- Zoom: **Zoom Out** (`ZoomOut size={12}`, `h-6 w-6`), range input
  `w-14 h-0.5 accent-primary` (56×2 px) min 0 max 20 step 1, **Zoom In**
  (`ZoomIn size={12}`), **Fit** (inline 12 px SVG). Zoom math
  `zoomIndex = round((log10(zoom)-log10(MIN))/(log10(MAX)-log10(MIN))*20)`;
  `zoom = pixels per 100ms`, so 1 = 1000 px/s (`:210-229`).
- Keyboard (window, ignoring inputs): ArrowLeft/Right frame step, Space
  play/pause, `i`/`o` mark in/out, all `preventDefault()` (`:243-245`).

### 11.3 `Ruler` — `ruler.tsx:324-409`

- Canvas height fixed 28; `zoom` default 0.1; `trackLabelWidth=140`; gutter
  `bg-[#151619]`. Tick rows `LABEL_Y=2`, `MAJOR_TOP=14`, `MEDIUM_TOP=18`,
  `MINOR_TOP=21`; `qx = round(x)+0.5`. Label fill `#B9B9C4`, font
  `"10px Inter, -apple-system, BlinkMacSystemFont, sans-serif"`, major line
  `rgba(255,255,255,0.22)`, medium `0.10`, minor `0.05` (`:333-368`).
- Mark In/Out triangles `rgba(255,255,255,0.95)`, 8 px wide ×6 px tall, line
  `rgba(255,255,255,0.7)` 1.5 px (`:370-377`).
- Container `shrink-0 bg-[#0e0f10] border-b border-border/30 flex relative`,
  `height: timelineRulerHeight(visible)px`, `cursor:"pointer"`, `transition:"height 0.15s ease"`.
  Canvas `display:block, flex:1, touchAction:none, userSelect:none`.
  **No `onClick`** — seek via pointerdown/move/up with origins `ruler`,
  `rulerClick`, `rulerDrag` (`:379-407`).

### 11.4 `Playhead` — `playhead.tsx:412-450`

- Overlay root `absolute z-50 pointer-events-auto`, `top:0 bottom:0 width:"14px"`,
  `transform:"translateX(-6px)"`, `left` written **imperatively** (must not be put
  in React style or it fights the store writer). Diamond 12×10 with
  `clipPath:"polygon(50% 100%, 0 0, 100% 0)"`, `boxShadow:"0 1px 6px rgba(239,68,68,0.5)"`;
  line `w-px`, `boxShadow:"none"` (`:414-430`).
- Cursor `grabbing` while dragging else `col-resize`; seek clamps to
  `max(naturalEndMs,duration)`, rAF-throttled, exact release commit; unmount calls
  `finishNativeSeekSession()` twice (guarded) (`:434-450`).

### 11.5 `Timeline` coordinator — `timeline.tsx:454-560`

- Root `flex flex-col h-full w-full bg-[#0b0c0c]`; header toolbar; body
  `flex flex-1 min-h-0 overflow-hidden`; `TimelineTrackHeadersColumn`
  `minSegmentHeight={audioOnly?64:24}`; playhead overlay
  `absolute inset-0 pointer-events-none z-30`; `<Ruler>`, `<PreviewRenderBar>`,
  scroll container `flex-1 min-w-0 overflow-auto relative data-timeline`; inner
  `bg-[#0B0B0E] min-h-full`, drag-over adds `bg-primary/5 ring-2 ring-primary/30`.
- Defaults: `audioOnly=false`, `activeTool="select"`, `markIn/markOut=null`,
  `localSnapEnabled=true`, `showRulers=true`, `isDragOver=false`, `fps||30` (`:488-492`).
- `SEEK_EXCLUSION` string at `:498`: only `[data-timeline-seek-surface]` starts a
  seek; press=seek, drag=scrub, release resumes playback. Hand tool pans via
  `el.scrollLeft = max(0, scrollLeft - delta)` (`:513-518`).
- Transition rendering (`:520-536`) and commands (`:538-560`) as in §10.1; batch
  gestures (paste, add/delete tracks, transition resize) use one local
  `beginBatch/endBatch` and one native `batchBegin/batchEnd` pair (`:1175-1178`).

### 11.6 Clips, waveforms, overlays

- `TimelineTracksLayer` type colors (`:565-575`): video
  `bg-[#8B6FE8]/25 border-[#A78BFA]/40 text-[#C9B8FA]`, audio
  `bg-[#5B7290]/25 border-[#7A8CA3]/45 text-[#A9BCCF]`, image
  `bg-[#7C5CFF]/20 border-[#A78BFA]/35 text-[#C4B5FD]`, text
  `bg-[#B45309]/25 border-[#D97706]/40 text-[#E7C58A]`. Empty state
  **"No tracks yet. Add media to create tracks."** (`:590-597`).
- `TimelineClip` root styles (`:617-635`): `borderRadius` 2/3 px, `borderWidth`
  0/1/1.5 px, `opacity` 0.35 when disabled, selected border
  `rgba(230,230,236,0.85)`, label only at width ≥40 px `text-[9px] px-1.5 py-0.5`,
  trim handles `w-1.5` 6 px title **"Drag to trim · Hold Shift to extend beyond source selection"**.
- `AudioWaveform` SVG path stroke `rgba(169,188,207,0.8)` 1 px, Catmull-Rom→Bézier,
  `POINTS_PER_CYCLE=4`, normalized manually (`:660-687`).
- `ClipSpectrogram` dB ramp navy→white, `fillRect(col,y,1,1)`, selection drag with
  `lowHz`/`highHz` (`:691-721`).
- `InteractiveWaveform` (Auto Cut Silence) canvas 160 px, region colors speech
  `rgba(74,222,128,0.18)`, remove `rgba(239,68,68,0.18)`, fade curves
  `rgba(197,174,255,0.7)` 2 px, playhead `#EF4444` 2 px + diamond, trim rects
  `#C4B5FD` rx2 (`:725-784`).
- `TrackHeaderRow` (`:797-832`): header
  `flex items-center justify-between px-2.5 border-b border-[#2E2E37] bg-[#141419] cursor-pointer hover:bg-[#181820]`,
  label `text-[11px] font-semibold text-[#D4D4DC]`; controls hide/show
  (`EyeOff`/`Eye` or `VolumeX`/`Volume2` 12 px), lock (`Lock`/`Unlock` 12 px),
  solo text `S` `w-4` 16 px, mute text `M` 9 px; resize knob `w-2.5 h-2.5` 10 px.
- `TimelineOverlaysLayer` (`:856-881`): razor line 1 px white with double shadow,
  badge `F{frame}` 9 px mono; mark range `rgba(59,130,246,0.08)`; drop ghost
  **"Drop here"**; ripple region `rgba(255,70,80,0.15)` with badge
  **`← {secs}s will be removed →`** and chip **"Preview — no changes yet"**.
- `PreviewRenderBar` colors: ready `#10b981`, rendering `#f59e0b`, queued
  `rgba(245,158,11,0.5)`, stale `#0ea5e9`, failed/cancelled `#ef4444`, missing
  `rgba(255,255,255,0.05)` (`:992-1009`).
- `ClipContextMenu` 28 items with `LABEL_COLORS` (aqua `#7CD9C5`… yellow `#FACC15`),
  item buttons `w-full px-2 py-1 flex items-center justify-between text-xs`, check
  icon `h-3 w-3 text-[#A78BFA]` strokeWidth 2.2 (`:885-945`). Context menu manager
  handlers/commands at `:956-988`.

---

## 12. Toolbars, drawers and floating windows

### 12.1 Floating Video Scopes — `research/05_SCOPES.md:37-288`

- **Hidden by default** (`showVideoScopes=false`, `panelVisibility.videoScopes=false`).
  When shown: position `{x:80,y:80}`, size 600×500, min 300×250, layout `"2x2"`,
  settings collapsed, scopes Waveform/Parade/Vectorscope ON, Histogram OFF (`:39-62`).
- Root `fixed z-[100] flex flex-col rounded-lg border border-border shadow-2xl overflow-hidden bg-[#111214]`
  → 8 px radius, bg `#111214`, z 100 (`:79-87`). Selection ring
  `absolute inset-0 pointer-events-none ring-1 ring-[rgba(167,139,250,0.45)] ring-inset z-50 rounded-lg`.
- Header `flex items-center justify-between px-3 py-1.5 bg-background border-b border-border cursor-move select-none shrink-0`
  (12 px/6 px, ~28 px tall); `<Move className="w-3 h-3"/>` 12 px, title **"Video Scopes"** 12 px;
  settings button `p-1 rounded hover:bg-muted`, `<Settings className="w-3.5 h-3.5"/>` 14 px;
  X button `p-1 rounded hover:bg-destructive/20`, `<X className="w-3.5 h-3.5"/>` 14 px (`:96-113`).
- Settings bar `flex flex-wrap items-center gap-3 px-3 py-2 bg-background/80 border-b border-border shrink-0`
  (12 px gap, 12 px/8 px pad). Layout `<select>` `"2x2"→"2×2 Grid"`, `horizontal→"Horizontal"`,
  `vertical→"Vertical"`, `single→"Single"`, class `bg-card text-foreground text-[11px] rounded-md px-2 py-1 border border-border outline-none`.
  Checkboxes `w-3 h-3 accent-primary` 12 px, labels **"Waveform (Luma)"**,
  **"RGB Parade"**, **"Vectorscope YUV"**, **"Histogram"** (`:115-142`).
- Grid gaps 6 px, padding 6 px; vectorscope square. Default 2×2: waveform/parade
  287×215, vectorscope 287×287 (`:178-228`). Resize grip 16×16 SVG at bottom-right,
  cursor `nwse-resize` (`:230-242`).
- Render loop throttles to ~15 fps while playing (`setTimeout 66 → rAF`), drag/resize
  rAF-coalesced; captures native readback then DOM `<video>` fallback downscaled to 320×180
  (`:246-288`, `:309-328`).

### 12.2 Color-workspace scopes — `research/05_SCOPES.md:465-732`

- Six cards fixed canvas **240×130**, shell `flex flex-col w-full h-full bg-[#0a0b10] border border-[#1b1c24] rounded-[2px] overflow-hidden select-none`,
  header `h-4.5 px-1.5 bg-[#12131a] border-b border-[#1b1c24] flex items-center justify-between text-zinc-300 flex-shrink-0`
  (18 px), title `text-[8px] font-semibold tracking-wide`, icon 10 px. Titles:
  **Waveform (Luma)**, **Parade (RGB)**, **Vectorscope**, **Histogram**, **CIE 1931 (Gamut)**,
  **False Color**; header buttons have **no onClick** (`:467-493`).
- 6-up container `flex-1 grid grid-cols-2 grid-rows-3 gap-[1px] bg-[#1d1f28] p-[1px] overflow-hidden`
  (2×3, **1 px** gap/pad); dropdown **Parade/6 Up/Waveform/Vectorscope/Histogram**
  (non-functional for layout) (`:643-668`). Color `ScopesGrid` 4-up: `repeat(4, minmax(0,1fr))`,
  gap 4 px, pad 4 px, tabs Waveform/RGB Parade/Vectorscope/Histogram (`:694-732`).
- Two mathematically distinct vectorscopes (`:817-820`) and histograms (`:821-823`) —
  do not unify.

### 12.3 Audio graph floating window — `research/04_AUDIO_GRAPHS.md:388-400`

- `react-draggable` `<Draggable handle=".audio-graph-panel-handle" bounds="parent">`,
  position persisted via `setAudioGraphPanelPosition`.
- Panel `absolute top-6 right-6 z-50 w-[560px] max-w-[98vw] h-[560px] max-h-[92vh] overflow-hidden rounded-2xl border border-border bg-card/95 text-card-foreground shadow-2xl backdrop-blur flex flex-col`
  → 24 px offsets, 560×560 px, 16 px radius, **backdrop-blur**, z 50.
- Header `audio-graph-panel-handle flex items-center justify-between gap-2 px-4 py-2.5 border-b border-border cursor-move bg-muted/40 select-none`
  (10 px/16 px pad); icons `GripVertical w-4 h-4`, `Activity w-4 h-4` 16 px; title
  **"Audio Graph"** 12 px. Close `Button h-7 w-7` with Radix Tooltip **"Close (Esc)"**,
  `<X w-4 h-4/>`. Body clip line fallback **"No clip with live audio effects under
  playhead"**; cards **Waveform** (90 px), **Spectrum (20 Hz – 20 kHz, log)** (180 px);
  readouts **Dry Peak**/**Wet Peak**; footnote exact at `:398`; Escape closes.

### 12.4 Genie / FLIP / expansion — `research/06_ANIMATIONS.md:43-213`, `panel-visibility-context.tsx:74-83`

- Genie durations hide **420 ms** / show **380 ms**, easings
  `hide cubic-bezier(0.32,0.72,0,1)`, `show cubic-bezier(0.16,1,0.3,1)` (`:70-81`).
- 15 keyframes (14 steps), non-uniform scale, warp `skewY ±2.5°`, `rotateX 3°`,
  `perspective(1600px)`, show overshoot 1.5 %, blur 0→0.75 px in final 10 %,
  opacity 1→0.08→0 (hide) (`:93-138`).
- FLIP `dx=old.left-new.left`, `dy=old.top-new.top`, `sx=old.width/new.width`,
  `sy=old.height/new.height`, skip if `|dx|<1 && |dy|<1 && |sx-1|<0.01 && |sy-1|<0.01`,
  `transformOrigin:"top left"`, WAAPI `fill:"forwards"`, cleanup safety
  `duration+80 ms` (`:203-212`).
- Scrim `fixed inset-0 z-[9998] bg-black/40 backdrop-blur-[6px] transition-[background-color,backdrop-filter] duration-[480ms] ease-[cubic-bezier(0.16,1,0.3,1)]`
  — **6 px backdrop blur, 480 ms** (`:340-344`).
- `usePanelVisibility` runs `animateFLIP` in `useLayoutEffect` after visibility change
  (`panel-visibility-context.tsx:74-83`); geometry gate constants
  `GEOMETRY_EPSILON_PX=1`, `STABLE_FRAMES=2`, `TIMEOUT_MS=900` (`research/06_ANIMATIONS.md:179-194`).

---

## 13. Dialogs

- **KeyboardShortcutsDialog** — `features/editor/layout/keyboard-shortcuts-dialog.tsx`
  (153 lines, inventory:594), opened from Help → Keyboard Shortcuts (`Ctrl+Alt+K`).
- **FindDialog** — `menu-bar.tsx:414-423` (§3.2).
- **AutoCaptionModal** — `timeline/auto-caption-modal.tsx`; status strings
  **"Checking caption engine…"**, **"Uploading media…"**, **"Processing audio…"**,
  **"Retrieving segments…"**, **"Generating captions…"**, **"Captions added successfully!"**;
  overlay `fixed inset-0 z-[10050] bg-black/60`; polls every 1500 ms
  (`research/10_TIMELINE.md:256-272`).
- **AddTracksModal / DeleteTrackModal** — `timeline/{add-tracks-modal,delete-track-modal}.tsx`;
  formats stereo/mono/adaptive/5.1; placement **At End** or **After Vx**; prefixes
  V/A/T/S (`research/10_TIMELINE.md:847-851`).
- **RenameDialog / SpeedDialog / AutoCutSilencePanel / RippleDeletePreviewPanel** —
  mounted by `timeline-context-menu-manager.tsx` (`:987-988`).
- **VCS dialogs** — `history/{history-workspace-modal,save-version-dialog,recovery-dialog,
  combine-dialog,create-branch-dialog}.tsx` (inventory:557-566); opened by navbar
  VCS strip (`research/08_MENUS_TOOLBARS.md:146-149`), poll 5 s and `octavius-vcs-changed`
  event (`:50-56`).
- **ConnectorExportModal** — `features/editor/connector-export-modal.tsx` (139 lines),
  destinations premiere/resolve; opened by `opentconnectorexport` event (`:146-151`).
- **DownloadProgressModal / NativeExportSetupModal** — navbar export flow (`:153-158`).

---

## 14. Component interconnection graph (textual adjacency)

Notation `A → verb → B` means A opens/writes/reads B. Contexts abbreviated:
**PV** = PanelVisibilityContext, **EC** = engine context (`useEngineSelector`/
`useEngineDispatch`), **FS** = FullscreenContext, **PS** = PanelSelectionContext,
**KB** = keyframe store, **BR** = bridge/IPC.

### 14.1 Visibility & layout

```
Navbar (workspace pills)      → writes EC: SET_LAYOUT {workspace}
Navbar (Agent X)              → PV.togglePanel("aiChat")
Navbar (Video Scopes handler) → PV.setPanelVisible("videoScopes", true)
Navbar (Save Version)         → opens SaveVersionDialog → BR octavius_vcs_*
Navbar (History)              → opens HistoryWorkspaceModal → BR octavius_vcs_*
MenuBar (Window menu)         → PV.togglePanel(each of 9 flags)
MenuBar (Edit actions)        → EC: DELETE_CLIP / SET_SELECTION / SET_PLAYHEAD + BR clipboard
MenuBar (Markers)             → EC: ADD_MARKER / CLEAR_MARKERS / setPlayhead
MenuBar (View)                → EC: SET_ZOOM + CustomEvent("toggle-rulers")
MenuBar (Help)                → opens KeyboardShortcutsDialog
MenuList / MenuListHorizontal → writes EC SET_LAYOUT {activeMenuItem} → ActiveMenuItem dispatcher
ActiveMenuItem                → opens Texts/Audios/Videos/Captions/Images/Sfx/Elements/VoiceOver
PV.togglePanelAnimated        → Genie/FLIP layer (panel-animation-layer.tsx) → EC-independent
PV.togglePanelAnimated        → exposed as window.__panelToggleAnimated → timeline rotoscope action
FullscreenProvider            → FS + PS → ResizablePanelWrapper (scrim/chrome)
FullscreenProvider            → Escape → setFullscreenPanel(null)
```

### 14.2 Engine / tab stores

```
All panels                    → read EC selectors (selectActiveClip, selectSelection, clips…)
All panels                    → write via EC dispatch → dispatch-facade
dispatch-facade               → local TS reducer (optimistic) + BR octavius_dispatch (native shell)
BR project-changed event      → native-revision-mirror → history snapshot → hydrateFromNativeProject
hydrateFromNativeProject      → EC LOAD_PROJECT (skipHistory) + resetHistory + keyframe rehydrate
SubtitlePanel tab store       → local Radix Tabs defaultValue="edit" (Edit/Animations/Presets)
Text/Effect/Keyframe panels   → share selection + playhead via EC; playhead subscription re-renders rows
```

### 14.3 Text ↔ subtitle ↔ preview

```
TextPropertiesPanel.dispatchEdit          → EC UPDATE_CLIP details → native WebGPU preview
TextSection textarea                       → EC UPDATE_CLIP {text,words,lineBreaks} (3 writes)
TextSection font picker                    → loadFonts → player font registry
Texts.insertPanel handleAddText            → EC INSERT_TRACK_ABOVE / ADD_TRACK / ADD_CLIP / SET_SELECTION
                                           (reads rotoscope selectors at insert time)
SubtitlePanel → SubtitleEditPanel          → 8 sections → updateProp / handleTransform
SubtitleEditPanel word selection           → CaptionPreview.onSelectionChange (local React state)
CaptionPreview → calculateTextStyles       → CSS thumbnail (separate from native monitor)
CaptionReviewPanel → selectClip/setPlayhead→ EC SET_SELECTION / SET_PLAYHEAD + native transport seek
```

### 14.4 Effect controls ↔ keyframes ↔ bridge

```
EffectControlsInner.dispatchEdit          → EC UPDATE_CLIP details (+ syncAudioClipVolume)
EffectControlsInner.handleAdjustment      → EC UPDATE_CLIP details + appliedEffects + pvLog
AppliedEffectsSection copy/paste/bypass   → EC UPDATE_CLIP appliedEffects + native clipboard
AppliedEffectRow.applyParamChanges        → EC UPDATE_EFFECT params + audio session set_effect_param + KB
ParamStopwatch                           → KB add/remove keyframe → BR octavius_keyframe_*
PropertyRow slider/numeric                → rAF onChange → KB autoKeyframeIfAnimated → UPDATE_CLIP
Time Remapping Speed                      → EC TRIM_CLIP (display rewritten, trim preserved)
AudioEffectGraph                          → BR octavius_audio_effect_curve / session_tap (native authority)
```

### 14.5 Timeline ↔ everything

```
Timeline coordinator → Ruler/Playhead → setPlayhead + driveNativeTransport(seek) + driveNativeAudio(seek)
Timeline header      → play/pause/stepFrames → native transport + audio drivers
TimelineClip         → selection/trim/drag/split → EC + BR batch
ClipContextMenu      → 28 actions → EC (link/unlink/merge/label/split…) + opens AutoCut/Speed/Rename modals
Timeline drop helpers→ effect drop → EC APPLY_EFFECT + SET_SELECTION; transition drop → APPLY_TRANSITION
MediaToolbar         → add text/caption → EC ADD_CLIP/ADD_TRACK; Volume → setVolume (batched)
Editing/TimelineTool rails → setTool / doAddText / doSplit / doDelete → EC
```

### 14.6 Bridge / IPC command surface (summary)

Local mirror commands (all routed through `createEditorDispatcher`): `UPDATE_CLIP`,
`UPDATE_EFFECT`, `TRIM_CLIP`, `ADD_CLIP`, `DELETE_CLIP`, `MOVE_CLIP`, `SPLIT_CLIP`,
`ADD_TRACK`, `REMOVE_TRACK`, `UPDATE_TRACK`, `APPLY_EFFECT`, `APPLY_TRANSITION`,
`SET_SELECTION`, `SET_PLAYHEAD`, `SET_ZOOM`, `SET_LAYOUT`, `ADD_MARKER`,
`SET_KEYFRAME_TRACK*`, `RIPPLE_DELETE`, `LOAD_PROJECT` (local only — Rust rejects)
(`research/09_BACKEND.md:117-241`).
Native IPC literals: `octavius_dispatch`, `octavius_batch_begin/end/cancel`,
`octavius_clipboard_copy/paste`, `octavius_keyframe_add/update/remove/move`,
`octavius_mask_add/update/remove`, `octavius_playback_play/pause/seek/step_frame/set_rate/set_loop`,
`octavius_audio_session_*` / `octavius_audio_effect_curve`,
`octavius_preview_attach_stream/ack/readback`, `octavius_project_save/load/hydrate`,
`octavius_vcs_*` (`:498-510`).

---

## 15. GPUI traps — React CSS features with no GPUI 0.2.2 equivalent

The published crate is `gpui 0.2.2` (2025-10-22) with no public `Texture` type, no
`wgpu` dependency, and no offscreen screenshot API
(`docs/10_UI_PORT_ATLAS/gpuui_conversion/03_GPUI_API_DEPENDENCY_VERIFICATION.md:10-44`). The
following React features have **no direct 0.2.2 equivalent** and must be
re-expressed or consciously dropped — never silently approximated:

1. **`backdrop-blur` / `backdrop-filter: blur(Npx)`.** Used by the audio graph
   panel (`backdrop-blur`, `research/04_AUDIO_GRAPHS.md:390`), the genie scrim
   (`backdrop-blur-[6px]`, `research/06_ANIMATIONS.md:340-344`), the caption glass
   box (`backdropFilter: blur(max(boxBlur,12))`, `research/02_SUBTITLES.md:391`),
   and `calculateTextStyles` glass mode (`research/01_TEXT.md:589`). GPUI 0.2.2
   has no backdrop-filter primitive; emulate with a pre-blurred surface or omit.

2. **`clip-path`.** The playhead diamond uses
   `clipPath:"polygon(50% 100%, 0 0, 100% 0)"` (`research/10_TIMELINE.md:423`),
   and the typewriter animation animates `clip-path: inset(...)` (
   `research/06_ANIMATIONS.md:586`). GPUI has no clip-path on elements; draw the
   triangle as a path/paint instead.

3. **FLIP via WAAPI `element.animate` + `fill:"forwards"`** and the
   `transform: translate(...) perspective(1600px) rotateX() skewY() scale()` genie
   keyframes (`research/06_ANIMATIONS.md:93-212`) have no DOM/WAAPI analogue.
   GPUI must implement equivalent motion with its animation system and explicit
   easing; the DOM-specific containing-block/geometry-stability sweeps
   (`:179-201`) are workarounds that need not be ported, only the visual timing.

4. **`transform: rotateY()` / `perspective()` 3-D CSS** in the video preset
   keyframes (`flipEntry`, `flip`, `rotate`, `research/06_ANIMATIONS.md:639-642`,
   `:594`) and `-rotate-90` utility on the text editor chevron
   (`research/01_TEXT.md:176`). GPUI elements are 2-D; simulate with a rotated
   paint/sprite where necessary.

5. **`position: fixed` + z-index stacking** (`z-[300]`, `z-[10000]`,
   `z-[10001]`/`z-[10002]`, `z-[9998]`) and portals to `document.body`
   (`research/08_MENUS_TOOLBARS.md:228-253`, `research/03_EFFECT_CONTROLS.md:811-822`,
   `research/06_ANIMATIONS.md:340`). GPUI has deterministic draw order instead of
   CSS stacking contexts; overlays must be modeled as separate layers/windows.

6. **`box-shadow` chains / `ring-*`** (`ring-1 ring-white/[0.045]`,
   `ring-blue-500/30`, `ring-[1.5px]`, inset highlight shadows on clips) —
   `research/04_AUDIO_GRAPHS.md:141`, `research/10_TIMELINE.md:631-635`. Some are
   expressible as borders; exact multi-shadow glows are not.

7. **`background-clip: text` + `WebkitTextFillColor: transparent`** gradient text
   (`research/01_TEXT.md:589`, `research/02_SUBTITLES.md:363-364`) and
   `repeating-conic-gradient` checkerboards (`research/01_TEXT.md:451`) — no direct
   GPUI text/background primitive.

8. **`animate-in fade-in duration-100` / `slide-in-from-top-1`** utility animations
   on menus and context menus (`research/08_MENUS_TOOLBARS.md:229`,
   `research/10_TIMELINE.md:895`) are CSS keyframe shorthands; port as explicit
   opacity/offset tweens.

9. **Canvas2D immediate-mode draws with DPR `setTransform`** (all audio graphs,
   scopes, ruler, spectrograms) have no DOM canvas in GPUI; they must use GPUI
   custom painting. The math is portable but the surface is not
   (`research/04_AUDIO_GRAPHS.md:12-19`, `research/05_SCOPES.md:291-368`).

10. **Single-rAF ownership** (`AudioAnalysisEngine`'s sole loop, 20 Hz tap,
    `research/04_AUDIO_GRAPHS.md:71-85`) and `ResizeObserver`-driven layout are DOM
    constructs; GPUI must schedule equivalent ticks without those APIs.

---

## 16. Discrepancy register (research vs source)

1. **`Power ?` vs `Power ★`** — `research/02_SUBTITLES.md:728` records `"Power ★"`
   for the Layout-section power button; source `layout-section.tsx:106` renders
   `"Power ?"`. **Source wins.**
2. **Spacing default** — `research/02_SUBTITLES.md:936` says Spacing is OPEN;
   `spacing-section.tsx:12` has no `defaultOpen` and `research/01_TEXT.md:392`
   says CLOSED. **Source wins: CLOSED.**
3. **`ANIMATED` panel set** — `research/06_ANIMATIONS.md:150` lists 7 panels and
   omits `rotoscopePanel`; source `panel-visibility-context.tsx:33-42` includes
   `rotoscopePanel` (8 animated, only `aiChat` excluded). **Source wins.**
4. **Section order in Text panel** — `research/01_TEXT.md:561` notes
   `AppearanceSection` is exported but unconsumed; confirmed by source
   (`text-properties-panel.tsx:155-195` renders no `AppearanceSection`).
5. **EQ band 3 default** — `parametricEqBands()` defaults band 3 to 4000 Hz while
   `EqCurveGraphV2` node/readout defaults to 2500 Hz / +4.9 dB / Q 1.20
   (`research/04_AUDIO_GRAPHS.md:315`). Unreconciled in React; preserve both or
   pick one deliberately in GPUI.
6. **UTF-8 mojibake** — `â€”` (em dash) and `â†•` (`↕`) appear in
   `clip-info-section.tsx` and `effect-reorder-list.tsx` comments/JSX
   (`research/03_EFFECT_CONTROLS.md:1070-1071`). Port the intended glyph.

---

## 17. Coverage note

This profile is derived exclusively from the cited research files and the
re-verified React source. It records **what exists**, not what has been ported:
GPUI counterparts are pointers, not claims of implemented or tested parity
(cf. `research/07_CONTROLS.md:1035-1041`). Geometry, default states, strings,
icons, value models, event handlers and interconnections are verbatim; where a
research file and the source disagree, §16 records the resolution.

---

## 18. Appendix A — Control primitives in depth

These are the shared primitives that virtually every panel composes. They are
recorded so the reader can reconstruct any row without re-reading a dozen files
(sources: `research/07_CONTROLS.md:166-278`, `:492-694`, `:769-925`, `:929-999`).

### 18.1 `components/ui/slider.tsx` — Radix slider

- Root `data-slot="slider"`, defaults `min=0 max=100`; class
  `relative flex w-full touch-none items-center select-none data-[disabled]:opacity-50 data-[orientation=vertical]:h-full data-[orientation=vertical]:min-h-44 data-[orientation=vertical]:w-auto data-[orientation=vertical]:flex-col`
  → vertical min-height **176 px** (`research/07_CONTROLS.md:168-174`).
- Track `data-slot="slider-track"`:
  `bg-muted relative grow overflow-hidden rounded-full data-[orientation=horizontal]:h-0.5 data-[orientation=horizontal]:w-full data-[orientation=vertical]:h-full data-[orientation=vertical]:w-0.5`
  → horizontal 2 px tall / vertical 2 px wide. Range `bg-primary absolute`.
  Thumb `data-slot="slider-thumb"`: `border-primary bg-background ring-ring/50 block size-[7px] shrink-0 rounded-full border shadow-sm transition-[color,box-shadow] hover:ring-2 focus-visible:ring-2 …`
  → **7×7 px** circle (`research/07_CONTROLS.md:175-184`).
- Drag/keyboard math is Radix-internal: value =
  `min + clamp((pointer-trackLeft)/trackWidth, 0, 1)*(max-min)` snapped to the
  nearest step; `onValueChange` continuous, `onValueCommit` once on release. No
  project code reimplements it (`research/07_CONTROLS.md:186-189`).

### 18.2 `StudioSlider` / `StudioNumericInput` — `components/ui/studio.tsx`

`STUDIO_SLIDER_CLASS` overrides:
```
h-0.5
[&_[data-slot=slider-track]]:h-[3px]
[&_[data-slot=slider-range]]:bg-[#A78BFA]
[&_[data-slot=slider-thumb]]:size-[9px]
[&_[data-slot=slider-thumb]]:border-[#A78BFA]
[&_[data-slot=slider-thumb]]:bg-[#1B1430]
```
→ 3 px track, **9×9 px** thumb, `#A78BFA` range/border, `#1B1430` thumb fill.
`StudioNumericInput = NumericField` (re-export) (`research/07_CONTROLS.md:191-206`).
Used by Effect Controls `PropertyRow` (§7.2) and `SelectedKeyframeDetail` (§10.2).

### 18.3 `components/ui/numeric-field.tsx` — number box + scrub

- Defaults `min=-Infinity`, `max=Infinity`, `step=1`, `disabled=false`.
  `digits = precision ?? precisionFromStep(step)`; `precisionFromStep` counts
  decimals in `String(step)` capped at 4 (`1`→0, `0.1`→1, `0.01`→2)
  (`research/07_CONTROLS.md:213-218`).
- `formatNumber`: non-finite → `"0"`; clamp; digits 0 → `String(Math.round(v))`;
  else `v.toFixed(digits).replace(/\.?0+$/,"")` (trailing zeros trimmed)
  (`:219-222`).
- **Scrub gesture** (`scrubRef = {startX, startVal, pointerId, active}`):
  - pointer down only when `!disabled && e.button===0`; reset `dirtyRef`,
    `onGestureBegin()`, record `startX`/`startVal`, **no capture yet** (a plain
    click still focuses) (`:228-231`).
  - pointer move: `dx = e.clientX-startX`; **dead zone** `|dx| < 3` → ignore;
    on activation capture pointer, collapse selection to end, `blur()`,
    `setDraft(null)`; `factor = shiftKey ? 0.1 : altKey ? 10 : 1` (Shift wins);
    `next = clamp(round((startVal+dx*step*factor)/step)*step, min, max)`;
    `onChange(next)` (`:232-242`).
  - pointer up: commit gesture only if scrubbing occurred; blur clears draft and
    ends gesture; typing: focus selects all, Enter commits, Escape cancels
    (`:243-250`).
- Input class: `h-7 w-full min-w-0 cursor-ew-resize rounded-[4px] border border-transparent bg-transparent px-1.5 text-right text-[11px] tabular-nums text-foreground/90 outline-none transition-[background-color,border-color,color] hover:bg-white/[0.04] hover:text-foreground focus:cursor-text focus:border-[rgba(167,139,250,0.55)] focus:bg-[rgba(167,139,250,0.08)] …`
  → 28 px tall, 4 px radius, 6 px pad, 11 px right-aligned tabular numerals,
  focus border `rgba(167,139,250,0.55)` (`:256-275`). Unit span
  `w-6 shrink-0 select-none text-[9px] text-muted-foreground/70` → 24 px, 9 px
  (`:277-278`).

### 18.4 `components/ui/field-row.tsx` — the actual slider row

- `FieldRowProps` defaults (`:91-106`): `min=0`, `max=100`, `step=1`,
  `labelWidth="w-14"` (56 px), `numericWidth="w-[52px]"` (52 px),
  `variant="panel"`, `unitPlacement = variant==="panel" ? "suffix" : "numeric"`,
  `commitOnRelease=false`.
- `panel` container `flex items-center gap-1.5 px-1.5 py-0.5 hover:bg-white/5 rounded group`
  → 6 px gap, 6 px/2 px pad, 5 % white hover; `compact` `flex gap-1 items-center`
  4 px (`:123-129`).
- Children: label `text-[10px] text-muted-foreground shrink-0 truncate w-14` 10 px/56 px;
  slider `flex-1 min-w-0` with `Slider className="h-0.5"` 2 px; NumericField
  `w-[52px] flex-none justify-end`; unit suffix `text-[9px] text-muted-foreground w-3 shrink-0`
  9 px/12 px; reset button `shrink-0 w-4 h-4 …` 16 px with `RotateCcw w-2.5 h-2.5`
  10 px, `title="Reset to default"`, opacity 0.6→1 when changed / 0→0.4 on group
  hover otherwise; 16 px spacer when no `onReset` (`:131-150`).
- `spread` variant: grid `1fr 80px`, 128 px wide, 44 px NumericField (`:152-157`).
- Throttle `useRafThrottle`: at most one call per frame with latest args, `cancel()`
  available (`:159-162`).

### 18.5 `finite-control.ts` — `finiteControlValue`

Pure leaf: `finiteControlValue({raw, defaultValue?, min?, max?}): number` with
priority finite `raw` → finite `defaultValue` → finite `min` → 0, then clamp to
[min,max]. Never silently clamps to [0,100] (`research/07_CONTROLS.md:492-505`).

### 18.6 `audio-fx/rotary-scale.ts` + `rotary-body.tsx` — knob

- Diameters `SIZE_PX = {compact:52, regular:68, expanded:88}`; sweep
  `START_DEG=-135`, `END_DEG=135`, `SWEEP=270`; `polar(cx,cy,r,deg)` uses
  `rad=(deg-90)π/180` so 0° points up, clockwise-positive; `arcPath` uses SVG
  `A r r 0 large 1` with sweep flag fixed 1 (`research/07_CONTROLS.md:514-541`).
- `valueToUnit` linear `(v-min)/(max-min)` or log `ln(v/lo)/ln(hi/lo)` with
  `lo=max(min,1e-6)`, `hi=max(max,lo*1.001)` (`:527-533`).
- Body draw order (`:575-591`): radial gradient `#33343B`→`#232329`→`#141419`;
  track arc `rgba(255,255,255,0.08)` 2.4 px; value arc `#A78BFA` 2.4 px;
  **27 ticks every 10°** (majors every 5th, `rgba(255,255,255,0.28)` vs `0.13`);
  recessed body circle; inner ring `rgba(0,0,0,0.55)`; pointer `#E9E9EE` 2.1 px;
  hub `#0C0C0F` r2.1; animated indicator green 5×5 `#34D399` (server title
  **"Automated (evaluated at playhead)"**).
- Container `role="slider"`, `tabIndex=disabled?-1:0`, `aria-valuemin/max/now`,
  `rounded-full cursor-ns-resize`, `style={{width:px,height:px}}`; handlers
  pointerdown/wheel/keydown/doubleclick/contextmenu (`:567-573`).

### 18.7 `audio-fx/rotary-control.tsx` — knob interaction

- `quantize(v)`: clamp then `clamp(round(clamped/safeStep)*safeStep, min, max)`
  — snaps to **absolute step multiples from zero**, not from `min`
  (`research/07_CONTROLS.md:614-618`).
- Vertical drag: `pixels = startY - clientY` (up = positive);
  `pxRange = range/150` (**full range over 150 px**); `scale = shiftKey?0.12:1`;
  `onChange(quantize(startValue + pixels*pxRange*scale))`; window listeners with
  capture true; gesture ends on up (`:620-637`).
- Wheel: `direction = deltaY<0?1:-1`; increment `shiftKey?fineStep:ctrlKey?safeStep*10:safeStep`;
  150 ms debounce on gesture end (`:639-645`).
- Keys: arrows ±step (Shift ×10), PageUp/Down ±10·step, Home=min, End=max,
  `0`=zero when bipolar (`:648-663`).
- Context menu items exact (`:684-694`):
  **"Reset to <value> <unit>"**, **"Set to minimum (<value> <unit>)"**,
  **"Set to maximum (<value> <unit>)"**, **"Copy value"**, **"Paste value"**.

### 18.8 `audio-fx/primitives.tsx` — FX card controls

- `FxBadge` 28×22 px, text **"FX"** (not a toggle); muted
  `rgba(255,255,255,0.05)` else `FX.accent.soft`, border
  `FX.accent.softBorder`, color `FX.accent.bright` (`research/07_CONTROLS.md:771-775`).
- `FxToggle` 30×18 px, `role="switch"`, bg `#A78BFA` (on) / `#272A32`; thumb
  12×12 `#F7F5FA` at `left=15` (on) / `3` (off), 150 ms (`:777-784`).
- `FxParamRow`: `flex items-center gap-1.5 px-1 py-1 rounded-md group/row transition-colors hover:bg-[rgba(255,255,255,0.025)]`,
  min-height 26 px; stopwatch slot 18 px; label width 64 px (comment says 88 px —
  discrepancy) (`:786-796`).
- `FxSliderValue`: slider `h-0.5` 2 px; input `w-14 h-6 px-1.5 text-[11px] text-center bg-[#202027] border border-[#34343E] rounded-md`
  56×24 px; unit `width:26` 9 px; reset `RotateCcw w-2 h-2` 8 px (`:798-816`).
- `SegmentedControl` height 24 px; `PresetField` height 28 px, label **"Preset"**,
  first option **"Default"**, clear `×`; `AdvancedRow` 28 px with
  `ChevronDown`/`ChevronRight` 10 px; `FxMoreMenu` trigger 20 px
  `MoreVertical w-3.5 h-3.5` 14 px, items **Copy Effect** / **Remove Effect**
  (`:818-863`).
- `EffectHeader` height 38 px, pad `0 2px`: collapse 16 px with chevrons 12 px,
  `FxBadge`, name 13 px/500, **"Bypass"** label, `FxToggle`, reset 20 px SVG
  (paths `M3 12a9 9 0 1 0 9-9…`, `M3 3v5h5`), `FxMoreMenu` (`:865-884`).
- `FxParamRow` (renderer `fx-param-row.tsx:888-925`): `range` → rotary or sliders;
  `toggle` → `FxToggle`; `select` → 24 px native select; fallback text.
  `automation=false` hides the stopwatch entirely.

### 18.9 `recordly/ui/controls.tsx` — recording form primitives

- `AdvancedGate` renders children only when advanced is on; `GroupLabel` 13 px;
  `Section` `flex flex-col gap-3` 12 px, optional `<Switch className="scale-90">`;
  `defaultOpen` prop **ignored — groups always expanded** (`research/07_CONTROLS.md:929-945`).
- `SliderRow`: `flex flex-col gap-2` 8 px, label `text-xs` 12 px, default Radix
  slider (2 px track/7 px thumb), `onChange` on both drag and commit
  (`:946-957`). `ToggleRow`, `OptionRow` (`SelectTrigger h-7 w-[144px]`, 28×144 px),
  `ColorRow` (`input type=color h-6 w-10`, 24×40 px, uppercases hex), `TextRow`,
  `ActionButton` (`h-7 px-2.5 text-xs`, 28 px/10 px), `EmptyHint`
  (`rounded-lg px-2.5 py-4 text-xs`) (`:959-998`).

---

## 19. Appendix B — Audio graph renderers in depth

Everything is Canvas2D immediate-mode; no SVG/WebGL in the 11 graph components
(`research/04_AUDIO_GRAPHS.md:12-21`). All canvases use
`FX_GRAPH_CANVAS_CLASS = "w-full block rounded-[6px] bg-[#0D0E14] ring-1 ring-white/[0.045]"`
→ 100 % width, 6 px radius, `#0D0E14` bg, 1 px `rgba(255,255,255,0.045)` ring
(`:141`). Insets `PAD_X=6`, `PAD_Y=3`; fonts `9px ui-monospace, monospace`
(a few 8 px, one 7 px) (`:108-121`).

| Graph | Height | Canvas / data | Controls & exact labels | Citation |
|---|---|---|---|---|
| `SpectrumGraph` | 92 | log-x `"20","100","1k","10k","20k"`; `plotSpectrum`, fill `WET_FILL`, glow `rgba(198,167,255,0.85)` blur 7 | none | `research/04_AUDIO_GRAPHS.md:143-148` |
| `WaveformGraph` | 90 | `plotWaveform(frame.wetWave)`, glow blur 5 | none | `:150-153` |
| `MeterGraph` | 84 | dB marks `-60,-48,-36,-24,-12,-6,0`, numerals only at `0,-24,-48`; peak-hold decay 0.25 dB/frame; `MIN_DB=-60` | **Mono** / **Stereo**, buttons `px-1.5 py-0.5 text-[8px] rounded border ui-monospace`; active `border-[rgba(167,139,250,0.45)] text-[#A78BFA] bg-[rgba(167,139,250,0.12)]` | `:155-169` |
| `StaticWaveformGraph` | 72 | `sessionClipPreview` debounced 150 ms; 240 columns; `"Rendering post-effect waveform (native)..."`, `"No native preview"` | none | `:171-177` |
| `SpectrogramGraph` | 120 | 160 columns, history `Float32Array[]`, `dbToColor` LUT | **1×** / **2×** / **4×** zoom; `flex gap-2 px-1 pb-1 text-[9px]` | `:179-184` |
| `EqCurveGraphV2` | 104/156/312 | ±18 dB axis, 7 static nodes `HPF(80)`, `Low(120)`, `1(500)`, `2(1500)`, `3(2500,+4.9,Q1.2)`, `4(9000)`, `High(12000)` | **○/◉ Spectrum**, **▴ Expand/▾ Shrink**, **"Band 3 · {f} · {g} dB · Q {q}"**, `"curve from native probe"` | `:186-203` |
| `DynamicsCurveGraphV2` | 104 | multiband fills + dashed crossovers, band labels **LOW/LOW-MID/HIGH-MID/HIGH**; transfer RANGE 60, threshold marker | `"curve from native probe"` only | `:205-209` |
| `ReverbSpatialGraph` | 150 | 6-axis radar, own rAF `k=0.22`, labels **DECAY SIZE DAMPING PRE-DELAY WET DRY**, `cornerTag("ROOM RESPONSE","MODEL")` | none | `:211-217` |
| `DeHumGraph` | 156 | harmonic markers base 60 Hz ×4, ±18 dB | none | `:219-222` |
| `DeEsserGraph` | 156 | sibilance marker 6500 Hz / -8 dB, labels `Sibilance: … kHz`, `Max Cut: … dB` | none | `:224-227` |
| `DelayTapGraph` | 104 | impulse + up to 8 taps, `pingPong` alternates `#818CF8` | none | `:229-233` |
| `ModulationGraph` | 104 | LFO over 2.5 s, sine/triangle/square, labels `${MODE} LFO · … Hz · …% depth` | none | `:235-239` |
| `WaveshaperGraph` | 104 | `-1…1` transfer, 45° reference, labels `"Saturation Curve"`, `DRIVE …×` | none | `:241-244` |
| `ChannelMatrixGraph` | DOM grid | 2×2 `grid-cols-2 gap-1 rounded bg-black/40 border border-white/5 p-1.5 text-[9px]`, cells `L→L out` etc. | none | `:246-250` |
| `StereoScopeGraph` | 132+64 | Vectorscope + phase scope, correlation readout | none | `:252-270` |
| `DeReverbGraph` | 104 | RT60 tail exp decay, dashed original tail | none | `:272-275` |

Cadence constants: `TAP_INTERVAL_MS=50` (20 Hz), `TAP_TIMEOUT_MS=1000`,
`TAP_FRAMES=2048`, `TAP_COLUMNS=256`, `TAP_FFT=1024`, drag throttle 66.6 ms,
radar smoothing `k=0.22`, debounce 150 ms, unavailable timer 2000 ms
(`research/04_AUDIO_GRAPHS.md:71-85`). `AudioAnalysisFrame` fields listed verbatim
at `:60-68`; all dry fields + `dryWetLevelDeltaDb` are hard-coded `null` —
**never synthesize a dry trace** (`:69`).

`EqResponseCurve` is the only draggable surface: 14 px hit radius, pointer capture,
`freqToX`/`xToFreq` log10 20 Hz–20 kHz, `dbToY` ±18 dB, HPF freq-only, no hover
cursor/tooltip/keyboard (`research/04_AUDIO_GRAPHS.md:286-304`). JS biquad math
(RBJ cookbook), `GEQ31_FREQS` 31 ISO centers, `GEQ_Q≈4.318` at `:306-316`.

---

## 20. Appendix C — Color picker, tabs and shared UI primitives

### 20.1 `components/color-picker/` — 32 files / 2711 lines

Inventory at `20_FILE_INVENTORY.md:17`, `:83-114`. Key files: `color-control.tsx`
(129), `color-panel/{board,alpha,ribbon,index}.tsx` (197/156/174/85),
`gradient-panel/{index,Markers}.tsx` (304/306), `gradient/index.tsx` (148),
`solid/index.tsx` (68), `tabs.tsx` (47), `index.tsx` (108), `popover.tsx` (24),
`colorpicker.css` (131). The main `<ColorPicker>` is used by `ColorRow` in the
Text/Appearance/Subtitle sections with `format="hex" solid` and either
`debounce={false}` + OK/Cancel (Text/Colors sections) or live changes without
OK/Cancel (Caption Colors section) (`research/01_TEXT.md:457-481`,
`research/02_SUBTITLES.md:576-610`). GPUI has no direct counterpart — the picker
must be rebuilt from primitives.

### 20.2 Shared UI primitives (file + lines)

`components/ui/` totals 43 files / 3587 lines (`20_FILE_INVENTORY.md:24`).
Significant ones and their geometry (all citations `20_FILE_INVENTORY.md:127-169`
unless noted): `button.tsx` (54; `buttonVariants` used by the Add-text call-to-action
`research/01_TEXT.md:261-270`), `input.tsx` (18), `textarea.tsx` (19),
`tabs.tsx` (59; the Subtitle tab bar), `popover.tsx` (41; z-[300] pickers, menus),
`select.tsx` (172; Layout/Format/Break selects), `switch.tsx` (27), `toggle-group.tsx`
(66) + `studio.tsx` (259; `StudioSegmentedControl` for Format), `slider.tsx` (54),
`numeric-field.tsx` (165), `field-row.tsx` (185), `dialog.tsx` (130), `drawer.tsx`
(122), `dropdown-menu.tsx` (239), `scroll-area.tsx` (53), `separator.tsx` (24),
`tooltip.tsx` (59), `tab-strip.tsx` (76), `progress-bar.tsx` (15),
`resizable.tsx` (56), `section-renderer.tsx` (130; `SectionShell`/`SectionRenderer`
used by Spacing/Effects/Background), `border-beam.tsx` (45), `sonner.tsx` (21),
`markdown-renderer.tsx` (221), `chat-message.tsx` (317). `visually-hidden.tsx`
(20) is used by the mobile drawer header (`research/08_MENUS_TOOLBARS.md:512-515`).

### 20.3 `components/shared/` — icons and drag

`icons.tsx` (396 lines), `octavius-icons.tsx` (338), `logos.tsx` (58),
`draggable.tsx` (76), `portal-overlay.tsx` (117), `drag-data.ts` (10),
`media-drop-contract.ts` (93) (`20_FILE_INVENTORY.md:118-124`). `Icons.upload`,
`Icons.type`, `Icons.video`, `Icons.captions`, `Icons.image`, `Icons.audio`,
`Icons.transition`, `Icons.volume`, `Icons.sfx` are the 9 rail icons
(`research/08_MENUS_TOOLBARS.md:468-477`). `<Draggable>` powers the Add-text tile
(`shouldDisplayPreview={!isDraggingOverTimeline}`), Pexels tiles and transition
tiles (`research/01_TEXT.md:256-263`, `research/08_MENUS_TOOLBARS.md:603-649`).

### 20.4 Interconnection recap for shared state

- **Panel visibility** (§4.1) is React context only; GPUI owns the same 9 flags in
  `ui/panel_visibility.rs:22` — a direct port target.
- **Editor context** is the engine store singleton `window.__engineStore`
  (`research/09_BACKEND.md:396-400`); selectors are pure functions in
  `engine/selectors/part_01.ts` (443 lines) and `part_02.ts` (286)
  (`20_FILE_INVENTORY.md:541-542`).
- **Tab stores**: menu rail `ui.activeMenuItem` (engine `SET_LAYOUT`),
  subtitle Radix local `defaultValue="edit"`, control-item `floatingControl`,
  `typeControlItem`, `labelControlItem` (engine `ui` fields,
  `research/09_BACKEND.md:253`).
- **Bridge/IPC**: the single dispatch boundary `dispatch-facade.ts` (329 lines,
  `20_FILE_INVENTORY.md:304`) funnels every component write through local reducer
  + optional `octavius_dispatch` mirror; native authority makes Rust the sole
  undo owner (`research/09_BACKEND.md:258-303`, `:306-322`).
