# 2. React → GPUI migration inventory

All paths are relative to `apps/editor-ui/src/features/editor/` unless noted.
**[V]** = verified in source. Behaviour notes are the contracts that must survive.

## 2.1 Shell and workspaces

| React source | GPUI target | Behaviour to preserve |
|---|---|---|
| `editor.tsx` (`EditorShell`) | `shell::AppShell` | Four workspaces, `EditorProvider` equivalents, responsive branch |
| `navbar.tsx` | `shell::Navbar` | 48px, grid 320/1fr/320, undo/redo mod+z / mod+shift+z / mod+y |
| `menu-bar.tsx` | `shell::MenuBar` | Workspace submenu, Browser toggle |
| `editor-notice.tsx` | `shell::Notice` | last-only queue, Enter/Escape, backdrop dismiss |
| `panels/color-workspace.tsx` | `workspaces::Color` | tool rail, gallery, viewer, 6-up scopes, keyframe spline dock |
| `panels/audio-workspace.tsx` | `workspaces::Audio` | CSS grid → flex; 180px library, 268–300px inspector |
| `panels/agenting-workspace.tsx` | `workspaces::Agenting` | Agent panel + preview/inspector + full-width timeline |
| `layout/editor-areas.tsx` | `shell::WorkspaceHost` | resizable 25/55/20/24, 59/41, 60/40, 70/30; 8px handles |
| `layout/sidebar-panels.tsx` | `shell::SidePanels` | tab strip, right-side tabs, empty state |
| `panel-visibility-context.tsx` | `shell::PanelVisibility` | 9 panel ids and their defaults |
| `panels/genie-animation.ts` | `shell::PanelMotion` | hide 420/show 380ms, reduced-motion instant |

## 2.2 Performance-critical surfaces

| React source | GPUI target | Behaviour to preserve |
|---|---|---|
| `timeline/timeline.tsx` | `panels::timeline::Timeline` | selection, keyboard, scrub, drop placement |
| `timeline/ruler.tsx` | `panels::timeline::Ruler` | nice-interval ticks, drag scrub, native seek session |
| `timeline/playhead.tsx` | `panels::timeline::Playhead` | imperative position, `DRAG_THRESHOLD=3`, rAF-throttled seek, synchronous release commit |
| `timeline/timeline-drag-session.ts` | `panels::timeline::DragSession` | local-only writer during drag, magnetic snap, ONE native batch on release, Escape snapshot restore |
| `timeline/timeline-trim-handler.ts` | `panels::timeline::Trim` | ripple/slip/slide semantics |
| `timeline/track-headers/` | `panels::timeline::TrackHeaders` | `TRACK_LABEL_WIDTH=140`, lock/hide/mute, 24–72px resize |
| `timeline/items/timeline-clip.tsx` | `panels::timeline::Clip` | video `#8B6FE8`/25, audio `#5B7290`/25, image `#7C5CFF`/20, text `#B45309`/25 |
| `timeline/items/audio-waveform.tsx`, `timeline/interactive-waveform.tsx` | `panels::timeline::Waveform` | mirrored canvas bars, `HANDLE_WIDTH=8`, `MIN_TRIM_MS=100` |
| `engine/time-scale.ts`, `lib/timeline-math.ts` | shared Rust time module | canonical time math — port, never fork |
| `scene/scene.tsx`, `scene/native-preview-surface.tsx` | `panels::monitor::ProgramMonitor` | canvas pixels; overlays withheld while native surface active |
| `scene/preview-transport.tsx` | `panels::monitor::Transport` | 2px progress, step/play/step, volume/mute, tabular timecode; `skipPlayhead:false` |
| `panels/video-scopes/compute-scopes.ts` / `render-scopes.ts` | `panels::scopes::*` | Waveform/RGB Parade/Vectorscope/Histogram, ~30fps |
| `panels/audio-workspace/core-console.tsx` + `mixer-strips.tsx` + `channel-strip.tsx` | `panels::mixer::*` | faders, pan, EQ, dynamics, meters, spectrum |

## 2.3 Inspectors and dialogs

| React source | GPUI target | Behaviour to preserve |
|---|---|---|
| `panels/effect-controls-panel.tsx` | `panels::inspector::EffectControls` | `PropertyRow` owns keyframe + drag semantics: keep separate from generic `FieldRow`; `kfEpsilon`, `beginEffectDrag/tick/endEffectDrag`, auto-keyframe |
| `panels/keyframe-editor-strip.tsx` | `panels::inspector::KeyframeEditor` | `LEFT_COL_PX=176`, height 150–320 (default 210) |
| `panels/project-panel.tsx` | `panels::MediaBrowser` | folders, grid/list, search, context menu, pointer media drag |
| `panels/color-workspace/tools/basic-correction-card.tsx` | `panels::color::BasicCorrection` | only tool that actually grades; the other six are prop-ignoring stubs — do not invent behaviour |
| `components/ui/dialog.tsx`, `context-menu.tsx`, `components/shared/portal-overlay.tsx` | `ui::Dialog`, `ui::ContextMenu` | Escape dismisses topmost surface and restores focus |
| `timeline/timeline-dialogs.tsx`, `clip-context-menu.tsx` | `ui::*` | Rename/Speed dialogs; 14 `LABEL_COLORS` |

## 2.4 Design-token translation

**[V]** Source of truth: `apps/editor-ui/src/app/globals.css` (not `verify/N1_SHELL.md`,
which quotes an older palette). Exact values:

| Token | Value | GPUI use |
|---|---|---|
| `--background` | `#101014` | root shell background |
| `--foreground` | `#E6E6EC` | primary text |
| `--card` / `--popover` | `#17171C` / `#202027` | panel / popup surfaces |
| `--secondary` / `--muted` | `#1E1E26` / `#1B1B21` | controls / inactive |
| `--border` / `--input` | `#34343E` / `#202027` | borders / inputs |
| `--primary` | `#A78BFA` | active accent |
| `--destructive` | `#ff6b61` | destructive state |
| `--pc-accent-deep` / `--pc-playhead` | `#7C5CFF` / `#EF4444` | accent glow / playhead |
| `--radius` | `0.5rem` (8px) | panel radius; buttons 5px, inputs 4px |
| fonts | Inter / JetBrains Mono | controls 10–11px, inputs 12px, tabular timecode |

**[D]** All values go into `apps/native-gpui/src/design_tokens.rs` as typed
constants. No raw hex in panel code. GPUI's default appearance is never used as
a substitute.

## 2.5 Scope exclusions (preserve as-is, do not convert in this migration)

VCS/history UI internals, AI agent domain logic, browser agent, media search,
Recordly domain logic and the WebGPU export pipeline remain outside this
migration per the existing plan's scope note. Their *panels* are still ported
where they are part of the four workspaces.
