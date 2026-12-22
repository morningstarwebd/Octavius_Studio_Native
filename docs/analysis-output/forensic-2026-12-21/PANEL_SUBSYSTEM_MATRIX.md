# Panel and Subsystem Matrix

**Date:** 2026-12-21 · **Repository:** `D:/Octavius_Studio_Native` at `e0e39ab8d` (working tree dirty).
**Verification vocabulary:** `Source-traced` (code path read) · `IPC-measured` (command exists in the 275 registered surface) · `Runtime-tested` (executed in this investigation) · `Unverified` (static only / not traced).
No live application launch was possible, so **no panel is runtime-verified**; reachability below is static.

## 1. Layout panels and their visibility keys

Source: `apps/editor-ui/src/features/editor/panel-visibility-context.tsx:8-34`.

| Panel key | Default | Rendered by | State owner | Notes |
|---|---|---|---|---|
| `projectPanel` | on | Project Media panel (`panels/project-panel.tsx`, 1,277 lines) | engineStore + uploadStore + sourceMonitorStore | Uses native media ingest IPC |
| `effectControls` | on | `panels/effect-controls-panel.tsx` (tabs: effects / text / subtitle) | engineStore, keyframeStore | Tab container in `layout/sidebar-panels.tsx:52-82` |
| `preview` | on | Program Monitor (`scene/`, `player/native-preview.ts`) | engineStore + native transport mirror | Native preview stream + WebGPU canvas |
| `sourceMonitor` | on | `panels/SourceMonitor.tsx` | sourceMonitorStore | 8 `octavius_source_*` commands |
| `audioMeters` | off | **No component renders it** (confirmed panel key with no surface) | none | Phantom panel key |
| `keyframePanel` | on | `panels/keyframe-panel.tsx` (871 lines) + strip/editor | keyframeStore | Window ▸ Keyframe Panel |
| `timeline` | on | `timeline/` | engineStore + drag session | Main editing surface |
| `videoScopes` | off | `panels/video-scopes-panel` | panel visibility + engine `showVideoScopes` | TS computes scopes locally; `octavius_compute_scopes` registered but unused |
| `rotoscopePanel` | off | `panels/rotoscope/rotoscope-panel.tsx` (807 lines) | panel visibility + engine | Matte staging IPC, mask commands |
| `audioLab` | off | `panels/audio-lab/AudioLabWrapper.tsx` | panel visibility | `octavius_audio_lab_process/apply` |
| `aiChat` | off | `ai/ui/ai-panel.tsx` | ai-store (zustand, not persisted) | AI gateway IPC; credentials in OS keyring |

## 2. Product surfaces beyond the layout keys

| Surface | UI component | State owner | IPC / native subsystem | Persistence | Reachability (static) | Verification |
|---|---|---|---|---|---|---|
| Menu bar (9 menus) | `menu-bar.tsx` | local open state + engine gates | dispatch on edit actions | none | Always | Source-traced; 26 shortcut labels vs 9 registered handlers |
| Find dialog | `menu-bar.tsx:1143-1168` | local | seek drivers | none | Ctrl+F | Source-traced |
| Keyboard shortcuts dialog | `layout/keyboard-shortcuts-dialog.tsx` | shortcut registry + overrides | none | `octavius.shortcuts.v1` | Help menu / Ctrl+Alt+K / Preferences | Source-traced |
| Preferences | `settings/preferences-dialog.tsx` | app preferences + preview quality + registry | none | `octavius.app-preferences.v2` | Edit ▸ Preferences | Source-traced; some preferences are inert (snap default, playback quality duplicate) |
| Project / Sequence settings | `settings/project-settings-dialog.tsx`, `sequence-settings-dialog.tsx` | engineStore | dispatch | with project | File / Sequence menus | Source-traced |
| Transition panel | `panels/transition-panel.tsx` (692 lines) | engineStore via `useSyncExternalStore` | dispatch | project | Right sidebar | Source-traced |
| Effect Controls detail panels | `panels/effect-controls*`, `lumetri-color-panel`, `curves-section`, `transform-section`, `tint-panel`, `color-balance-panel`, `hsl-section`, etc. | engineStore + keyframeStore | dispatch | project | Effect Controls tab | Source-traced (panel scan); not every control traced |
| Text properties | `panels/text-properties-panel.tsx` | engineStore | dispatch | project | Effect Controls tab | Source-traced |
| Subtitle editor | `panels/subtitle-panel.tsx` → `subtitle-edit-panel.tsx` → `caption-preview.tsx` | engineStore | dispatch | project | Effect Controls tab | Source-traced |
| Caption model setup / generation overlay / import | `captions/model-setup-dialog.tsx`, `timeline/header.tsx:248-443`, `timeline/caption-import-dialog.tsx` | local + engineStore | `octavius_captions_*` | models in app data; captions in project | Timeline header | Source-traced; listener leak confirmed |
| Keyframe editor strip | `panels/keyframe-editor-strip.tsx` (350 lines) | keyframeStore | dispatch | project | Timeline toggle | Source-traced |
| Audio Graph | `panels/audio-graph-panel.tsx`, `audio-effect-graph.tsx` (1,749 lines) | local state | dispatch / audio commands | project | Audio Lab / graph mount | Source-traced (panel scan); deep wiring unverified |
| Audio Lab | `panels/audio-lab/AudioLabPanel.tsx` (887 lines, 30 `useState`) | local | `octavius_audio_lab_process/apply` | project | Timeline context menu | Source-traced |
| Ripple delete preview | `panels/ripple-delete-preview-panel.tsx` (498 lines) | local | dispatch | none | Ripple gesture | Source-traced |
| Preset gallery / preset dropdown | `panels/preset-gallery-panel.tsx`, `preset-dropdown.tsx` | presetStore | none (local presets) | localStorage | Effects panels | Source-traced |
| Timeline markers | `panels/timeline-markers.tsx` (575 lines) | markerStore | dispatch | project | Timeline | Source-traced; marker navigation bypasses native seek |
| Session health notice | `panels/session-health-notice.tsx` | local | `octavius_audio_session_stats` | none | Audio session | Source-traced |
| HSL eyedropper context | `panels/hsl-eyedropper-context.tsx` | local | none | none | Colour panels | Source-traced |
| Mask drawing context | `panels/mask-drawing-context.tsx` | local | mask commands | project | Rotoscope / masks | Source-traced |
| Panel animation layer | `panels/panel-animation-layer.tsx` (633 lines) + genie | panel visibility provider | none | workspace storage | Always | Source-traced; workspace save/load handlers unreachable |
| Browser agent | `features/browser-agent` + shell Chromium host | workspace visibility store | `browser_*` IPC | session state | Window ▸ Browser | Source-traced; Chromium/CDP substrate |
| Export workspace (`/export`) | `src/app/export/page.tsx` + `export-workspace/*` | local hook; engineStore **empty on route load** | `octavius_export_*` | presets in localStorage | File ▸ Export ▸ Export Workspace | Source-traced; **disconnected from project state** |
| Connector export modal | `connector-export-modal.tsx` | local | `@octavius/connector` package | none | File ▸ Export ▸ Premiere/Resolve | Source-traced |
| Save Version / History / Recovery | `history/*.tsx` | VCS client | VCS commands (disabled) | octavius-format | **Unreachable** (both kill switches off) | Source-traced |
| Legacy captions / MenuItem / ControlItem family / BasicCaption / CaptionWords / FloatingControl pickers | `menu-item/*`, `control-item/*` | layout store `activeMenuItem`/`floatingControl` (**never set**) | dead event bus | none | **Unreachable dead code** | Source-traced |

## 3. Native subsystem reachability (summary)

| Native subsystem | Reachable from UI? | Evidence |
|---|---|---|
| Dispatch / reducer / history | Yes | 275 registered commands; bridge gate PASS |
| Media ingest / asset store | Yes | Project Media + media toolbar |
| Preview / playback / frame delivery | Yes | Program Monitor drivers |
| Audio session | Yes | Transport + Audio Lab |
| Export runtime | Yes (route), but export workspace loses project context | `/export` disconnect finding |
| Captions / Whisper | Yes | Timeline header; model download required |
| AI gateway | Yes | AI chat (credentials in keyring) |
| Browser host | Yes | Window ▸ Browser; Chromium |
| VCS | **No** (disabled) | Rust + TS kill switches |
| Native crash recovery | **No** (gated by TS VCS switch) | recovery dialog scans through disabled client |
| Proxy / optimized media | **No** end-to-end | `ProxyBinding` used only in tests |
| Media GC / remove-media-asset | **No** | no command exists |

## 4. Cross-cutting UI defects (from the traced investigation)

- Shortcut labels are largely false affordances (26 menu labels, 19 catalog labels vs 9 registered handlers); the reverse gap also exists (real bindings missing from the shortcuts dialog).
- Shift+Delete runs two handlers; bare-key tool shortcuts lack dialog/repeat guards; effect-clipboard chords hijack inputs.
- Ctrl+S is bound to the disabled VCS client (silent no-op) and fires inside text inputs.
- Caption-words regroup dispatches to a dead event bus; caption semantic score is constant 1.0; caption accuracy is unmeasured; progress listener leaks; a hardcoded Google Fonts URL is used despite bundled fonts.
- `/export` loses the project context on navigation, yielding a zero-length export window in the UI's own metadata.
- Workspace save/load/delete, audio meters and the legacy menu/control family are implemented but unreachable.
