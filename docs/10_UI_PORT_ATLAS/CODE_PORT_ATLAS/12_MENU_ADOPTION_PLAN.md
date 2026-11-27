# Menu / NAV / context-menu / Add-Track adoption plan — us vs FilmCraft

**Status:** research-complete plan, nothing implemented by this document.
**Date:** 2026-11-27.

## 0. What this document is for

It answers four questions exhaustively:

1. What exactly is in our NAV bar, its dropdown menus, our context menus, our Add Track menu, and every other menu-like option list?
2. What exactly is in the FilmCraft donor's equivalent surfaces?
3. Which FilmCraft options are already in our product (fully, partially, or as a dead label), which are truly absent, and which must be adopted?
4. What is the exact user experience of every row — label, order, shortcut, checkmark, disabled state, tooltip, click result, dialog/buttons, and undo behaviour?

### 0.1 The three code surfaces (important — do not conflate them)

| Tag | Surface | Path | Role in this plan |
|---|---|---|---|
| **R** | React editor UI | `apps/editor-ui/src/features/editor/**` | The **authoritative UX contract**. This is what a user sees and clicks in the web/native-shell editor. |
| **G** | Native GPUI port | `apps/native-gpui/src/**` | The native shell. P09/P10 adopted a subset; most R menus are still static labels there. |
| **F** | FilmCraft donor | `filmcraft-main/crates/ui-egui/src/**`, `filmcraft-main/apps/filmcraft/src/native_menu.rs` | The **adoption source**. Its menus are generated from engine command specs; it is Premiere-shaped. |

When this plan says "ours", it means **R first, G second**. When it says "adopt", it means: bring an F capability or a wired R behaviour into the surface that lacks it.

### 0.2 Status codes used in every table

| Code | Meaning |
|---|---|
| **W** | Wired — click dispatches a real command / opens a real working dialog. |
| **C** | Conditional — enabled only when a selection/clip/clipboard/permission predicate holds; otherwise greyed with tooltip. |
| **D** | Hard-disabled — always grey, tooltip `Currently not available`, click does nothing. |
| **S** | Stub — looks enabled (or is a dead label) but the click only shows a notice, closes the menu, or has no handler. |
| **L** | Local UI state only — toggles a panel/flag, no engine command. |
| **V** | Verify-only — reachable only through `OCTAVIUS_GPUI_VERIFY` state injection, not a production click path. |
| **F-only** | Present in FilmCraft, absent or dead in ours → adoption candidate. |
| **OOS** | Out of scope by standing owner decision (VCS/branching, connectors, recording, screen capture, export-runner internals, audio DSP supersession). Preserve as stub; never fake it. |

### 0.3 Decisions taken (no question was escalated; see §0.4)

| # | Decision | Reasoning |
|---|---|---|
| D1 | Target both R and G; use R as the UX contract and F as the feature source. | P09/P10 check cards define R as the captured baseline; G is the port that must catch up. |
| D2 | Adopt F items in four tiers (§7), not all at once. | F has ~250 menu rows and ~40 context menus; many need subsystems that do not exist in the host engine. |
| D3 | A dead label stays disabled until a real command exists. | `menu_rails.json:133-135`: "SFX, VoiceOver, ControlAllItems are documented stubs in React — do not fake them". Also `03_PANEL_ADOPTION_PLAN.md:35-41`. |
| D4 | Do not re-litigate superseded donor work. | `ADOPTION_MATRIX.md:75-81` and `06_FILMCRAFT_EXCLUSIVE_FUNCTIONALITY.md:10,78`: audio DSP is hand-written, "ADOPT FILMCRAFT" is not endorsed. That ledger has **zero menu rows** — it is not menu evidence. |
| D5 | No pixel-parity claims. | R24/R25/R26 captures predate glyphs, use manual landmark alignment at different client scales; metrics are indicative only (`p10_context_menus_compare.json:8,68-75`). |
| D6 | Preserve documented quirks unless explicitly in scope: ~50 disabled rows, 16px seams, 220×624 clip menu, label submenu at x+223/y+300 z=110, 14 swatches, 4 track rows, Unicode glyphs in G (no icon font / no z-index). | `03_PANEL_ADOPTION_PLAN.md:38-41`, `P10_context_menus_check.json:24-35`. |
| D7 | `Sequence ▸ Add Tracks…` in R is a **defect**, not a design choice: it creates one `V{max+1}` track instead of opening the modal. Fix in Wave 0. | `menu-bar.tsx:1076-1086` vs `add-tracks-modal.tsx` + `modal-add-track.json`. |
| D8 | Global `Ctrl/Cmd+S` = save VCS version; `File ▸ Save` = save project file. Keep both, but surface the distinction in the UI. | `navbar.tsx:112-144` and `174-206`. |

### 0.4 Sources read (full paths)

- F menus: `filmcraft-main/crates/ui-egui/src/menus.rs:24-147,430-622` (`MENUS`, `UI_COMMANDS`, `menu_items()`, `invoke`, in-window bar); `.../header.rs:28-170`; `.../panels/menu_dialogs.rs:52-97,258-789`; `filmcraft-main/apps/filmcraft/src/native_menu.rs:11-116`.
- F command trees: `filmcraft-main/crates/engine/src/commands.rs:634-1696`, `clip_ops.rs:47-275,278-316`, `project_tools.rs:87-256,278-313`, `sequence_tools.rs:58-215`, `color.rs:22-42`, `captions.rs:224-505`, `graphics.rs:653-863`, `proxies.rs`, `remix.rs`, `multicam.rs`, `transcript.rs`.
- F context menus: `ui-egui/src/panels/timeline.rs:1587-1621,2076-2118` (clip), `timeline_automation.rs:102-118,224-229`, `monitor.rs:271-335`, `monitor_view.rs:645-698`, `effect_controls.rs:129-143,424-449`, `effects.rs:175-186`, `presets.rs:45-58`, `masks.rs:105-131,571-581`, `mixer.rs:221-274,388-452,480-530,541-629,949-957`, `media_browser.rs:139-161,329-435,555-563,718-784`, `project_views.rs:204-315,463-468,492-524,956-1032`, `project.rs:560-819`, `scopes.rs:101-228`, `reference.rs:71-89`, `timecode.rs:125-166`, `text.rs:108-124`, `voiceover.rs:43-67`, `tools.rs:45-74`, `dock.rs:640-717`, `panels/mod.rs:187-253`.
- F Add Tracks: `ui-egui/src/panels/dialogs.rs:156-282` (Add Tracks), `284-362` (Delete Tracks), opened at `menus.rs:333-347`.
- R: `apps/editor-ui/src/features/editor/navbar.tsx`, `menu-bar.tsx`, `timeline/clip-context-menu.tsx`, `timeline/context-menu.tsx`, `timeline/timeline-context-menu-manager.tsx`, `timeline/add-tracks-modal.tsx`, `timeline/delete-track-modal.tsx`, plus every file named in §2–§6.
- G: `apps/native-gpui/src/ui/navbar.rs`, `ui/menu_rails*.rs`, `ui/context_menus.rs`, `ui/context_menu_actions.rs`, `ui/label_submenu_model.rs`, `ui/track_menu_model.rs`, `ui/shortcut_model.rs`, `ui/PANEL_48_menu_patch.rs`, `shell.rs`.
- Existing atlas: `docs/10_UI_PORT_ATLAS/gpuui_conversion/research/08_MENUS_TOOLBARS.md:200-463,846-882`; `.../schema/panels/{navbar,menu_rails,window_menu}.json`; `.../04_CHECK_CARDS/P09_navbar_menus_check.json:4,24-30`; `.../04_CHECK_CARDS/P10_context_menus_check.json:24-55`; `.../09_PANEL_WORK/P09_navbar_menus/README.md:13-48`; `.../P10_context_menus/README.md:19-82`; `.../all-about-front-end/measurements/*menu*.json`, `context-menu-timeline.json`, `effect-context-menu.json`, `timeline-label-submenu.json`, `modal-add-track.json`.

**Mojibake caveat:** the measurement JSONs contain `ΓÇª`=`…`, `Γû╢`=`▸`, `ΓåÆ`=`→`. Decode before pasting strings. Labels in this document are taken from source, not the JSONs.

---

## 1. Surface map — every menu-like place in the product

| # | Surface | R | G | F |
|---|---|---|---|---|
| 1 | NAV bar chrome + workspace pills + VCS strip | W | W/L | Header mode tabs + quick export + workspaces (`header.rs:28-170`) |
| 2 | Menu bar: File, Edit, Clip, Sequence, Markers, Graphics & Titles, View, Window, Help | W/D/S mix | 9 static labels; only Window opens | 9 menus generated from command specs (`menus.rs:430-450`) |
| 3 | macOS native app menu | n/a | n/a | `FilmCraft` app menu + Help (`native_menu.rs:30-51`) |
| 4 | Clip right-click menu | 28 rows + separators | 28 rows, 7 stubs | `CLIP_MENU` `timeline.rs:1587-1621` |
| 5 | Label swatch submenu | 13 + None, z=110 | 13 + None, z=110 (paint order) | 16 labels (`clip_ops.rs:42-55`) |
| 6 | Track-header right-click menu | 4 rows + separator | 4 rows + separator | No track right-click menu in F |
| 7 | Timeline wrench/settings popup | no dedicated menu | no dedicated menu | `timeline.rs:1117-1137` |
| 8 | Mask row right-click | 5 rows | not ported | `masks.rs:126-131` (Delete Mask only) |
| 9 | Applied-effect row right-click | 4 rows | not ported | `effect_controls.rs:129-143`, `presets.rs:45-58` |
| 10 | Keyframe right-click | curve point deletes immediately | not ported | `effect_controls.rs:424-449` (7 interpolation modes + Clear) |
| 11 | Scope-context menu (audio FX) | 2 rows | not ported | n/a |
| 12 | Project panel: asset/folder/empty-space/column/≡ menus | 4 menus + folder picker | `Create New` 3 rows only, rest inert | `project.rs:640-819`, `project_views.rs:204-292,294-315,463-468,492-524,956-1032` |
| 13 | Media browser menus | asset-category dropdowns | rails drawer (verify-only) | `media_browser.rs:139-161,329-435,555-563,718-784` |
| 14 | Monitor wrench / zoom / resolution popups | display-mode control, guides popover | no | `monitor.rs:271-335`, `monitor_view.rs:645-698` |
| 15 | Mixer panel/FX/send/routing/automation menus | audio-workspace equivalents | no | `mixer.rs:221-274,388-452,480-530,541-629,949-957` |
| 16 | Scopes right-click/wrench | scopes panel | local scopes overlay | `scopes.rs:101-228`, `reference.rs:71-89` |
| 17 | Tool palettes / timeline toolbars | 2 toolbars + media toolbar | tool rail + media toolbar | `timeline.rs:1087-1140`, `tools.rs:45-74` |
| 18 | Export UI: presets, format, queue, settings tabs | full export workspace | 2-state popover, Export Now closes only | `export_mode.rs:309,410,1191-1274`, quick export in header |
| 19 | History/versioning menus | history modal + branch dropdown + MoreVertical stub | no | n/a (VCS is OOS) |
| 20 | AI model menu / slash palette / workspace overflow | W | no | n/a (AI is OOS) |
| 21 | Keyboard Shortcuts dialog | real rebindable dialog | static, verify-only | `shortcuts_dialog.rs:200-286,736-789` (Save As, Delete, Export, Import, preset/context, key assign, Undo/Redo) |
| 22 | Add Tracks modal / Delete Tracks modal | 5-section modal / 4-section modal | stubs in context menu | 3-section Add Tracks dialog / Delete Tracks dialog |
| 23 | Dock panel tab right-click / overflow | panel toggles via Window menu | no | `dock.rs:640-717`, `panels/mod.rs:187-253` |
| 24 | Guide/template/multicam/voice-over dialog menus | guides popover | no | `monitor_view.rs:727-823`, `multicam.rs:91-196`, `voiceover.rs:43-67` |

---

## 2. NAV bar — exact inventory

### 2.1 Our NAV bar (R) — left to right

| # | Control | Exact label / glyph | UX / action | Status |
|---|---|---|---|---|
| 1 | Logo + app name | `Octavius Studio` | Static brand, `pointer-events-auto`. | static |
| 2 | Undo | `Icons.undo` (icon only) | `performUndo()` → native Rust history, hydrate local truth. `disabled={!canUndo}`. Only visible at `2xl`. | W |
| 3 | Redo | `Icons.redo` | `performRedo()`. Same visibility/disabled rules. | W |
| 4 | Menu bar | `File Edit Clip Sequence Markers Graphics & Titles View Window Help` | Hover or click opens dropdown; right-click on header also opens it. Full inventory in §3. | W/D/S |
| 5 | Workspace pills | `Edit`, `Agenting`, `Color`, `Audio` | `setWorkspace(...)`; active pill highlighted. | W |
| 6 | VCS strip | branch badge (`GitBranch` + branch name + colour), `v{sequence_number}`, `Saved`/`Unsaved` dot | Status only; amber pulsing dot = dirty, emerald = saved. 5 s poll + `octavius-vcs-changed` event. | static (OOS) |
| 7 | `+ Save Version` | text button | Opens `SaveVersionDialog`: `Version Name (optional)`, `Description or Notes (optional)`, `Quick Save (Auto Name)`, `Cancel`, `Save Version`. Ctrl+S does the same with auto-name `Snapshot {time}`. | W |
| 8 | `History` | `HistoryIcon` | Opens `HistoryWorkspaceModal`: tabs `History`, `Branches`, `Compare`, `Milestones`; toolbar `Save Version`, `New Branch`, branch dropdown, status pills; bottom `Revert`, `Cherry-pick` (notice only), `Create Branch`, `Create Milestone`. Per-version `MoreVertical` is decorative (S). | W/S |
| 9 | `Agent X` | title `Toggle Agent X` | Toggles `aiChat` panel. | L |
| 10 | `Export` popover | purple `Export` button, disabled while exporting | Popover `Export settings`; nested format button `{MP4|JSON} ▾` → `MP4` / `JSON`; main `Export` → `routeExport`/`startExport({backend:"native"})`; mounts `DownloadProgressModal` and `NativeExportSetupModal` (`Detect`, download buttons, `Close`). | W |
| 11 | Hidden file input | `MEDIA_ACCEPT` | Triggered by `File ▸ Import…` and toolbar upload. | W |

Dead code in R navbar: `handleCreateProject = async () => {}` (`:311`), `ResizeVideo` popover with `16:9 1920×1080`, `9:16 1080×1920`, `1:1 1080×1080` (`:673-758`) is never rendered, unused `nativeExportConfig` import.

### 2.2 Our NAV bar (G)

| Control | Label | Status |
|---|---|---|
| Brand | `▣ Octavius Studio` | static |
| History | `↶` Undo, `↷` Redo | W — real `EditorCommand::Undo/Redo` via bridge (`navbar.rs:48-68,179-180`) |
| Menu labels | `File Edit Clip Sequence Markers Graphics & Titles View Window Help` | 8 static; only `Window` toggles the dropdown (`navbar.rs:195-203`) |
| Pills | `Edit ✎`, `Agenting ✧`, `Color ◐`, `Audio ♫` | W — `SetWorkspace` (`navbar.rs:72-114`) |
| `Agent X` | text | L — toggles `ai_chat` |
| `Export` | text | L — opens popover; `Export Now` only closes it (no export command) |

### 2.3 FilmCraft header (`header.rs`)

`Home` → Import mode; mode tabs `Import`, `Edit`, `Export`; in-window menu bar; icon buttons `Full screen`, `Volume` (status string only), `Search` → Effects panel, `Progress` → Export mode; `Quick Export` popup (`Close`, `File Name & Location`, preset list, `Estimated file size: …`, `Export`); `Workspaces` popup (workspace names, `Reset to Saved Layout`); `Discord` button. macOS-only app menu (`native_menu.rs:30-51`): `FilmCraft` → `About FilmCraft`, `Join the ArtCraft Discord…`, `Settings` (15 categories, `Cmd+,` for General), `Hide`, `Hide Others`, `Quit`; `Help` registered as the help menu (`F1`).

**Adoption decisions for NAV:** G must gain real File/Edit/Clip/… dropdowns (Wave 5 structural). R's dead `ResizeVideo` can be revived as a real canvas-size menu if F has no equivalent — F does not; keep as OOS unless requested. F's `Quick Export` is covered by R's export workspace (W); G's popover needs the real export command (Wave 0).

---

## 3. Menu-bar dropdowns — all nine menus, item by item

Shared R UX (from `menu-bar.tsx:88-207`): disabled rows render at 40% opacity with `cursor-not-allowed`, `title` = tooltip or `Currently not available`, and repeat the tooltip on hover in a `z-[10001]` bubble. Checked rows show `Check`; clicking a checked row **keeps the menu open** so several panels can be flipped. Submenus open on hover or click and render to the right. Clicking outside closes; right-click on a header opens the same dropdown. F uses `ui.menu_button`; checkmarks come from `view.*`/language/workspaces; shortcuts are user-rebindable via `session.shortcuts.primary(id)` (`menus.rs:468,491`), so the strings below are defaults.

### 3.1 File

**Our R rows, in order** (`menu-bar.tsx:310-366`):

| # | Item | Shortcut | State | Exact UX / action | F counterpart |
|---|---|---|---|---|---|
| 1 | `New ▸` | — | submenu | Children in order: `Project…` D, `Production…` D, `Team Project…` D, `Sequence…` D, separator, `Add Track…` W → `opentrackmodal` → Add Tracks modal. | F `New ▸` has 14 real items (below). |
| 2 | `Open Project…` | `Ctrl+O` | W | Native path picker → `loadProject` → `hydrateFromNativeProject`; notice `Project opened.` / `Open is unavailable outside the desktop app.` | `Open Project… Cmd+O` |
| 3 | `Open Production…` | — | D | tooltip `Currently not available`; no click. | — |
| 4 | `Open Team Project…` | — | D | no click. | — |
| 5 | `Open Recent ▸` | — | S | Only child `No recent files` (D). F has no recent menu. | — |
| 6 | `Close` | — | D | no click. | `Close Cmd+W` |
| 7 | `Close Project` | — | D | no click. | `Close Project Cmd+Shift+W` |
| 8 | `Close All Projects` | — | D | no click. | `Close All Projects` |
| 9 | `Save` | `Ctrl+S` | W | `pickProjectPath("save")` → `saveProject`; notice `Project saved (N bytes).` **But global Ctrl+S saves a VCS version — see D8.** | `Save Cmd+S` |
| 10 | `Save As…` | — | W | Always prompts for path. | `Save As… Cmd+Shift+S` |
| 11 | `Save a Copy…` | — | D | no click. | F-only → adopt |
| 12 | `Save as Template…` | — | D | — | F-only → adopt |
| 13 | `Save All` | — | D | — | F-only → adopt |
| 14 | `Revert` | — | D | — | F-only → adopt |
| 15 | `Link Media` | — | D | — | F-only → adopt |
| 16 | `Make Offline` | — | D | — | F-only → adopt |
| 17 | `Import…` | `Ctrl+I` | W | Opens hidden media file input → `handleFileUpload`. | `Import… Cmd+I` |
| 18 | `Import Recent File` | — | D | — | — |
| 19 | `Search Adobe Stock` | — | D | — | OOS (stock integration absent) |
| 20 | `Export ▸` | — | submenu | `Media… Ctrl+M` W → export; `Export Workspace…` W → `/export`; `Send to Adobe Media Encoder` D; `Captions` D; `EDL` D; `OMF` D; `AAF` D; `Final Cut Pro XML` D; separator; `Octavius → Premiere Pro…` W; `Octavius → DaVinci Resolve…` W. | F `Export ▸` has 11 real items (below) |
| 21 | `Get Media File Properties` | — | D | — | F-only → adopt |
| 22 | `Project Settings` | — | D | — | F-only → adopt |
| 23 | `Production Settings` | — | D | — | — |
| 24 | `Project Manager` | — | D | — | F-only → adopt |
| 25 | `Exit` | — | D | — | F `Quit` (macOS app menu) |

**FilmCraft File items absent/dead in ours (adopt list, in F order):**

| F item | Shortcut | Gate | What it does / dialog |
|---|---|---|---|
| `Project…` | `Cmd+Alt+N` | always | New project. **Adopt** (our `Project…` is D). |
| `Demo Project` | — | always | Opens bundled demo. Optional adopt. |
| `Sequence…` | `Cmd+N` | always | New sequence. **Adopt** (our `Sequence…` is D). |
| `Sequence From Clip` / `Bin From Selection` / `Search Bin` / `Offline File…` | `Shift+B` / `Shift+B` / — / `Cmd+Shift+W` | selection / always | New from selection; Create Search Bin dialog; New Offline File dialog. |
| `Import From ▸ Demo Footage` | — | always | Demo media import. Optional. |
| `Export ▸ EDL…`, `Selection as FilmCraft Project…`, `Avid Log Exchange…`, `OpenTimelineIO…`, `Final Cut Pro XML…`, `FCPXML…`, `AAF…`, `OMF…`, `Motion Graphics Template…`, `Captions…` | — | sequence/selection/loggable media/caption track | Interchange + caption export; AAF/OMF without path opens the interchange-export settings dialog. **Adopt** the ones our engine can serialize; keep capability-gated. Our `Captions` D and four interchange D rows map here. |
| `Project Settings ▸ General… / Scratch Disks… / Ingest Settings…` | — | always | One tabbed Project Settings dialog (`menu_dialogs.rs:79,277-298,508-612`). **Adopt** (our `Project Settings` D). |
| `Get Media File Properties for ▸ File… / Selection…` | `Cmd+Shift+H` | selection | Native picker then Properties dialog. **Adopt**. |
| `Save a Copy…`, `Save as Template…`, `Save All`, `Revert`, `Recover Unsaved Changes…`, `Project Manager…` | `Cmd+Alt+S` for Save a Copy | always | Revert confirm (`Yes`/`No`); Recover dialog (`Discard`/`Recover`/`Not Now` + session radios); Project Manager (`Collect`/`Consolidate`, preset, `Exclude Unused`, handles, proxies, previews, `Calculate`, sizes). **Adopt** where VCS does not already cover it. |

### 3.2 Edit

**Our R rows** (`menu-bar.tsx:367-457`):

| # | Item | Shortcut | State | Exact UX / action | F counterpart |
|---|---|---|---|---|---|
| 1 | `Undo` | `Ctrl+Z` | W | `performUndo()`; disabled when stack empty. | `Undo Cmd+Z` |
| 2 | `Redo` | `Ctrl+Shift+Z` | W | `performRedo()`. | `Redo Cmd+Shift+Z` |
| 3 | `Cut` | `Ctrl+X` | C `!hasActiveClip` | local + native clipboard, then `removeTransition`/`deleteClips`. | `Cut Cmd+X` |
| 4 | `Copy` | `Ctrl+C` | C | local + native clipboard. | `Copy Cmd+C` |
| 5 | `Paste` | `Ctrl+V` | C | native paste → `hydrateFromNativeProject`; off-shell local clone. | `Paste Cmd+V`, plus F-only `Paste Insert` |
| 6 | `Clear` | `Delete` | C `!hasSelection` | delete selected clips/transitions. | `Clear Backspace` |
| 7 | `Duplicate` | `Ctrl+Shift+/` | C | `cloneClip(activeClipId)`. | `Duplicate Cmd+Shift+/` |
| 8 | `Select All` | `Ctrl+A` | C | select all non-transition clips. | `Select All Cmd+A` |
| 9 | `Deselect All` | `Ctrl+Shift+A` | C | `clearSelection()`. | `Deselect All Cmd+Shift+A` |
| 10 | `Mark In` | `Shift+I` | C | `setMarkIn(playhead)`. **Note:** F puts Mark In/Out under **Markers**, not Edit. | F `Mark In I` (Markers) |
| 11 | `Mark Out` | `Shift+O` | C | `setMarkOut(playhead)`. | F `Mark Out O` (Markers) |
| 12 | `Clear In and Out` | `Shift+P` | C | `clearMarks()`. | F `Clear In and Out Cmd+Shift+X` (Markers) |
| 13 | `Find` | `Ctrl+F` | W | Opens in-app `Find Clips (Ctrl+F)` dialog: input `Clip name…`, buttons `Find`, `Next`, `Close`; Enter cycles, Escape closes; selects clip + moves playhead + drives native transport. | `Find… Cmd+F` opens F's Find dialog (different fields). |
| 14 | `Preferences ▸` | — | submenu, all D | ten dead children: `General`, `Audio`, `Auto Save`, `Captions`, `Labels`, `Media`, `Memory`, `Playback`, `Timeline`, `Trim`. | F has 15 real pages (below) |

**F-only Edit items to adopt:** `Paste Insert Cmd+Shift+V`; `Paste Attributes… Cmd+Alt+V` (dialog: motion/opacity/time-remapping/volume/channel volume/panner/effects/scale-times checkboxes); `Remove Attributes…` (same family); `Ripple Delete Shift+Delete`; `Select All Matching`; `Find Next`; `Select Label Group`; `Remove Unused`; `Consolidate Duplicates`; `Edit Original Cmd+E`; `Keyboard Shortcuts… Cmd+Alt+K` (ours lives in Help — W, no adoption needed); `Label ▸` 16 named colours (ours has 13 named labels in Clip ▸ + context menu — decide one canonical palette, see Wave 3); `Preferences ▸` 15 pages: `General… Cmd+,`, `Appearance…`, `Audio…`, `Audio Hardware…`, `Auto Save…`, `Color…`, `Graphics…`, `Labels…`, `Media…`, `Media Analysis & Transcription…`, `Media Cache…`, `Memory…`, `Playback…`, `Plugins…`, `Timeline…`, `Trim…` — all open one Preferences window on the chosen page with `Help`, `Reset…`, `Cancel`, `OK` (`settings.rs:47-65,486+`); `Language ▸` `English`, `日本語`, `Español`, `Português (Brasil)` (radio-checked; Japanese needs a CJK font).

### 3.3 Clip

**Our R rows** (`menu-bar.tsx:458-514`):

| # | Item | Shortcut | State | Exact UX / action |
|---|---|---|---|---|
| 1 | `Unlink` | `Ctrl+Shift+L` | C | Disabled unless linked + active clip (tooltip `Clip is not linked`). `unlinkClips(selectedIds)`. |
| 2 | `Link` | `Ctrl+L` | C | Requires ≥2 selected clips; `linkClips(selectedIds)`. |
| 3 | `Speed/Duration…` | `Ctrl+R` | S | Enabled with a clip, but the handler only shows the notice `Speed/Duration: open a clip in the timeline to adjust speed.` The real `SpeedDialog` exists only in the clip context menu. **Fix in Wave 0.** |
| 4 | `Nest…` | — | S | Notice `Nest: nesting is not yet supported in this build.` |
| 5 | `Enable` | — | C, checked | Toggles `details.enabled` on active clip + link group. |
| 6 | `Label ▸` | — | submenu | 13 rows: `Aqua`, `Blue`, `Cyan`, `Green`, `Magenta`, `Olive`, `Orange`, `Purple`, `Red`, `Rose`, `Sky Blue`, `Tan`, `Yellow`. Applies to every selected clip. **No `None` item here** (context menu has one). |
| 7 | `Rotoscope Subject…` | — | C | `setRotoscopePanelOpen(true)` + selects clip. |
| 8 | `Add Track…` | — | W | `opentrackmodal` → Add Tracks modal. |
| — | `clipActions.onRename` | — | dead | Defined at `:777-783` but never attached to a row. |

**F-only Clip items (adopt set, grouped):**

- Metadata/subclip: `Rename…`, `Make Subclip… Cmd+U`, `Edit Subclip…`, `Edit Offline…`, `Source Settings…`, `Timecode…`, `Frame Hold Options…`, `Add Frame Hold`, `Insert Frame Hold Segment`, `Field Options…`, `Interpret Footage…`, `Update Metadata…`, `Generate Audio Waveform`, `Scene Edit Detection…`.
- Video: `Scale to Frame Size` (W in ours via context menu), `Fit to frame` (W), `Fill frame` (ours D → adopt), `Time Interpolation ▸ Frame Sampling / Frame Blending / Optical Flow` (ours has the effect-controls selector but no menu row), `Audio Gain… G`, `Breakout to Mono`, `Extract Audio`.
- State: `Enable Shift+E`, `Link Cmd+L`, `Group Cmd+G`, `Ungroup Cmd+Shift+G`, `Speed/Duration… Cmd+R` (dialog — ours has it in the context menu only).
- Replace: `Replace With Clip ▸ From Source Monitor / From Source Monitor, Match Frame / From Bin`.
- Sync/multicam: `Synchronize…`, `Merge Clips…`, `Create Multi-Camera Source Sequence…`, `Multi-Camera ▸ Enable / Flatten`.
- Proxy/remix: `Proxy ▸ Create Proxies… / Attach Proxies… / Reconnect Full Resolution Media… / Detach Proxies`, `Remix ▸ Enable Remix / Remix Properties… / Revert Remix`.
- Timeline: `Insert ,`, `Overwrite .`, `Automate to Sequence…`, `Restore Captions from Source Clip`.
- All F Clip rows run through `Session::edit`/`edit_sequence`, i.e. **one undo step per command** — our adoption must preserve that.

### 3.4 Sequence

**Our R rows** (`menu-bar.tsx:515-542`):

| # | Item | Shortcut | State | Exact UX / action |
|---|---|---|---|---|
| 1 | `Sequence Settings…` | — | D | tooltip; no click. |
| 2 | `Add Tracks…` | — | W* | **Defect (D7):** creates one `V{maxNum+1}` track immediately via `createTrack("video") + addTrack`, does not open the Add Tracks modal. |
| 3 | `Delete Tracks…` | — | C | Gated on `!hasAnyClips` with tooltip `No tracks to delete` (wrong gate — should be track count); dispatches `opendeletetrackmodal`. |
| 4 | `Render Previews In-to-Out` | `Enter` | W | Dispatches `preview-render-in-to-out` with mark detail; tooltip `Render preview segments over the mark range (or the whole sequence)`. |
| 5 | `Cancel Preview Render` | — | W | Dispatches `preview-render-cancel`. |
| 6 | `Remove Edit` | — | D | `onAddEdit` declared with no producer. |
| 7 | `Remove All Edits` | — | D | `onAddAllEdits` declared with no producer. |

**F Sequence (exact order, `project_tools.rs:278-313`):** `Sequence Settings…`; `Render Effects In to Out Enter`; `Render In to Out`; `Render Selection`; `Render Audio`; `Delete Render Files`; `Delete Render Files In to Out`; `Match Frame F`; `Reverse Match Frame Shift+R`; `Add Edit Cmd+K`; `Add Edit to All Tracks Cmd+Shift+K`; `Trim Edit Shift+T`; `Apply Video Transition Cmd+D`; `Apply Audio Transition Cmd+Shift+D`; `Apply Default Transitions to Selection`; `Lift ;`; `Extract '`; `Close Gap`; `Go to Gap ▸` (`Next in Sequence Shift+;`, `Previous in Sequence Cmd+Shift+;`, `Next in Track`, `Previous in Track`); `Snap in Timeline S`; `Linked Selection`; `Selection Follows Playhead`; `Show Through Edits`; `Normalize Mix Track…`; `Make Subsequence Shift+U`; `Transcribe Sequence…`; `Simplify Sequence…`; `Add Tracks…`; `Delete Tracks…`; `Color Management…`; `Add Audio Submix Track`; submenus **Captions** (`Add New Caption Track… Cmd+Alt+A`, `Add Caption at Playhead Cmd+Alt+C`, `Go to Next/Previous Caption Segment Cmd+Alt+Down/Up`, `Show/Hide All Caption Tracks`, `Show Active Caption Tracks Only`) and **Transcript** (`Transcribe…`, `Delete Transcript`, `Remove Pauses`, `Remove Filler Words`, `Create Captions from Transcript…`).

**Adopt priority:** `Add Edit`/`Add Edit to All Tracks`/`Lift`/`Extract`/`Close Gap` (real timeline algebra); `Go to Gap ▸`; `Match Frame`/`Reverse Match Frame`; `Snap in Timeline`/`Linked Selection`/`Selection Follows Playhead`/`Show Through Edits` (most exist as toolbar flags in R but not as menu rows); `Apply Video/Audio Transition` (transitions panel is W — wire the rows); `Normalize Mix Track…`, `Transcribe Sequence…`, `Simplify Sequence…`, `Color Management…` (dialogs); captions/transcript submenus (R has auto-caption, lacks the navigation rows). Defer render-file management until the native render cache exists.

### 3.5 Markers

**Our R rows:** `Add Marker M` W (label `Marker`, colour `color1`, type `sequence`); `Clear Selected Marker Alt+M` C; `Clear All Markers` C; `Go To Next Marker Shift+M` C; `Go To Previous Marker Ctrl+Shift+M` C; `Edit Marker` C (dispatches `edit-marker` CustomEvent); `Delete Selected Marker Delete` C (duplicate of Clear Selected Marker).

**F Markers:** `Mark In I`, `Mark Out O`, `Mark Clip X`, `Mark Selection /`, `Go to In Shift+I`, `Go to Out Shift+O`, `Clear In Cmd+Shift+I`, `Clear Out Cmd+Shift+O`, `Clear In and Out Cmd+Shift+X`, `Add Marker M`, `Go to Next Marker Shift+M`, `Go to Previous Marker Cmd+Shift+M`, `Clear Selected Marker Cmd+Alt+M`, `Clear Markers Cmd+Alt+Shift+M`, plus spliced `Mark Split ▸ Video In / Video Out / Audio In / Audio Out`, `Go to Split ▸ Video In / Video Out / Audio In / Audio Out`, `Add Range Marker Ctrl+Shift+M`, `Add Range Marker to In and Out Ctrl+M`, `Show All Marker Colors` (disabled when none hidden), `Add Chapter Marker…`, `Ripple Sequence Markers`, `Copy Paste Includes Sequence Markers`, `Add Flash Cue Marker…`.

**Adopt:** unify R's Edit-menu Mark In/Out with F's Markers placement (keep both paths but identical commands/shortcuts — note F uses `I`/`O`, R uses `Shift+I`/`Shift+O`); add `Mark Clip`, `Mark Selection`, `Go to In/Out`, separate `Clear In`/`Clear Out`, `Add Range Marker`, `Ripple Sequence Markers`, `Add Chapter Marker…`, `Add Flash Cue Marker…`. Shortcut conflicts with R's recordly shortcuts (`f` adds marker at playhead) must be resolved in the shortcut registry.

### 3.6 Graphics & Titles

**Our R:** `New Layer ▸` with `Text`, `Rectangle`, `Ellipse`, `Legacy Titler` — all D; separator; `Track Matte Key` D; `Essential Graphics` D; separator; `Captions` D. **Entire menu is non-functional.**

**F (exact):** `Text Cmd+T`; `New Layer ▸ Vertical Text, Rectangle Cmd+Alt+R, Ellipse Cmd+Alt+E, Polygon, From file…`; `Align to Video Frame ▸`, `Align to Video Frame as Group ▸`, `Align to Selection ▸` each with `Left, Center Horizontally, Right, Top, Center Vertically, Bottom`; `Distribute ▸ Distribute Vertically, Distribute Space Vertically, Distribute Horizontally, Distribute Space Horizontally`; `Arrange ▸ Bring to Front Cmd+Shift+], Bring Forward Cmd+], Send Backward Cmd+[, Send to Back Cmd+Shift+[`; `Select ▸ Select Next Graphic, Select Previous Graphic, Select Next Layer Cmd+Alt+], Select Previous Layer Cmd+Alt+[`; `Reset All Parameters`; `Reset Duration`; `Export As Motion Graphics Template…`; `Install Motion Graphics Template…`; `Upgrade Caption to Graphic`; `Upgrade to Source Graphic`; `Replace Fonts in Projects…`.

**Adopt:** `Text` (R can already create text clips from the media toolbar), `New Layer` basic shapes, `Arrange ▸` and `Select ▸` (low-cost command-only), `Reset All Parameters`/`Reset Duration`. Defer motion-graphics-template interchanges (OOS unless engine support is added). `Captions` row should open R's existing caption workflow rather than stay dead.

### 3.7 View

**Our R:** `Zoom In` W (`min(1, zoom*1.5)`), `Zoom Out` W (`max(0.01, zoom*0.75)`), `Fit in View` W (`2000/durationSeconds/1000`), `100%` W, `Show/Hide Rulers` W (checked, toggles + `toggle-rulers` event), `Full Screen` W. Unused contract fields: `showGuides`, `snapToGuides`, `onToggleGuides`, `onToggleSnapGuides`.

**F View:** `Zoom In =`, `Zoom Out -`, `Zoom to Sequence \`; `Playback Resolution ▸ Full / 1/2 / 1/4 / 1/8 / 1/16`; `Paused Resolution ▸` same five; `High Quality Playback`; `Display Mode ▸ Composite Video, Alpha, Red, Green, Blue, Multi-Camera, Audio Waveform, Comparison View, Video and Audio Waveform Split`; `Magnification ▸ Fit, 10%, 25%, 50%, 75%, 100%, 150%, 200%, 400%, 800%, 1600%`; `Show Rulers`, `Show Guides`, `Lock Guides`, `Add Guide…`, `Clear Guides`, `Snap in Program Monitor`; `Guide Templates ▸ Safe Margins, Save Guides as Template…, Manage Guides…`; `Dynamic Audio Waveforms`; `Multi-Camera View Shift+0`; `Appearance ▸ Darkest / Medium / Light` (radio).

**Adopt:** radio-checked `Playback/Paused Resolution`, `Display Mode`, `Magnification` — R already has `scene/display-mode-control.tsx` (`Fit`, `Fill`, `1:1`) and `preview-quality-control.tsx` (`Perf`, `Balanced`, `Quality`, `Full`) and `GuidesPopover` (`Composition`: None/Rule of Thirds/Golden Ratio/Center Cross/Diagonals/4×4 Grid; `Aspect Ratio`; `Safe Zones`; `Custom Overlay`) — wire these into menu rows rather than build new panels. Add `High Quality Playback`, `Lock Guides`, `Add Guide…`, `Clear Guides`, `Snap in Program Monitor`, `Appearance`.

### 3.8 Window

**Our R rows:** `Workspace ▸ Editing` W, `Agenting` W, `Color` W, `Effects` D, `Assembly` D, `Audio` W, `Learning` D, separator, `Reset to Saved Layout` D; `Source Monitor` W; `Project Panel` W; `Preview` W; `Effect Controls` W; `Keyframe Panel` W; `Timeline` W; separator; `Video Scopes` W; separator; `Rotoscope Panel` W; separator; `Browser` W (close/restore browser workspace; live check via subscription). Checkmarks stay visible after a click (menu remains open for multiple toggles).

**G:** same 9 row labels; `Browser` is a static row with no action (known approximation vs R's live toggle — `window_menu.json:27`, `PROGRESS_LOG.md:23`); `Workspace ▸` header has no submenu.

**F Window:** `Workspaces ▸` built-ins `Editing, Assembly, Color, Effects, Audio, Captions and Graphics, Learning, Review, All Panels` + saved user workspaces, radio-checked, `Alt+Shift+1…8` and `Shift+0` reset; `Reset to Saved Layout Alt+Shift+0`, `Save Changes to this Workspace`, `Save as New Workspace…`, `Edit Workspaces…`; `New Project Panel`; then panel toggles `Project Shift+1`, `Media Browser Shift+8`, `Libraries`, `Info`, `Effects Shift+7`, `Markers`, `History`, `Source Shift+2`, `Effect Controls Shift+5`, `Audio Clip Mixer Shift+9`, `Metadata`, `Program Shift+4`, `Timeline Shift+3`, `Tools`, `Audio Meters`, `Audio Track Mixer Shift+6`, `Lumetri Color`, `Lumetri Scopes`, `Essential Graphics`, `Essential Sound`, `Properties`, `Text`, `Events`, `Progress`, `Reference Monitor`, `Timecode`.

**Adopt:** workspace persistence (`Save Changes…`, `Save as New…`, `Edit Workspaces…`), missing workspaces `Effects`, `Assembly`, `Learning`, `Captions and Graphics`, `Review`, `All Panels`, panel rows not yet represented (`Markers`, `History`, `Metadata`, `Tools`, `Audio Meters`, `Lumetri Color/Scopes`, `Essential Graphics/Sound`, `Properties`, `Events`, `Progress`, `Reference Monitor`, `Timecode`), and G's `Browser` toggle. R's extra panels (`Keyframe Panel`, `Rotoscope Panel`, `Video Scopes`) are kept — they are R-specific additions, not adoption gaps.

### 3.9 Help

**Our R:** `Keyboard Shortcuts Ctrl+Alt+K` W (real rebindable dialog: rows from `getRegisteredShortcuts()`, `Change` captures keys, `Reset` appears when modified, conflict message `Already used by "{description}".`, footer `Close`); `User Guide` D; `System Requirements` D; separator; `About` D.

**F Help:** `Join the ArtCraft Discord…`, `ArtCraft Website`, `FilmCraft on getartcraft.com`, `FilmCraft on GitHub`, `Report an Issue…`, `Reveal Log Files…`, `System Compatibility Report…`, `About FilmCraft`, `FilmCraft Help… F1`. About has tabs `About`, `Contributors`, `Models`.

**Adopt:** `About` dialog with tabs and links (low cost), `Report an Issue…`, `Reveal Log Files…`, `System Compatibility Report…`, `Help… F1`. External-link rows are optional/OOS if we do not own those destinations. G's shortcuts dialog is currently static and verify-only — port R's rebindable registry (Wave 5).

---

## 4. Context menus — exact contents, ours vs FilmCraft

### 4.1 Timeline clip menu — our R, in order (`clip-context-menu.tsx:178-242`)

| # | Row | State | Exact UX |
|---|---|---|---|
| 1 | `Cut` | W | Scissors icon; cut selection. |
| 2 | `Copy` | W | Copy icon. |
| 3 | `Paste` | W | Clipboard icon. |
| 4 | `Paste Attributes...` | **D** | No click. |
| 5 | separator | | |
| 6 | `Remove Attributes...` | **D** | No click. |
| 7 | `Clear` | W | `DELETE_CLIP` for the context clip. |
| 8 | `Ripple Delete` | W | Two-step: stage ranges from mark in/out, multi-selection, or clip; `RippleDeletePreviewPanel` then confirm. |
| 9 | separator | | |
| 10 | `Render Previews In-to-Out` | W | `PREVIEW_RENDER_IN_TO_OUT_EVENT` with mark detail. |
| 11 | separator | | |
| 12 | `Auto Cut Silence` | C | Disabled for `text`/`image`/`caption`; opens `AutoCutSilencePanel`. |
| 13 | `Clip this video` | C | Only for video + handler; opens `ClipThisVideoPanel`. |
| 14 | `Rotoscope Subject...` | C | Only video; selects clip + opens rotoscope panel + animated panel toggle. |
| 15 | separator | | |
| 16 | `Enable` | W, checked | Toggles `details.enabled` on clip + linked group. |
| 17 | `Link` | W, checked | Link/unlink selection (requires ≥2 to link). |
| 18 | `Group` | C | Links ≥2 selected clips. |
| 19 | `Ungroup` | C | Unlinks selection. |
| 20 | separator | | |
| 21 | `Select Track Clips` | W | Selects `track.clipIds`. |
| 22 | `Add Track...` | W | `opentrackmodal`. |
| 23 | separator | | |
| 24 | `Synchronize` | **D** | No click. |
| 25 | `Merge Clips...` | C | Same track, same type, adjacent, no effects, exactly 2 selected → `mergeClips(sel)`. |
| 26 | `Unmerge` | C | `clip.isMerged` and no applied effects → `unmergeClip(id)`. |
| 27 | `Nest...` | **S** | `onNest` only closes the menu. |
| 28 | `Make Subsequence` | **D** | No click. |
| 29 | separator | | |
| 30 | `Label ▸` | submenu | `Aqua, Blue, Cyan, Green, Magenta, Olive, Orange, Purple, Red, Rose, Sky Blue, Tan, Yellow`, separator, `None`. Each row has a colour swatch; `None` → `setClipLabel(id, undefined)`. Submenu flips left near viewport edge; z=110. |
| 31 | separator | | |
| 32 | `Speed/Duration...` | W | Real `SpeedDialog`; clamps 0.1–4, dispatches `setPlaybackRate`. |
| 33 | separator | | |
| 34 | `Scale to Frame Size` | W | `applyScale("cover")` — source dims or 1920×1080 fallback vs sequence canvas. |
| 35 | `Fit to Frame` | W | `applyScale("contain")`. |
| 36 | `Fill Frame` | **D** | No click. |
| 37 | `Adjustment Layer` | **D** | No click. |
| 38 | separator | | |
| 39 | `Rename...` | W | `RenameDialog` → `UPDATE_CLIP`. |

Menu shell: portaled to `document.body`, viewport-clamped, closes on Escape/outside pointerdown. Right-click on an unselected clip selects its linked group first; right-click on empty timeline targets the first selected/first clip (or a synthetic `__empty__` clip). `isLocked`/`isGrouped` props are unused for disabling.

### 4.2 Timeline clip menu — G

38 entries = 28 rows + 10 separators. Wired: Cut/Copy/Paste, Clear, Ripple Delete (2-click gate + in-menu notice `Ripple Delete: {count} clip(s) — click again to confirm`), Rotoscope, Enable (link-group scope), Link toggle, Group, Select Track Clips, Scale/Fit, 14 label swatches. Disabled: `Paste Attributes...`, `Remove Attributes...`, `Ungroup`, `Synchronize`, `Merge Clips...`, `Unmerge`, `Make Subsequence`, `Fill Frame`, `Adjustment Layer`. Enabled stubs (`Unsupported`, click closes only): `Render Previews In-to-Out`, `Auto Cut Silence`, `Add Track...`, `Nest...`, `Label` (submenu opener), `Speed/Duration...`, `Rename...`. No clip right-click hit test — open is verify-only; context id captured from `project.ui.selection.first()` into a side table (`PANEL_48_menu_patch.rs:11-31`). Unicode glyphs prefix rows; label submenu painted last to emulate z=110 at `(clip_origin.x + 223, clip_origin.y + 300)`.

### 4.3 Timeline clip menu — F (`timeline.rs:1587-1621,2076-2118`)

Groups, in order: (1) `Cut`, `Copy`, `Paste Attributes…`, `Remove Attributes…`, `Clear`, `Ripple Delete`; (2) `Edit Original`, `Replace With Clip From Source Monitor`; (3) `Enable` (shows `✓ Enable` when all enabled), `Link`/`Unlink`, `Group`, `Ungroup`, `Synchronize…`, `Merge Clips…`, `Nest…`, `Make Subsequence`, `Reveal Nested Sequence`, `Multi-Camera ▸`; (4) `Label ▸` 16 names; (5) `Speed/Duration…`; (6) `Frame Hold Options…`, `Add Frame Hold`, `Insert Frame Hold Segment`, `Field Options…`, `Scale to Frame Size`, `Fit to frame`, `Fill frame`; (7) `Reveal in Project`, `Join Through Edits`. Unselected clips are selected first; rows enabled only when `session.is_enabled(cmd)`. `Multi-Camera ▸ Enable/Flatten` + camera angles (switch angle) is disabled with no nested sequences selected.

**Adopt into R (with real commands):** `Paste Attributes…`, `Remove Attributes…`, `Edit Original`, `Replace With Clip From Source Monitor`, `Reveal Nested Sequence`, `Multi-Camera ▸`, `Frame Hold Options…`, `Add Frame Hold`, `Insert Frame Hold Segment`, `Field Options…`, `Fill Frame`, `Reveal in Project`, `Join Through Edits`. **Adopt into G:** every R-wired row currently returning `Unsupported`, plus the missing F rows once R has them. Keep R-only rows (`Auto Cut Silence`, `Clip this video`, `Rotoscope Subject...`, `Unmerge`, `Adjustment Layer`) — they are host additions, not gaps.

### 4.4 Track-header context menu

**R** (`context-menu.tsx:66-72`): `Add Track` W → `setShowAddTracksModal(true)`; `Delete Track` W → `setShowDeleteTrackModal(true)`; separator; `Toggle Video Output` W; `Toggle Audio Output` W. Both toggles write `hidden` on all tracks of that kind (audio writes `hidden`, not `muted`; `locked` untouched). Menu is portaled, viewport-clamped, Escape/outside-click closes, no disabled states.

**G** (`context_menus.rs:89-95,253-293`): same 5 entries, 160px wide, 115px high, 24px rows. `Add Track`/`Delete Track` are `Unsupported` stubs (React uses a CustomEvent); toggles are wired. Verify-only open path; no right-click handler.

**F:** no track-header right-click menu. Track creation is `Sequence ▸ Add Tracks…`; per-track eye/solo/mute/lock are header buttons, not a menu.

**Adopt:** G's Add/Delete Track rows must open real native modals (Wave 2); R is already complete here.

### 4.5 All other context menus

| Surface | Our exact rows | F exact rows | Decision |
|---|---|---|---|
| Mask row (R `mask-context-menu.tsx:40-78`) | `Rename`, `Cut`, `Copy`, `Paste`, separator, `Clear` — all W; right-click on one mask row. | `Delete Mask` only (`masks.rs:126-131`), plus tracking-method popup (`TrackMethod::ALL`) and mask-mode combo. | Keep R superset; consider adding F's tracking-method popup to R's mask intelligent controls if not already present. |
| Applied effect (R `effect-context-menu.tsx:25-132`) | `Cut`, `Copy`, `Paste` (dimmed/guarded when no clipboard), separator, `Delete` (red). `AppliedEffectsContextMenu` is a pass-through wrapper (all props ignored) — S. | Effect row: `Save Preset…`, `Clear` (non-intrinsic only) (`effect_controls.rs:129-143`); preset bin: `Delete Preset`, `Export Preset…`, `Import Presets…` (`presets.rs:45-58`); Lumetri preset: `Apply to Selected Clips` (`effects.rs:175-186`). | **Adopt** `Save Preset…` and preset import/export/apply. Fix the pass-through wrapper. |
| Keyframe (R curve-graph.tsx:194-198) | Right-click on a curve point **deletes it immediately**, no menu. Keyframe strip has its own tool rail. | `Temporal Interpolation` label; `Linear`, `Bezier`, `Auto Bezier`, `Continuous Bezier`, `Hold`, `Ease In`, `Ease Out`; separator; `Clear` (`effect_controls.rs:424-449`). | **Adopt** the interpolation menu on right-click (keep double-click-to-delete). |
| Audio scopes effect (R `inspector-effect-tab.tsx:68-139`) | `Reset to defaults`, `Remove from chain` — W. | n/a | Keep. |
| Project asset (R `project-panel.tsx:401-475,495-586`) | `Add to timeline`, `Move to folder`, `Remove from folder` (conditional), `Remove` (red). | `Rename`, `Open in Source Monitor`, `Open in Timeline`, `New Sequence From Clip`, `Duplicate`, `Set Poster Frame`, `Interpret Footage…`, `Make Subclip…`/`Edit Subclip…`/`Convert to Master Clip`, `Label ▸` 16, `Link Media…`, `Make Offline…`, `Proxy ▸`, `Clear` (`project_views.rs:204-292`). | **Adopt** rename/open/duplicate/poster-frame/label where engine commands exist; keep the rest gated. |
| Project folder / empty / column (R) | Folder: `Rename`, `Delete folder`. Empty: none. Column: none. Create New: `Folder`, `Adjustment Layer`, `Color Matte`. Folder picker: `None (root)` + folders. | Bin: `Open in Place/New Tab/New Window`, `Rename`, `New Bin`. Empty: `New Bin`, `New Search Bin`, `Find…`, `Automate to Sequence…`, `Import…`, `New Item ▸`, plus freeform `Align to Grid`, `Reset to Grid`, `Save Arrangement…`, `Restore Arrangement ▸`, `Delete Arrangement ▸`, `Freeform View Options…`. Column header: `Metadata Display…`. `Edit Columns…`, `Sort Icons ▸` 13 fields + `Descending`. | **Adopt** `New Search Bin`, `Find…`, `Metadata Display…`, `Sort Icons ▸`, panel ≡ menu items where cheap; defer freeform canvas (no R equivalent). |
| Monitor / guides (R `scene/guides/GuidesPopover.tsx`, `display-mode-control.tsx`) | Guides popover with master switch, Composition, Aspect Ratio, Safe Zones, Custom Overlay, `Done`; `Fit`, `Fill`, `1:1`; quality modes. | Monitor wrench: display modes + `RGBA Channels ▸`, `Playback/Paused Resolution ▸`, `High Quality Playback`, rulers/guides/lock/clear/snap, `Safe Margins`, `Show Transport Controls`, `Lumetri Scopes`, `Loop`, multicam options, `Multi-Camera Layout ▸  Automatic / 2×2 / 3×3 / 4×4`, `Edit Cameras…`. | **Adopt** high-quality playback, lock/clear guides, snap, safe margins, resolution submenus; multicam deferred. |
| Mixer (R audio-workspace) | Channel strips, EQ/dynamics rack, effect chains, automation lanes, inspector tabs. | Panel ☰ `Show/Hide Tracks…`, `Meter Input(s) Only`; FX slot `Edit…/Bypass/Post-Fader/Remove Effect` + add-effect submenus; send slot dB/`Pre-Fader`/`Mute Send`/`Remove Send`/`New Submix`; input/output/automation dropdowns. | **Adopt** named slot menus on top of the existing rack; low cost, high UX parity. |
| Media browser (R rails + project panel) | Nine rail categories (`Audios`, `Captions`, `Elements`, `Images`, `SFX`, `Texts`, `Transitions`, `Videos`, `Voice Over`) with tile lists; SFX/VoiceOver are documented stubs. | File-types dropdown + `File Extension ▸`; tree node `Add/Remove Favorites`, `Import`, `Clear Recent Directories`; file `Import`, `Open In Source Monitor`, `Import as Image Sequence`, `Reveal in Finder`; `Edit Columns…`; panel ≡ with 12+ toggles. | **Adopt** open-in-source-monitor, import-as-image-sequence, favourites; keep stubs disabled. |
| Scopes (R video-scopes panel) | Scopes grid with native scope client. | Right-click: `Presets ▸`, one selectable per scope kind, `Parade Type ▸`, `Waveform Type ▸`, `Vectorscope Targets ▸`, `Colour Space ▸`, `Brightness ▸`, `Signal Scale ▸`, `Clamp Signal`. | **Adopt** the right-click selector; scope rendering already exists. |
| Timecode / text / voice-over (R has subtitle + recording panels) | n/a | Timecode row: mode/source/time-display radios + `Remove Row`. Caption track picker: `C1 · …`, `New Subtitle/CEA-608/CEA-708/Teletext track`. Mic: `Voice-Over Record Settings…`. | **Adopt** caption track picker rows (R can create S tracks); timecode/voice-over OOS (recording is OOS). |
| Tool palette (R two toolbars) | `editing-toolbar.tsx`: `Selection Tool (V)`, `Track Select Forward (A)`, `Ripple Edit Tool (B)`, `Razor Tool (C)`, `Pen Tool (P)`, `Rectangle Tool (R)`, `Hand Tool (H)`, `Text Tool (T)`. `timeline-toolbar.tsx`: `Selection (V)`, `Cut (C)`, `Ripple Edit (B)`, `Track Select (A)`, `Slip (Y)`, `Pen (P)`, `Rectangle (R)`, `Hand (H)`, `Text (T)`, `Delete (Del)`. | Tools palette right-click / 0.35 s long-press → localized tool label + shortcut for each tool in the group (`tools.rs:45-74`). | **Adopt** long-press/right-click grouping only after resolving the two conflicting toolbars (`08_MENUS_TOOLBARS.md:875-882`). |
| Dock tab (R panel toggles via Window) | no tab right-click. | Right-click activates panel + opens its ≡ menu; middle-click closes; `»` overflow lists all tabs (`dock.rs:640-717`); generic ≡ menu `Close Panel`, `Maximize Frame`, `Restore Workspace` (+ timeline/project/media additions, `panels/mod.rs:187-253`). | **Adopt** panel ≡ menu and overflow — high value, command-only. |

---

## 5. Add Track / Delete Track — exact UX and adoption

### 5.1 Our Add Tracks modal (R, `add-tracks-modal.tsx:45-360`)

Title **`Add Track`**, close `X`. Five independent expandable sections; each has a checkbox, `Amount` numeric (min 1, max 10, helper `How many tracks`), and `Placement` select:

1. `Add Video Tracks` — placement from `videoOptions`
2. `Add Audio Tracks` — placement from `audioOptions`; `Type` select from `AUDIO_TYPES = ["Stereo", "5.1", "Adaptive", "Mono"]`
3. `Add Audio Submix Tracks` — placement + `Type`
4. `Add Text Tracks` — placement from `textOptions`
5. `Add Subtitle Tracks` — placement from `subtitleOptions`

`generatePlacementOptions` yields `At End` then `After {track.name}` for every existing track of that group, in order. Footer `OK` → `onAddTracks(config)` + close; `Cancel` → close. Wiring (`track-headers/part_02.tsx:371-458`) opens `engineStore.beginBatch()` + `nativeContentRouter.batchBegin()` so N tracks cost **one undo entry on each stack**, creates contiguous names/orders, renumbers existing tracks, maps formats `Stereo→stereo`, `5.1→5.1`, `Adaptive→adaptive`, `Mono→mono`.

### 5.2 FilmCraft Add Tracks dialog (`dialogs.rs:156-282`)

Title **`Add Tracks`**, three sections:

1. `Add video tracks` — `Amount` (DragValue 0…99), `Placement` = `Before First Track` or `After <name>` per existing video track. No type selector.
2. `Add audio tracks` — `Amount`, `Placement`, `Track type` = `Standard`, `5.1`, `Adaptive`, `Mono`.
3. `Add audio submix tracks` — `Amount`, `Placement`, `Track type` = `Stereo`, `5.1`, `Adaptive`, `Mono`.

Placement combo disabled when the sequence has no track of that kind. `OK`/`Cancel`; Escape closes, Enter applies. `OK` executes `sequence.addTracks` with `video/videoAfter/audio/audioAfter/audioType/submix/submixAfter/submixType` — one undo step.

Related F commands: `Sequence ▸ Add Audio Submix Track` (`mixer.rs:1339`), mixer send slot `New Submix`, `Sequence ▸ Captions ▸ Add New Caption Track…` and Text-panel `New … track`, `Sequence ▸ Delete Tracks…` dialog with `Delete Video Tracks`/`Delete Audio Tracks` checkboxes and targets `All Empty Tracks` / `V1`, `A2`, … (`dialogs.rs:284-362`).

### 5.3 Our Delete Tracks modal (`delete-track-modal.tsx`)

Title `Delete Track`; sections `Delete Video Tracks`, `Delete Audio Tracks`, `Delete Text Tracks`, `Delete Subtitle Tracks`; each reveals an ordered list of track checkboxes. `V1` and `A1` are protected: disabled, 40% opacity, labelled `(protected)`. Footer `Delete` disabled until ≥1 track is selected; `Cancel`.

### 5.4 G Add/Delete Track

`ui/track_menu_model.rs` is tests-only; both `Add Track` and `Delete Track` context rows are `Unsupported` stubs; no native modal exists.

### 5.5 Adoption decisions

| # | Gap | Action |
|---|---|---|
| A1 | `Sequence ▸ Add Tracks…` (R) creates one V track instead of opening the modal (D7). | Open the existing 5-section modal. Keep `File ▸ New ▸ Add Track…` and `Clip ▸ Add Track…` and the track-header row as alternate entry points to the **same** modal. |
| A2 | F offers `Before First Track`; R only `At End`/`After …`. | Add `Before First Track` to all five placement lists. |
| A3 | F video tracks have no type; R has no video type — parity already. | No change. |
| A4 | F audio type `Standard`; R uses `Stereo`. | Map `Standard ↔ Stereo` in the UI label so both vocabularies are understood. |
| A5 | R has Text/Subtitle sections; F uses a caption-track dialog instead. | Keep R's superset; additionally expose F's `Add New Caption Track…` / `Add Caption at Playhead` rows. |
| A6 | R `Delete Tracks…` gated on `!hasAnyClips` with tooltip `No tracks to delete`. | Gate on actual track count and exempt protected `V1`/`A1` consistently. |
| A7 | G has no modal and both rows are stubs. | Port the R modal to G as a typed, state-owned panel; wire `Add Track`/`Delete Track` rows to it (Wave 2/5). |
| A8 | No single-`Add Audio Submix Track` command in R menu. | Add row + command; F has it. |

---

## 6. Other option lists / dialogs / toolbars (complete coverage)

### 6.1 R toolbars and rails

- **Media toolbar** (`media-toolbar.tsx:514-734`): `Upload Media` W; `Text` W (creates/finds T track + 5 s clip); `Videos ▸` (each uploaded video, empty `No videos uploaded`, `Upload Video`) W; `Captions` W; `Images ▸` (thumbnails, `Upload Image`) W; `Audio ▸` (rows, `Upload Audio`) W; `Snapshot` **S** (`onClick={() => {}}`); `Volume` W (click → vertical slider 0–200 %, keyboard Up/Down/Home/End, double-click mutes, one undo entry per drag; title explains state); `Waveform` W (meter + info popover `Waveform Meter`, `Meter visible`, `Hide Meter`); `Keyframes` W.
- **Editing toolbar** (`editing-toolbar.tsx`): 8 tools with shortcuts V/A/B/C/P/R/H/T + delete button. **Timeline toolbar** (`timeline-toolbar.tsx`): 9 tools + `Delete (Del)`; its `razor` branch is unreachable because the tool id is `cut`.
- **Timeline header** (`timeline/header.tsx`): `Clear timeline` (confirm `Clear all tracks and clips from timeline?`), `Delete`, `Split at Playhead`, `Duplicate`, `Generate Captions`, transport `Previous Frame`/`Play`/`Pause`/`Next Frame`, mark in/out `[`/`]` with title `Mark In/Out sets the work-area range. Click again to clear.`, timecode/duration, zoom `Zoom Out`/slider/`Zoom In`/`Fit`.
- **Track headers** (`track-headers/part_02.tsx`): per-track eye/volume (`Hide track`/`Disable track audio`), lock, `S` solo, `M` mute — all W.
- **G equivalents:** 8-tool timeline rail W; media glyph bar `↑ T ▣ ▤ ▧ ♫ ◉ ◖ ≋` — only `↑` W, eight inert; keyframe strip 7 tools mostly W; quick bar snap/marker static; CC button only clears selection.

### 6.2 R dialogs with menu-like option lists

- **Export workspace** (`export-workspace/**`): header window controls (native-only); settings tabs `Video`, `Audio`, `Color`, `Advanced`; presets `Custom`, `YouTube`, `Instagram / Reels`, `TikTok`, `Vimeo`, `Broadcast`, `Archive / Master` + `Saved Presets` + `New Preset`, each capability-gated with a `title` reason; video `Format`/`Output`/`Bitrate` with `CBR/VBR/CQ`; audio codec/bitrate/sample rate/channel/bit-depth; colour `Auto`/`SDR`/`HDR` (HDR gated), `Unsupported · hover for reason` rows; rendering `Auto/Hardware/Software`, `GOP & keyframes`, `Pixel format & bit depth`, `Threading & delivery`, with explicit non-functional `B-frames`, `Threads`, `Faststart`, `Metadata / timecode`, `Stream mapping`; bottom `Queue{ (N)}` + `Export`/`Starting…`; `Export Queue` popover with `Queued/Running/Done/Failed/Cancelled` + `Cancel`; preview `Play/Pause`, position, `Mute audio in export`, `Fullscreen preview`.
- **History** (`history/**`): tabs `History`, `Branches`, `Compare`, `Milestones`; toolbar `Save Version`, `New Branch`, branch dropdown; bottom `Revert`, `Cherry-pick` (notice only — S), `Create Branch`, `Create Milestone`, `Create Protected Milestone`; version `MoreVertical` decorative (S). OOS.
- **AI** (`ai/ui/**`): model pill → search `Search models`, provider headers, active checkmark, empty `No matching models`, `Manage models`; slash palette; agenting `Canvas Aspect Ratio` dropdown and overflow `Configure AI Provider` / `Start New Task`. OOS.
- **Auto caption** (`timeline/auto-caption-modal.tsx`): `English`, `Hindi`, `Hinglish`; `Words per Sentence` 1–8; `Power Level` 1–3 with `Light/Medium/Aggressive`; `Reset to Default`, `Cancel`, `Generate Captions`.
- **Guides popover**, **connector export modal**, **native export setup modal**, **editor notice** (`OK`/`Cancel`/`Confirm`/prompt), **keyboard shortcuts** dialog — all W; see §3.9 and §2.1.
- **G equivalents:** shortcuts dialog static/V; menu-rails drawer V with inert tiles; effects catalogue tabs `Effects (122)`, `Audio (32)`, `Transitions (112)` presentation-only; text panel 8 sections + preset chips W; subtitle panel 13 animations + 30 presets W; curve footer `Reset`/`Revert`/`Apply` W; source monitor 8 transport buttons W.

### 6.3 F dialogs opened from menus (need corresponding R/G treatment where adopted)

`Find`, `Create Search Bin`, `Project Settings` (3 tabs), `Properties`, `Edit Offline File`, `Source Settings`, `Update Metadata`, `Automate To Sequence`, `Scene Edit Detection`, `Normalize Mix Track`, `Simplify Sequence`, `Transcribe Sequence`, `Save as Template`, `Flash Cue Marker`, `System Compatibility Report`, `New Color Matte`, `Color Matte Color` (`menu_dialogs.rs:52-97,458-789`); `Paste Attributes`, `Remove Attributes`, `New Offline File`, `Nested Sequence Name`, `Make/Edit Subclip`, `Audio Channels`, `Timecode`, `Frame Hold Options`, `Field Options`, `Clip Speed / Duration`, `Save Project` (`clip_dialogs.rs:1-60`); `Link Media`, `Make Offline`, `Create Proxies`, `Project Manager` (`media_dialogs.rs:1-15`); `Recover Unsaved Changes`, `Revert` (`file_dialogs.rs:36-134`); About/credits (`dialogs.rs:365-424`); guide templates, multicam cameras, voice-over settings, Remix Properties, interchange export, workspace Save As/Edit, keyboard shortcuts (save/delete/export/import/preset/context/key-capture).

---

## 7. Adoption waves (execution order)

### Wave 0 — correctness fixes (no new features)
- W0.1 `Sequence ▸ Add Tracks…` opens the Add Tracks modal (D7/A1).
- W0.2 `Clip ▸ Speed/Duration…` opens the same `SpeedDialog` as the context menu.
- W0.3 `Delete Tracks…` gate on track count, not clip count; protected `V1`/`A1` consistent.
- W0.4 G: `Browser` row toggles the browser workspace (match R); `Export Now` dispatches a real export command; `Help` opens the shortcuts dialog.
- W0.5 Document the Ctrl+S split (VCS vs File ▸ Save) in the keyboard-shortcuts dialog and a first-save notice.

### Wave 1 — context-menu parity (highest UX value, smallest command surface)
- W1.1 R: wire the 7 dead clip rows with real commands where the engine supports them: `Paste Attributes…`, `Remove Attributes…`, `Fill Frame`, `Merge Clips…` (already conditional), `Make Subsequence`, `Synchronize`, `Nest…`, `Adjustment Layer`. Keep genuinely unavailable rows disabled with an honest tooltip naming the missing capability, not the generic one.
- W1.2 R: add F-only clip rows: `Edit Original`, `Replace With Clip From Source Monitor`, `Reveal Nested Sequence`, `Multi-Camera ▸`, `Frame Hold Options…`, `Add Frame Hold`, `Insert Frame Hold Segment`, `Field Options…`, `Reveal in Project`, `Join Through Edits`.
- W1.3 R: keyframe right-click interpolation menu (7 modes + `Clear`); effect-row `Save Preset…`; preset import/export/apply; fix `AppliedEffectsContextMenu` pass-through.
- W1.4 G: remove all 7 `Unsupported` stubs by wiring commands or disabling rows honestly; add real right-click hit testing for clips and track headers; replace verify-only open paths with production paths (P10 limitation closure).
- W1.5 Track menu: wire G Add/Delete to real modals.

### Wave 2 — Add Track / Delete Track parity
- A1–A8 from §5.5. Add `Before First Track`, `Standard↔Stereo` mapping, `Add Audio Submix Track`, caption rows, gated delete, G modal port. One undo entry per batch must be preserved.

### Wave 3 — menu-bar adoption by menu (ordered by cost/benefit)
1. Edit: `Paste Insert`, `Paste Attributes`, `Remove Attributes`, `Ripple Delete`, `Select All Matching`, `Remove Unused`, `Consolidate Duplicates`, `Preferences ▸` pages (wire the 10 existing dead rows to real settings panels first), `Language ▸`.
2. Clip: metadata/video/audio/replace groups from §3.3; unify label palettes (13 host vs 16 donor) with `None` everywhere.
3. Sequence: edit algebra (`Add Edit`, `Lift`, `Extract`, `Close Gap`, `Go to Gap ▸`), transition rows, captions/transcript submenus.
4. View: resolution/display/magnification radio submenus wired to existing controls; guide lock/clear/snap; appearance.
5. Window: workspace save/edit, missing workspaces and panel rows; G Browser toggle.
6. Markers: mark/split/range/chapter/flash-cue rows; resolve shortcut conflicts.
7. File: project/sequence creation, project settings tabs, interchange exporters that our engine supports, Save a Copy/Template/All/Revert.
8. Graphics & Titles: text/shapes/arrange/select/reset; defer MOGRT interchanges.
9. Help: About with tabs, diagnostics rows, `F1`.

### Wave 4 — secondary surfaces
Project panel context/panel menus and sort options; monitor wrench; mixer slot menus; media-browser favourites/open-in-source; scopes right-click; dock tab ≡ menu and overflow; caption track picker; tool-palette grouping after the two-toolbar conflict is resolved.

### Wave 5 — GPUI structural work
Portal/menu primitive (or typed overlay) for the 9 dropdowns and nested submenus; right-click hit testing; icon font or documented glyph contract; real z-index for the label submenu; rebindable shortcuts dialog with R's registry; click-driver E2E for menu open/hover/click/dismiss; clip right-click origin capture. No pixel-parity claim (D5).

### 7.1 Per-item acceptance criteria (every adopted row must satisfy)
1. Verbatim label, position/order, separator placement, and shortcut string match the cited source.
2. Visual state matches: checkmark / submenu arrow / disabled opacity + tooltip / danger colour.
3. Hover and click behaviour match (submenu opens on hover; checked rows keep the menu open; outside-click and Escape dismiss; viewport clamp for context menus).
4. Click result is a **real** command or dialog; if not, the row is disabled with a capability-specific tooltip, never a notice-only stub.
5. Dialogs expose the same fields/buttons and one-undo-step semantics as the source.
6. Unit test for the row→command mapping + render/action smoke for R and G; independent audit for the wave (implementing session ≠ auditing session, `03_PANEL_ADOPTION_PLAN.md:42`).
7. Files stay ≤320 lines; extract typed modules rather than growing render files.

### 7.2 Explicitly not adopted (keep as documented stubs)
Stock search, Production/Team Project, Adobe Media Encoder bridge, MOGRT install/export, freeform project canvas, timecode panel rows, voice-over settings, multicam record/switcher, render-file management until the render cache exists, effect/DSP donor re-adoption (`ADOPTION_MATRIX.md:75-81`), VCS, connectors beyond Premiere/Resolve exports (OOS), recording internals, export-runner internals.

---

## 8. Verification protocol for this plan

- This document changes no code; no tests were run for it. All status claims above are source/doc evidence, not measured runtime results.
- Before each wave closes: reproduce the exact UX in R and G (menu open, hover, row state, click, dialog, confirm/cancel, undo), record observed output verbatim.
- G changes follow the P09/P10 discipline: model mutation RED→GREEN for each guard, `cargo check` / `cargo test` / `cargo build` with verbatim tails, then an independent audit written under `.../09_PANEL_WORK/Pxx_.../INDEPENDENT_AUDIT.md`.
- Do not count killed/incomplete runs. No green claim without output. No estimates.
- When a row cannot be wired, record the reason in the wave's audit and leave it disabled with that reason in the tooltip.

## 9. Known stale / contradictory documentation (do not trust without checking code)

1. `ADOPTION_MATRIX.md` and `DONOR_MATRIX.json` have **zero menu rows** — not menu evidence (`06_FILMCRAFT_EXCLUSIVE_FUNCTIONALITY.md` is non-UI).
2. `P09_navbar_menus_check.json:30` says blocked/not implemented; P09 README and `06_SUPERIMPOSITION_REGISTRY.md:101-105` say partial implemented. Treat the check card's status note as stale; its "8 static headers / ~50 stubs" classification still holds.
3. `PARITY_LEDGER.md:50-53,64` still says context menus missing 0%; P10 README + R24/R26 + `06_SUPERIMPOSITION_REGISTRY.md:143-145` say implemented with limitations. Use P10 README.
4. `window_menu.json:27` marks `Browser` disabled; R source has it live. G deliberately added it disabled — known approximation, corrected in W0.4.
5. `menu_rails.json:40-111` uses `Elements`/`Voice Over`; React emits `uploads`/`ai-voice` (`08_MENUS_TOOLBARS.md:468-477,526-529`). Resolve the id mapping before any rail work.
6. `window_menu.json:5` says right-aligned checkmark; `08_MENUS_TOOLBARS.md:23-25` shows a leading `flex w-3` slot; acceptance in `PROGRESS_LOG.md:51` says right. Use schema/acceptance for G, source for R provenance.
7. `ADOPTION_MATRIX.md:60` "Adopted Transitions panel: NOT YET BUILT" is stale — `adopted-transition-panel.tsx`, `transitions_panel.rs`, `transition_catalog.rs` exist.
8. Row counts: `context-menu-timeline.json` has 39 items including a CSS artifact; the correct non-separator total is **46 = 28 clip + 14 label + 4 track** (`P10_check.json:24-30`). `R24/R25/R26` metrics are indicative only (D5).
9. Line counts in P09/P10 READMEs are stale (e.g. `shortcut_model.rs` 118/146 → 155; `shell.rs` 2217/2247/2133 → 2330). Semantic claims still hold; re-check line numbers before editing.


## 10. Implementation report - React adoption batch 1 (2026-11-27, final)

Full detail and the independent audit are in docs/MISSING_PIECE.md; this section is a pointer.

### 10.1 Verdict

Independent audit: **PASS WITH FINDINGS** after two remediation rounds. All reachable data-integrity defects are closed. Residual: pre-existing overlay exclusivity in the timeline manager, and a few documented limitations (disabled rows needing absent subsystems, no E2E click-driver).

### 10.2 Final verification (verbatim)

- Typecheck: `node node_modules/typescript/bin/tsc --noEmit --pretty false` - no output, exit 0.
- Targeted: `node --import tsx --test tests/menu-adoption.test.ts` - `tests 18 / pass 18 / fail 0`.
- Serial full suite (earlier in the session): `tests 3725 / pass 3718 / fail 7`; the 7 failures are in untouched pre-existing files and were not fixed. A parallel run OOM'd and is void.

### 10.3 Files

New: `menu-adoption/{plan,catalog,actions,dialogs,adoption-dialogs,useMenuAdoptions,index}.*`, `timeline/{clip-context-adoption.ts,useClipAdoptionActions.tsx}`, `tests/menu-adoption.test.ts`.
Modified: `menu-bar.tsx`, `navbar.tsx`, `timeline/clip-context-menu.tsx`, `timeline-context-menu-manager.tsx`.

### 10.4 Corrections to earlier claims in this section

- Lift is **disabled** with a keyframe-partitioning reason; it is not working.
- Edit Original / Reveal in Project / Join Through Edits are **disabled** with reasons; they are not working.
- "Clear Markers" row was removed (it would have cleared In/Out marks, not markers).
- Extract Audio creates a linked audio companion clip; it does not produce a separate extracted audio asset.
- Preferences opens a real Preferences dialog with working toggles; it is not the donor's 15-page dialog.
- Line counts: plan 135, catalog 284, actions 330 (warning band), dialogs 217, adoption-dialogs 116, useMenuAdoptions 311, test 305. No new hard >400 violation.
