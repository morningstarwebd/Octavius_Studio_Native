# 08 — Menus & Toolbars (exhaustive React/TS source read)

Source of truth: `apps/editor-ui/src/` (files listed verbatim in scope below). Nothing
here is inferred from a screenshot. All strings are recorded in source order.
Tailwind → px uses the default scale (`0.5`=2, `1`=4, `1.5`=6, `2`=8, `2.5`=10,
`3`=12, `3.5`=14, `4`=16, `8`=32, `12`=48; `text-xs`=12px, `text-sm`=14px,
`text-[Npx]`=literal). "STUB" = no real effect / console-only / empty callback.

Files in scope:
`features/editor/navbar.tsx`, `menu-bar.tsx`, `menu-list.tsx`,
`menu-list-horizontal.tsx`, `menu-item/{menu-item,audios,captions,elements,images,sfx,texts,transitions,videos,voice-over}.tsx`,
`media-toolbar.tsx`, `editing-toolbar.tsx`, `timeline-toolbar.tsx`.

---

## 0. Global conventions

- All dropdown/menu header rows use `data-genie-dock="window"` only on the `Window`
  header (menu-bar.tsx:109).
- Shared disabled-tooltip string: `const na = "Currently not available";`
  (menu-bar.tsx:217). Disabled rows render both a native `title=` and a custom
  `group-hover` tooltip with the same text.
- Checkmark glyph: `<Check className="h-3 w-3 text-primary" strokeWidth={2.2} aria-hidden />`
  inside a `flex w-3 items-center justify-center` slot; slot rendered only when
  `checked !== undefined`, glyph only when `checked === true`.
- Submenu arrow: `<ChevronRight className="w-3 h-3 opacity-60" />`.
- Two toolbar implementations coexist: `editing-toolbar.tsx` (vertical, 44px rail,
  engine `ui.activeTool`, 8 tools) and `timeline-toolbar.tsx` (vertical, local state,
  9 tools + Delete). `media-toolbar.tsx` is a horizontal insert strip (10 tool buttons).

---

## 1. `navbar.tsx` — application top bar

### 1.1 Imports / icons
lucide-react: `ChevronDown`, `Download` (unused), `Pencil`, `Palette`,
`AudioWaveform`, `Sparkles`, `ProportionsIcon`, `ShareIcon` (unused);
line 51: `GitBranch`, `History as HistoryIcon`, `Plus as PlusIcon`,
`Circle as CircleIcon` (unused). Logo: `<LogoIcons.editor />` from
`@/components/shared/logos`.

### 1.2 Props & state
Props: `user: any | null`, `setProjectName(name: string): void`, `projectName: string`.
State/refs: `title`, `isLargeScreen`, `isMediumScreen`, `isSmallScreen`,
`connectorOpen`, `connectorDest: "premiere"|"resolve"` (default `"premiere"`),
`importFileRef`, `downloadActions` mirrored into `exportActionsRef`, `vcsState:
VcsStateReport | null`, `historyModalOpen`, `saveVersionDialogOpen`,
`lastSavePathRef`.

VCS lifecycle (lines 84–151): `fetchVcsState()` via `nativeVcsClient.getCurrentState()`;
`useEffect` polls every **5000 ms** and calls `triggerRecoverySnapshot()` with an
`inFlight` guard; listens `window "octavius-vcs-changed"`; `Ctrl/Cmd+S` keydown
captures a JPEG thumbnail (`canvas[data-scope-source="gpu"]` fallback `canvas`,
`toDataURL("image/jpeg", 0.7)`, strip `data:image/jpeg;base64,`) then
`nativeVcsClient.saveVersion({ thumbnailBase64 })`, notifying
`Version ${seq} saved permanently.` / `Project unchanged (already at Version ${seq}).`

### 1.3 Root geometry
```
style: display:grid; gridTemplateColumns: isLargeScreen ? "320px 1fr 320px" : "1fr 1fr 1fr"
className: "studio-panel pointer-events-none relative z-[200] flex h-12 items-center
            border-b border-[rgba(255,255,255,0.05)] px-3"
```
`h-12` = 48px; `px-3` = 12px. Contains `<DownloadProgressModal />` and a hidden
`<input type=file multiple accept={MEDIA_ACCEPT} onChange={handleFileSelect} className="hidden">`.

### 1.4 Left cluster — logo, title, undo/redo
`flex items-center gap-2` (8px):
1. `pointer-events-auto flex h-10 w-8 items-center justify-center rounded-md invert dark:invert-0`
   (40×32px) → `<LogoIcons.editor />`.
2. `pointer-events-auto min-w-0 text-[14px] font-semibold tracking-[-0.01em] text-foreground`
   → literal text **`Octavius Studio`**.
3. `pointer-events-auto hidden h-10 items-center px-1.5 opacity-70 2xl:flex` (px=6px) — ghost
   icon buttons (`size="icon"`, `variant="ghost"`), both `cn("text-muted-foreground",
   !can* && "opacity-40 cursor-not-allowed")`:
   - Undo: `onClick={handleUndo}`, `disabled={!canUndo}`, `<Icons.undo width={16} />`.
   - Redo: `onClick={handleRedo}`, `disabled={!canRedo}`, `<Icons.redo width={16} />`.

`canUndo`/`canRedo` from `useCanUndo()`/`useCanRedo()`; handlers call `performUndo()` /
`performRedo()` (native Rust history, 120 entries; `false` = empty stack, `null` = off-shell).

### 1.5 Center cluster — MenuBar + workspace pills
`flex h-12 items-center gap-0 pointer-events-auto`:
1. `<MenuBar>` with props, in order:
   `onImport=handleImport`, `onUndo`, `onRedo`, `onSave=handleSave`,
   `onSaveAs=handleSaveAs`, `onOpen=handleOpen`, `onShowScopes=handleShowScopes`,
   `onShowColor`, `onShowEdit`, `onShowAudio`, `onShowAgenting`,
   `fileInputRef=importFileRef`, `panelVisibility`, `togglePanel=togglePanelAnimated`,
   `activeWorkspace=workspace`, `onCreateTrack` → `window.dispatchEvent(new CustomEvent("opentrackmodal"))`,
   `onOpenRotoscope` → `togglePanelAnimated("rotoscopePanel")`,
   `onExport=handleExport`, `onConnectorExport=handleConnectorExport`.
2. Separator: `<div className="mx-2 h-5 w-px bg-border/60" />` (mx 8px, 20px tall).
3. Workspace pill group: `flex items-center rounded-md bg-card border border-border/60 p-0.5 gap-0.5`
   (2px padding + 2px gap). Four `<button>`s, each
   `aria-label`, `onClick`, and
   `cn("flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium rounded-md transition-colors",
      workspace === KEY ? "bg-primary/15 text-primary" : "text-muted-foreground hover:text-foreground")`
   (gap 6px, padding 12px/6px, 12px text); icon `w-3.5 h-3.5` (14px):

   | Order | aria-label | icon | label | key | handler |
   |---|---|---|---|---|---|
   | 1 | Edit workspace | `Pencil` | **Edit** | `edit` | `handleShowEdit` |
   | 2 | Agenting workspace | `Sparkles` | **Agenting** | `agenting` | `handleShowAgenting` |
   | 3 | Color workspace | `Palette` | **Color** | `color` | `handleShowColor` |
   | 4 | Audio workspace | `AudioWaveform` | **Audio** | `audio` | `handleShowAudio` |

   `workspace = useEngineSelector(s => s.ui?.workspace ?? "edit")`; each handler dispatches
   `setWorkspace(KEY)` via `dispatchEditorCommand`. `handleShowScopes` instead calls
   `setPanelVisible("videoScopes", true)` directly (no command).

### 1.6 Right cluster — VCS toolbar, Agent X, Export
`<style>{".agentx-btn{transition: background-color 150ms ease, color 150ms ease}"}</style>`
then `flex h-12 items-center justify-end gap-2` (8px).

**VCS status strip** (mounted only when `vcsState` truthy):
`pointer-events-auto flex items-center gap-1.5 bg-[#17171C] border border-[#34343E] rounded-md px-2 py-1 text-xs`
(gap 6px, 8px/4px padding):
1. Branch badge — `flex items-center gap-1 font-medium px-1.5 py-0.5 rounded text-[11px]`;
   inline `color = vcsState.current_branch.color || "#4ECDC4"`,
   `backgroundColor = \`${color}15\``; `<GitBranch className="h-3 w-3" />` (12px) +
   `<span>{current_branch.name}</span>`.
2. Version pill (if `head_commit`) — `text-[11px] font-mono text-[#A0A0B0] bg-white/5 px-1.5 py-0.5 rounded`
   → `v{head_commit.sequence_number}`.
3. Saved/Unsaved — `flex items-center gap-1 text-[11px] px-1 font-medium`, native `title`
   = `"Unsaved changes in timeline"` / `"All changes saved to version control"`;
   dot `h-1.5 w-1.5 rounded-full` = `bg-amber-400 animate-pulse` when dirty else
   `bg-emerald-400`; text = `Unsaved` (amber) / `Saved` (`#757582`).
4. Separator `h-4 w-px bg-border/60` (16px).
5. **Save Version** ghost `size="sm"` button — `onClick={() => setSaveVersionDialogOpen(true)}`,
   `className="h-6 px-2 text-[11px] text-[#C4B5FD] hover:bg-[#A78BFA]/15 hover:text-white"`
   (24px tall, 8px pad); `<PlusIcon className="h-3 w-3 mr-1" />` + **`Save Version`**.
6. **History** ghost `size="sm"` button — `onClick={() => setHistoryModalOpen(true)}`,
   `className="h-6 px-2 text-[11px] text-white hover:bg-white/10"`;
   `<HistoryIcon className="h-3 w-3 mr-1 text-primary" />` + **`History`**.

Then (if `vcsState`) separator `h-5 w-px bg-border/60` (20px).

**Agent X / Export container**: `pointer-events-auto flex h-10 items-center gap-2 rounded-md px-2`
(40px tall, 8px gap/pad):
- **Agent X** `<Button variant="ghost" className="agentx-btn h-8 px-3.5 text-xs font-medium
  text-muted-foreground hover:text-foreground hover:bg-white/5 border border-border/60 rounded-md">`
  (32px tall, 14px pad), `onClick={() => togglePanel("aiChat")}`, `title="Toggle Agent X"`,
  text **`Agent X`**.
- `<DownloadPopover />`.

Modals mounted at end: `ConnectorExportModal(open=connectorOpen, onOpenChange=setConnectorOpen,
destination=connectorDest)`, `HistoryWorkspaceModal(open=historyModalOpen, onClose,
onVersionSaved=fetchVcsState, projectName={projectName || "cartesia_audio_2026-03-23"})`,
`SaveVersionDialog(open=saveVersionDialogOpen, onClose, onSaved=fetchVcsState)`.
Event listener `"opentconnectorexport"` reads `detail.destination` and calls
`handleConnectorExport` for `premiere`/`resolve` (AI agent route).

### 1.7 `DownloadPopover` (lines 565–658)
State: `isMediumScreen`, `{actions, exportType, exporting}`, `{state: runtimeState, check:
checkRuntime}`, `isExportTypeOpen`, `open`, `showSetupModal`, `exportLockRef`.
- `handleExport`: guard lock/exporting → `routeExport(opts => actions.startExport(opts), () =>
  setShowSetupModal(true))`; `handleNativeReady` → close setup + `actions.startExport({backend:"native"})`.
- Mounts a second `<DownloadProgressModal />` and `NativeExportSetupModal`.
- **Trigger** `<PopoverTrigger asChild><Button disabled={exporting}
  className="flex h-8 gap-1.5 rounded-md border border-[rgba(27,20,48,0.4)] bg-[#A78BFA] px-4
  font-semibold text-[#1B1430] hover:bg-[#B4A0FB] transition-[background-color] duration-150
  disabled:opacity-50 disabled:cursor-not-allowed" size={isMediumScreen ? "sm" : "default"}>`
  → `<span className="hidden md:block text-[13px] tracking-wide">Export</span>`.
- **Content** `align="end"`, `className="bg-sidebar z-[250] flex w-60 flex-col gap-4"`
  (240px wide, 16px gap):
  - `<Label>Export settings</Label>`.
  - Nested type `<Popover>`: trigger `<Button className="w-full justify-between" variant="outline">`
    shows `{exportType.toUpperCase()}` + `<ChevronDown width={16} />`; content
    `bg-background z-[251] w-[--radix-popover-trigger-width] px-2 py-2` (8px) with two rows,
    each `flex h-7 items-center rounded-sm px-3 text-sm hover:cursor-pointer hover:bg-zinc-800`
    (28px tall, 12px pad): **`MP4`** → `actions.setExportType("mp4")`, **`JSON`** →
    `actions.setExportType("json")`; both close the sub-popover.
  - `<Button onClick={handleExport} disabled={exporting} className="w-full">Export</Button>`.

### 1.8 `ResizeVideo` / `RESIZE_OPTIONS` (lines 660–758; defined in file, not rendered by `Navbar`)
Trigger `<Button className="z-10 h-7 gap-2" variant="outline" size="sm">`
(28px, 8px gap) with `<ProportionsIcon className="h-4 w-4" />` + **`Resize`**.
Content `z-[250] w-60 px-2.5 py-3` (240px, 10px/12px).
Options (label / icon-key / description / value):
1. `16:9` / `landscape` / `YouTube ads` / 1920×1080.
2. `9:16` / `portrait` / `TikTok, YouTube Shorts` / 1080×1920.
3. `1:1` / `square` / `Instagram, Facebook posts` / 1080×1080.
Row: `flex cursor-pointer items-center rounded-md p-2 hover:bg-zinc-50/10` (8px);
icon slot `w-8 text-muted-foreground` with `<Icon size={20} />`; label + description
`text-xs text-muted-foreground`. `handleResize` → `dispatchEditorCommand(setCanvas(w,h))`.

### 1.9 Navbar command/handler index
`performUndo`, `performRedo`, `setWorkspace("edit"|"agenting"|"color"|"audio")`,
`setPanelVisible("videoScopes", true)`, `togglePanel("aiChat")`,
`nativeVcsClient.{getCurrentState,triggerRecoverySnapshot,saveVersion}`,
`nativePersistenceClient.{pickProjectPath,saveProject,loadProject}`,
`hydrateFromNativeProject`, `handleFileUpload`, `routeExport` +
`exportActions.startExport({backend:"native"})`, `setExportRunner`,
`setExportState({exporting:false, exportStage:"error"})` on export failure,
`setCanvas` (ResizeVideo only). **Stub:** `const handleCreateProject = async () => {}`
(line 311).

---

## 2. `menu-bar.tsx` — Premiere Pro–style menu bar

Header comment: `File · Edit · Clip · Sequence · Markers · Graphics & Titles · View ·
Window · Help`; "Each menu shows all features; unavailable ones are greyed out with
tooltip. Right-click on any menu header opens its dropdown."

### 2.1 Data model
```ts
interface MenuItem {
  label?: string; icon?: React.ReactNode; shortcut?: string; disabled?: boolean;
  tooltip?: string; onClick?: () => void; submenu?: MenuItem[];
  separator?: boolean; checked?: boolean;
}
```
Approx. 25 `getMenuItems(...)` parameters (19 callbacks + `clipActions`, `editActions`,
`markerActions`, `viewActions`, `sequenceActions`, `openShortcutsDialog`, `onShowAudio`,
`onShowAgenting`); returns `Record<string, MenuItem[]>` — insertion order = header order.

### 2.2 `MenuDropdown` geometry / interaction
- Root `div.relative`. Outside click via `document.addEventListener("mousedown", handler)`
  → `onClose()` when click outside `ref`.
- Header `<button>`: `data-genie-dock` (Window only), `onClick=onToggle`,
  `onContextMenu` (preventDefault + stopPropagation + `onRightClick`),
  `onMouseEnter={() => { if (!isOpen) onToggle(); }}` (hover-open),
  `className=cn("px-2.5 py-1 text-[11px] whitespace-nowrap rounded-sm transition-colors
  select-none pointer-events-auto", isOpen ? "bg-white/15 text-white" :
  "text-muted-foreground hover:bg-white/5 hover:text-foreground")`
  (10px/4px padding, 11px text).
- Open dropdown `div.absolute left-0 top-full z-[10000] mt-0.5 min-w-[260px] bg-popover
  border border-border rounded-md shadow-2xl py-1 animate-in fade-in duration-100
  pointer-events-auto` (2px top margin, 260px min width, 4px vertical padding).
  Each item wrapped in `<div key={i}>`; if `item.separator`, prepend
  `<div className="my-1 border-t border-border/40" />` (4px margins).

### 2.3 `MenuItemRow` states
- `handleClick`: `disabled` → early return; `hasSub` → toggle submenu (no close);
  else `item.onClick?.()`; if `onClose && item.checked === undefined` →
  `queueMicrotask(() => onClose())` (checked toggle rows deliberately stay open).
- **Disabled row** `div.flex items-center justify-between px-3 py-1.5 text-xs
  text-muted-foreground/40 cursor-not-allowed select-none group relative` +
  `title={item.tooltip || "Currently not available"}`. Left `flex items-center gap-2`
  (8px) with optional icon span `w-3.5 h-3.5 flex-shrink-0` (14px) and label. Right
  `flex items-center gap-3` (12px) with checkmark slot + `text-[10px] font-mono`
  shortcut. Custom tooltip `div.absolute left-full top-0 ml-1 hidden group-hover:block
  z-[10001] bg-popover border border-border rounded px-2 py-1 text-[10px]
  text-muted-foreground whitespace-nowrap shadow-lg pointer-events-auto`.
- **Enabled row** `cn("flex items-center justify-between px-3 py-1.5 text-xs cursor-pointer
  select-none transition-colors relative", subOpen ? "bg-primary text-primary-foreground"
  : "text-foreground hover:bg-white/10 hover:text-white")`; `onMouseEnter` opens submenu,
  `onMouseLeave` closes it; shortcut `text-[10px] font-mono opacity-60`.
- Submenu panel: `div.absolute left-full top-0 z-[10000] min-w-[220px] bg-popover border
  border-border rounded-md shadow-2xl py-1 animate-in fade-in duration-100
  pointer-events-auto` (220px min width), recurses through `MenuItemRow` (separators
  supported at submenu level too).

### 2.4 MENU TREES — verbatim, in order

#### File
| # | Label | Shortcut | State / action |
|---|---|---|---|
| 1 | `New` ▸ | | SUBMENU: `Project…` (disabled), `Production…` (disabled), `Team Project…` (disabled), `Sequence…` (disabled), ───, `Add Track…` → `onCreateTrack` |
| 2 | ─── separator | | |
| 3 | `Open Project…` | `Ctrl+O` | `onOpen` |
| 4 | `Open Production…` | | disabled |
| 5 | `Open Team Project…` | | disabled |
| 6 | `Open Recent` ▸ | | SUBMENU: `No recent files` (disabled) |
| 7 | ─── | | |
| 8 | `Close` | | disabled |
| 9 | `Close Project` | | disabled |
| 10 | `Close All Projects` | | disabled |
| 11 | ─── | | |
| 12 | `Save` | `Ctrl+S` | `onSave` |
| 13 | `Save As…` | | `onSaveAs` |
| 14 | `Save a Copy…` | | disabled |
| 15 | `Save as Template…` | | disabled |
| 16 | `Save All` | | disabled |
| 17 | `Revert` | | disabled |
| 18 | ─── | | |
| 19 | `Link Media` | | disabled |
| 20 | `Make Offline` | | disabled |
| 21 | ─── | | |
| 22 | `Import…` | `Ctrl+I` | `onImport` |
| 23 | `Import Recent File` | | disabled |
| 24 | `Search Adobe Stock` | | disabled |
| 25 | `Export` ▸ | | SUBMENU: `Media…` (`Ctrl+M`, `onExport`); `Send to Adobe Media Encoder` (disabled); `Captions` (disabled); `EDL` (disabled); `OMF` (disabled); `AAF` (disabled); `Final Cut Pro XML` (disabled); ───; `Octavius → Premiere Pro…` → `onConnectorExport("premiere")`; `Octavius → DaVinci Resolve…` → `onConnectorExport("resolve")` |
| 26 | ─── | | |
| 27 | `Get Media File Properties` | | disabled |
| 28 | `Project Settings` | | disabled |
| 29 | `Production Settings` | | disabled |
| 30 | `Project Manager` | | disabled |
| 31 | ─── | | |
| 32 | `Exit` | | disabled |

#### Edit
1. `Undo` — `Ctrl+Z` — `onUndo`.
2. `Redo` — `Ctrl+Shift+Z` — `onRedo`.
3. ───.
4. `Cut` — `Ctrl+X` — `editActions.onCut`; disabled `!hasActiveClip` (tooltip `na`).
5. `Copy` — `Ctrl+C` — `onCopy`; disabled `!hasActiveClip`.
6. `Paste` — `Ctrl+V` — `onPaste`; disabled `!editActions`.
7. `Clear` — `Delete` — `onClear`; disabled `!hasSelection`.
8. ───.
9. `Duplicate` — `Ctrl+Shift+/` — `onDuplicate`; disabled `!hasActiveClip`.
10. `Select All` — `Ctrl+A` — `onSelectAll`; disabled `!editActions`.
11. `Deselect All` — `Ctrl+Shift+A` — `onDeselectAll`; disabled `!hasSelection`.
12. ───.
13. `Mark In` — `Shift+I` — `onMarkIn`; disabled `!editActions`.
14. `Mark Out` — `Shift+O` — `onMarkOut`; disabled `!editActions`.
15. `Clear In and Out` — `Shift+P` — `onClearMarks`; disabled `!editActions`.
16. ───.
17. `Find` — `Ctrl+F` — `onFind`.
18. `Preferences` ▸ — SUBMENU (all disabled `na`, in order): `General`, `Audio`, `Auto Save`,
    `Captions`, `Labels`, `Media`, `Memory`, `Playback`, `Timeline`, `Trim`.

#### Clip
1. `Unlink` — `Ctrl+Shift+L` — `onUnlink`; disabled `!isClipLinked || !activeClipId`;
   tooltip `na` if no clip, else `"Clip is not linked"`.
2. `Link` — `Ctrl+L` — `onLink`; disabled `!canLink` (`canLink = selectedIds.length >= 2`).
3. ───.
4. `Speed/Duration…` — `Ctrl+R` — `onSpeedDuration`; disabled `!activeClipId`. **STUB**
   (shows `"Speed/Duration: open a clip in the timeline to adjust speed."`).
5. ───.
6. `Nest…` — `onNest`; disabled `!activeClipId`. **STUB**
   (`"Nest: nesting is not yet supported in this build."`).
7. ───.
8. `Enable` — `onToggleEnable`; `checked: isClipEnabled`; disabled `!activeClipId`.
9. `Label` ▸ — 14 items in order: `Aqua`, `Blue`, `Cyan`, `Green`, `Magenta`, `Olive`,
   `Orange`, `Purple`, `Red`, `Rose`, `Sky Blue`, `Tan`, `Yellow`, `None`;
   each → `onLabel(LABEL_NAME_TO_KEY[label] ?? label.toLowerCase())`.
10. `Rotoscope Subject…` — `onRotoscope`; disabled `!activeClipId`.
11. `Add Track…` — `onAddTrack`.

#### Sequence
1. `Sequence Settings…` — disabled.
2. ───.
3. `Add Tracks…` — `sequenceActions.onAddTrack`.
4. `Delete Tracks…` — `onDeleteTrack`; disabled `!hasAnyClips`; tooltip `"No tracks to delete"`.
5. ───.
6. `Render Previews In-to-Out` — `Enter` — dispatches `CustomEvent("preview-render-in-to-out")`;
   tooltip `"Render preview segments over the mark range (or the whole sequence)"`.
7. `Cancel Preview Render` — dispatches `CustomEvent("preview-render-cancel")`.
8. ───.
9. `Remove Edit` — disabled. 10. `Remove All Edits` — disabled.
   (Comment: `onAddEdit`/`onAddAllEdits` declared optional with no producer.)

#### Markers
1. `Add Marker` — `M` — `onAddMarker`.
2. `Clear Selected Marker` — `Alt+M` — `onClearSelected`; disabled `!hasSelectedMarker`;
   tooltip `"No marker selected"`.
3. `Clear All Markers` — `onClearAll`; disabled `!hasAnyMarkers`; tooltip `"No markers to clear"`.
4. ───.
5. `Go To Next Marker` — `Shift+M` — `onNextMarker`; disabled `!hasAnyMarkers`.
6. `Go To Previous Marker` — `Ctrl+Shift+M` — `onPreviousMarker`; disabled `!hasAnyMarkers`.
7. ───.
8. `Edit Marker` — `onEditMarker`; disabled `!hasSelectedMarker`; tooltip `"No marker selected"`.
9. `Delete Selected Marker` — `Delete` — `onClearSelected`; disabled `!hasSelectedMarker`.

#### Graphics & Titles
1. `New Layer` ▸ — SUBMENU (all disabled): `Text`, `Rectangle`, `Ellipse`, `Legacy Titler`.
2. ───.
3. `Track Matte Key` — disabled.
4. `Essential Graphics` — disabled.
5. ───.
6. `Captions` — disabled.

#### View
1. `Zoom In` — icon `<ZoomIn size={13} />` — `onZoomIn`.
2. `Zoom Out` — icon `<ZoomOut size={13} />` — `onZoomOut`.
3. `Fit in View` — `onZoomFit`.
4. `100%` — `onZoom100`.
5. ───.
6. `Show/Hide Rulers` — `onToggleRulers`; `checked: showRulers` (default `true`).
7. ───.
8. `Full Screen` — `onFullScreen`.
(Only menu using icons: `ZoomIn`/`ZoomOut`, `size={13}`.)

#### Window
1. `Workspace` ▸ — SUBMENU in order:
   `Editing` (checked `activeWorkspace==="edit" || !activeWorkspace`, `onShowEdit`);
   `Agenting` (checked `=== "agenting"`, `onShowAgenting`);
   `Color` (checked `=== "color"`, `onShowColor`);
   `Effects` (disabled); `Assembly` (disabled);
   `Audio` (checked `=== "audio"`, `onShowAudio`);
   `Learning` (disabled); ───; `Reset to Saved Layout` (disabled).
2. `Source Monitor` — checked `panelVisibility?.sourceMonitor` — `togglePanel("sourceMonitor")`.
3. `Project Panel` — checked `projectPanel` — `togglePanel("projectPanel")`.
4. `Preview` — checked `preview` — `togglePanel("preview")`.
5. `Effect Controls` — checked `effectControls` — `togglePanel("effectControls")`.
6. `Keyframe Panel` — checked `keyframePanel` — `togglePanel("keyframePanel")`.
7. `Timeline` — checked `timeline` — `togglePanel("timeline")`.
8. ───.
9. `Video Scopes` — checked `videoScopes` — `togglePanel("videoScopes")`.
10. ───.
11. `Rotoscope Panel` — checked `rotoscopePanel` — `togglePanel("rotoscopePanel")`.
12. ───.
13. `Browser` — checked `isBrowserWorkspaceVisible()` — toggle
    `closeBrowserWorkspace()` / `restoreBrowserWorkspace()`.

#### Help
1. `Keyboard Shortcuts` — `Ctrl+Alt+K` — `openShortcutsDialog`.
2. `User Guide` — disabled.
3. `System Requirements` — disabled.
4. ───.
5. `About` — disabled.

### 2.5 Menu container & dialogs
- Container `div.flex items-center gap-0.5 px-2 select-none` (gap 2px, pad 8px), maps
  `menuNames = Object.keys(menuItems)` → `<MenuDropdown label name items isOpen={openMenu===name}
  onToggle={() => toggleMenu(name)} onClose={closeAllMenus} onRightClick={() => openMenuByName(name)} />`.
- `useShortcut("mod+alt+k")` → shortcuts dialog; `useShortcut("mod+f")` → Find dialog.
- `doFind(query, cycle)`: lowercases/trims, matches clips by `name`, on no match notice
  `No clips found for "${query}"`; else `setSelection([id])`, dispatch
  `{type:"SET_PLAYHEAD", payload:{timeMs: target.display.from}}`,
  `driveNativeTransport({type:"seek", timeMs})`, `driveNativeAudio({type:"seek", timeMs})`.
- **Find dialog portal** (z-10060): backdrop `fixed inset-0 z-[10060] flex items-start
  justify-center pt-20 bg-black/30` (80px top); panel `bg-popover border border-border
  rounded-md shadow-2xl w-[360px] p-3 flex flex-col gap-2`; title `Find Clips (Ctrl+F)`;
  input `placeholder="Clip name…"` class `flex-1 h-7 px-2 rounded border border-border
  bg-background text-xs focus:outline-none focus:ring-1 focus:ring-primary` (28px/8px);
  buttons `Find` (`h-7 px-3 rounded bg-primary text-primary-foreground text-xs hover:bg-primary/90`),
  `Next` (`h-7 px-2 rounded border border-border text-xs hover:bg-white/10`),
  `Close` (`text-xs text-muted-foreground hover:text-foreground`). Enter cycles when same
  query & input focused; Escape closes.
- Also mounts `<KeyboardShortcutsDialog open={shortcutsOpen} .../>` and `<EditorNoticeHost />`.
- Workspace subscription: `useBrowserWorkspaceOpen/Minimized/Visible()` keep Browser check in sync.

### 2.6 Menu action implementations (commands emitted)
- **clipActions** (`activeClipId && activeClip` required, else undefined → many Clip items disabled):
  `isClipEnabled = details?.enabled !== false`, `isClipLinked = !!linkGroupId`,
  `canLink = selectedIds.length >= 2`;
  `onRename` → `dispatch({type:"UPDATE_CLIP", payload:{clipId, name}})` via `promptEditorText`
  (defined but **no menu item uses it**); `onUnlink` → `unlinkClips(selectedIds)`;
  `onLink` → `linkClips(selectedIds)`; `onSpeedDuration` → notice **STUB**;
  `onNest` → notice **STUB**; `onToggleEnable` → `UPDATE_CLIP details.enabled` for active
  + link group peers; `onLabel(color)` → `setClipLabel(cid, color || undefined)` per selected;
  `onRotoscope` → `setRotoscopePanelOpen(true)`; `onAddTrack` → `onCreateTrack` or
  `CustomEvent("opentrackmodal")`.
- **editActions**: `onCut` → `setClipboard` + `nativeContentRouter.copyToClipboard(ids)` +
  `removeTransition`/`deleteClips`; `onCopy` → clipboard + native copy;
  `onPaste` → in shell `nativeContentRouter.pasteFromClipboard(playhead)` then
  `nativePersistenceClient.getProject()` + `hydrateFromNativeProject`, fallback
  `pasteLocally()` (batch `ADD_CLIP` + `setSelection`, mirrored via
  `nativeContentRouter.batchBegin/dispatch/batchEnd`, rollback `batchCancel(true)`);
  `onClear` → `removeTransition`/`deleteClips`; `onDuplicate` → `cloneClip(activeClipId)`;
  `onSelectAll` → `setSelection(all non-transition clip ids)`; `onDeselectAll` →
  `clearSelection()`; `onFind` → open Find; `onMarkIn`/`onMarkOut` → `setMarkIn(playhead)` /
  `setMarkOut(playhead)`; `onClearMarks` → `clearMarks()`.
- **markerActions**: `onAddMarker` → `dispatch({type:"ADD_MARKER", payload:{marker:{id:
  crypto.randomUUID(), timeMs: playhead, label:"Marker", color:"color1", type:"sequence"}}})`;
  `onClearSelected` → `deleteSelectedMarker()`; `onClearAll` → `{type:"CLEAR_MARKERS"}`
  when markers exist; `onNextMarker` → `goToNextMarker()`; `onPreviousMarker` →
  `goToPreviousMarker()`; `onEditMarker` → `CustomEvent("edit-marker", {detail: marker})`
  using `window.__timelineMarkerSelectedId`; flags read from that global and
  `engineStore.timelineMarkers`.
- **viewActions**: `zoom = ui.zoom ?? 0.1`, `ZOOM_MIN=0.01`, `ZOOM_MAX=1`;
  `onZoomIn` → `setZoom(min(MAX, zoom*1.5))`; `onZoomOut` → `setZoom(max(MIN, zoom*0.75))`;
  `onZoomFit` → target width 2000 px, `newZoom = 2000/(durationSeconds*1000)` via
  `selectDuration`; `onZoom100` → `setZoom(1.0)`; `onToggleRulers` toggles local state and
  emits `CustomEvent("toggle-rulers", {detail: next})` via `setTimeout 0`;
  `onFullScreen` → `document.documentElement.requestFullscreen()` / `document.exitFullscreen()`.
- **sequenceActions**: `onAddTrack` → `createTrack("video", {name: \`V${maxNum+1}\`, order:
  maxOrder+1})` + `dispatch(addTrack(track))`; `onDeleteTrack` →
  `CustomEvent("opendeletetrackmodal")`; `hasAnyClips = Object.keys(clips).length > 0`.

---

## 3. `menu-list.tsx` — vertical media category rail

### 3.1 `MENU_ITEMS` (9, in order) — `id / icon / label / ariaLabel`
1. `uploads` / `Icons.upload` / **Uploads** / "Add and manage uploads"
2. `texts` / `Icons.type` / **Texts** / "Add and edit text elements"
3. `videos` / `Icons.video` / **Videos** / "Add and manage video content"
4. `captions` / `Icons.captions` / **Captions** / "Add and edit captions"
5. `images` / `Icons.image` / **Images** / "Add and manage images"
6. `audios` / `Icons.audio` / **Audio** / "Add and manage audio content"
7. `transitions` / `Icons.transition` / **Transitions** / "Add transition effects"
8. `ai-voice` / `Icons.volume` / **AI Voice** / "Generate AI voice from text"
9. `sfx` / `Icons.sfx` / **SFX** / "Generate SFX from text"

### 3.2 Button & container geometry
- `MenuButton` (memoized): `<div onClick>` class
  `cn("flex items-center justify-center flex-none h-7.5 w-7.5 cursor-pointer rounded-sm
  transition-[color,background-color] duration-200", isActive ? "bg-white/10 text-white" :
  "text-muted-foreground hover:bg-white/5 hover:text-white")` — `h/w-7.5` = **30px**,
  200ms transition; `<Tooltip delayDuration={10}><TooltipTrigger asChild>
  <IconComponent width={20} height={20} /></TooltipTrigger><TooltipContent side="bottom"
  align="center" sideOffset={8}>{item.label}</TooltipContent></Tooltip>`.
  **Note:** `ariaLabel` is in the data but never applied to the rendered `<div>`.
- Container `relative flex items-center py-2 px-2 bg-primary/7` (8px); scroll
  `overflow-x-auto scrollbar-hidden! w-full`; inner `flex items-center gap-2 w-fit mx-auto px-4`
  (8px gap, 16px pad).
- Fade overlays (conditional): `absolute left-0|right-0 top-0 bottom-0 w-8 bg-linear-to-r|l
  from-card to-transparent z-10 pointer-events-none` (32px) driven by `scrollLeft`
  vs `scrollWidth - clientWidth`, observed via scroll listener + `ResizeObserver`.
- `handleMenuItemClick(id)`: `setActiveMenuItem(id)`; `!isLargeScreen` → `setDrawerOpen(true)`,
  else `setShowMenuItem(true)`. `isActive = (drawerOpen && activeMenuItem===id) ||
  (showMenuItem && activeMenuItem===id)`. Drawer components are imported and a comment says
  "Drawer only on mobile/tablet" but **no `<Drawer>` is rendered in this file**.

---

## 4. `menu-list-horizontal.tsx` — horizontal text-button variant

- `menuItems` (6, in order): `texts`/**Text**/`Icons.type`; `videos`/**Video**/`Icons.video`;
  `captions`/**Captions**/`Icons.captions`; `images`/**Images**/`Icons.image`;
  `audios`/**Audio**/`Icons.audio`; `transitions`/**Transitions**/`Icons.transition`.
  Icons are declared but **not rendered** — `MenuButton` shows only `{item.label}`.
- `MenuButton`: `<Button onClick variant={isActive ? "default" : "ghost"} size="sm"
  className="text-muted-foreground">{item.label}</Button>`.
- Container `flex h-12 items-center border-t overflow-hidden` (48px); inner
  `flex items-center overflow-x-auto px-4 space-x-4` (16px pad, 16px between).
- Same `handleMenuItemClick` logic as §3 (drawer on small screens, sidebar on large).
- Mobile `<Drawer>` **is** rendered when `!isLargeScreen`:
  `DrawerContent className="max-h-[80vh] min-h-[340px] mt-0"`, `VisuallyHidden`
  `DrawerHeader`/`DrawerTitle`="Menu Options"/`DrawerDescription`="Select from available
  menu options", body `flex-1 overflow-auto` containing `<MenuItem />`.

---

## 5. `menu-item/menu-item.tsx` — active panel dispatcher

`ActiveMenuItem()` switch on `useLayoutStore().activeMenuItem`:
`"transitions"→<Transitions/>`, `"texts"→<Texts/>`, `"shapes"→<Elements/>`,
`"videos"→<Videos/>`, `"captions"→<Captions/>`, `"audios"→<Audios/>`,
`"images"→<Images/>`, `"voiceOver"→<VoiceOver/>`, `"elements"→<Elements/>`,
`"uploads"→<Uploads/>` (from `@/components/uploads/uploads`),
`"ai-voice"→<AiVoice/>` (from `./ai-voice`, **not in the requested read set**),
`"sfx"→<SFX/>`; default `null`.
Note the mismatch: menu rail emits `"ai-voice"` but `"voiceOver"` is a separate, likely
unreachable id. Wrapper:
`<div className="w-full flex-1 flex h-[calc(100%-50px)]" style={{fontSize:'10px', padding:'4px'}}>`.

---

## 6. Side-panel contents (menu-item/*)

### 6.1 `audios.tsx` — stock music
- Search `POST /api/audio/music` body `{limit:30, page, query: query?{keys:[query]}:{}}`,
  500 ms lodash debounce; maps `data.musics` → `{id, details:{src}, name, type,
  metadata:{author: description||""}}`; `data.pagination.hasMore`.
- UI: search `<Input placeholder="Search stock audios..." className="pl-10">` (40px left
  pad); overlay ghost Button `absolute left-1 top-1/2 h-6 w-6 -translate-y-1/2 p-0` (24px)
  with `Loader2 h-3 w-3 animate-spin` while loading else `Search h-3 w-3`; Enter triggers
  fetch. `Clear` outline Button **STUB** (`onClick` commented out, only `disabled=isLoading`).
- Loading: centered `Loader2 size={32}`; empty: `Music2 size={32} opacity-50` + `No music found`.
- Rows: `<AudioItem onAdd={handleAddAudio} ... />`; `Load More` Button
  `bg-primary/60 hover:bg-primary/80` with optional `Loader2 size={12}`.
- `handleAddAudio` → `addFileToTimeline({... fileName: name||"Audio", contentType:"audio/mp3",
  type:"audio", duration: metadata.duration ?? 10, ...})`. `Draggable` imported but unused.

### 6.2 `captions.tsx` — transcription captions
- Derives media items from engine clips (`type === "audio" || "video"`), captions grouped by
  `metadata.sourceUrl` via lodash `groupBy`.
- `<Select>` trigger `w-full`, `<SelectValue placeholder="Select media" />`, content `z-[200]`.
- States: no media → `Add video or audio and generate captions automatically.`;
  nothing selected → `Select video or audio and generate captions automatically.`;
  selected w/o captions → `Recognize speech in the selected video/audio and generate captions
  automatically.` + `Generate` Button (`variant="default" className="w-full"`, disabled while
  generating, `Loader2 mr-2 h-4 w-4 animate-spin` + `Generating...` else `Generate`).
- `createCaptions`: `transcribeMedia(url, "ES")` (`POST /api/transcribe` `{url,
  targetLanguage}`; **language hard-coded `ES`**), `fetchJsonFromUrl`, `loadFonts`
  `theboldfont` from `https://cdn.designcombo.dev/fonts/the-bold-font.ttf` size 64,
  `generateCaptions` with `containerWidth:800, linesPerCaption:1, parentId, displayFrom`;
  creates caption clips via `dispatchEditorCommands(createCmds)` (+ `addTrack("caption",
  name "S1")` when none) then `engineStore.dispatch(setSelection(clipIds))`.
- Caption rows (`CaptionItem`): `flex flex-col gap-2 rounded-lg p-2 hover:cursor-pointer
  hover:bg-slate-900`, active → `bg-captions-background text-captions-text`; shows
  `HH:MM:SS - HH:MM:SS` (`millisecondsToHHMMSS`) + `details.text`; click seeks via
  `setPlayhead` + `driveNativeTransport`/`driveNativeAudio` `{type:"seek"}`. Active when
  playhead within `[display.from, display.to]`.

### 6.3 `elements.tsx` — video layers / stickers / shapes
- Header `Elements` (`text-text-primary flex h-12 flex-none items-center px-4 text-sm font-medium`).
- `TAGS`: `stickers`/`Stickers`, `shapes`/`Shapes`. `STICKERS_TAGS` (`Featured`, `Emoji`,
  `Social`) defined but unused.
- "Video Layers" (`h3 text-xs font-medium text-muted-foreground mb-2`) — two `<Draggable>` rows,
  each `flex items-center gap-3 p-3 bg-secondary rounded-sm border hover:border-white/20
  transition-colors cursor-pointer` (12px):
  1. **Adjustment Layer** — icon tile `w-10 h-10 rounded bg-gray-500/20` with
     `<Layers className="w-5 h-5 text-gray-500" />`, title `Adjustment Layer`, subtitle
     `Apply effects to all layers below`, ghost `<Button size="sm" className="h-7 w-7 p-0">`
     with `<Plus className="h-4 w-4" />`; click → `handleAddAdjustmentLayer` →
     `addFileToTimeline({type:"adjustment", fileName:"Adjustment Layer",
     contentType:"adjustment/layer", duration:5000})`.
  2. **Color Matte** — tile `w-10 h-10 rounded bg-[#202027] border border-[#34343E]` with
     `<Palette className="w-5 h-5 text-[#A78BFA]" />`, title `Color Matte`, subtitle
     `Solid color layer`, same Plus button; click → `addFileToTimeline({type:"colormatte",
     fileName:"Color Matte", contentType:"colormatte/layer", color:"#3B82F6", duration:5000})`.
- Filter row (`HorizontalScroll`): `All` (default variant, `h-7 cursor-pointer`, **no onClick**),
  then `Stickers`/`Shapes` (outline, `size="sm"`, `h-7 cursor-pointer`, onClick
  `handleAllClick(tag.id,"all")`).
- Sections `Stickers` and `Shapes`: header with `View all` (`text-xs text-muted-foreground
  flex cursor-pointer` + `<ChevronRight className="ml-1 h-4 w-4" />`), each followed by four
  empty `w-16 h-16 bg-secondary rounded-lg` (64px) placeholder tiles.
- `ControlAllItems` returns **`null`** — **STUB** (comment: only drill-down was a dead
  visualizers gallery; stickers/shapes "View all" render nothing).

### 6.4 `images.tsx` — Pexels images
- `usePexelsImages()`; mount → `loadCuratedImages()`. Search `Input placeholder="Search
  images..." className="h-8 text-xs"` (32px) + secondary `<Button size="sm"
  className="h-8 px-2"><Search className="h-3 w-3" /></Button>`; Enter searches; empty query
  re-loads curated.
- Grid `grid grid-cols-2 gap-2 p-4 pt-2`; while loading with 0 results → 6 skeleton
  `aspect-video rounded-md bg-muted animate-pulse`. Each result `<Draggable>` with custom
  preview `w-40 h-24 rounded overflow-hidden bg-black` (160×96px) and tile
  `group relative aspect-video cursor-pointer overflow-hidden rounded-md bg-muted` containing
  `<ImageLoading class="h-full w-full object-cover transition-transform group-hover:scale-105">`
  + hover overlay `bg-black/40 opacity-0 group-hover:opacity-100` with
  `<PlusIcon className="h-6 w-6 text-white" />` (24px).
- `handleAddImage` → `addFileToTimeline({type:"image", contentType:"image/jpeg", duration:5,
  width: metadata.width ?? 1920, height: metadata.height ?? 1080})`.
- `Load more` Button (`variant="secondary" size="sm"`, disabled while loading; `Loader2
  h-4 w-4 animate-spin` else text `Load more`) shown when `hasNextPage`.

### 6.5 `sfx.tsx` — sound effects (**largely STUB**)
- `POST /api/audio/sfx` `{limit:30, page, query}`; maps `data.soundEffects`; 500 ms debounce.
  UI mirrors Audios: `Search sound effects...` input `pl-10`, ghost search Button h-6 w-6,
  commented-out `Clear` Button, `Music2 size={32}` + **`No music found`** (copy-paste of
  Audios), `Load More` `bg-primary/60`.
- `handleAddAudio` **does not write to the engine**: assigns `generateId()`, `console.log(payload)`,
  calls a module-local `dispatch(ADD_AUDIO, {payload, options:{}})` that **only `console.log`s**.
  `ADD_TEXT` and `generateId` import/const leftovers.

### 6.6 `texts.tsx` — text insert
- `insertClipToEngine(clipPartial)`: resolves track group (`audio`→"audio",
  `text`/`caption`→"text", else "video"); for `text`, if an active rotoscope subject exists
  and "send text behind subject" is on, calls `insertTrackAbove(sourceTrack.id)` and picks
  the track between source and subject; else `selectTracksByGroup(group)[0]` or `createTrack`
  + `dispatchEditorCommand(addTrack(track))`. `startMs = ui.playheadTime`, `dur = display diff
  || 5000`; centers text/caption: `posX=(canvas.width - (details.width||600))/2`,
  `posY=(canvas.height - (details.fontSize||120))/2`; then
  `dispatchEditorCommands([addClip(clip, track.id), selectClip(clipId)])`.
- UI: one `<Draggable data={TEXT_ADD_PAYLOAD} renderCustomPreview={<Button variant="secondary"
  className="w-60">Add text</Button>} shouldDisplayPreview={!isDraggingOverTimeline}>`
  wrapping `<div onClick={handleAddText} className={cn(buttonVariants({variant:"default"}),
  "cursor-pointer")}>Add text</div>`. `handleAddText` inserts `{type:"text", name:"Text",
  display 0–5000, text:"Heading and some body"}`.
- `handleAddAudio` (Music, src `https://cdn.designcombo.dev/preset76.mp3`, 10 s) and
  `handleAddImage` (Shape, src `https://cdn.designcombo.dev/rect-gray.png`) are **dead helpers** —
  not wired to any rendered control.

### 6.7 `transitions.tsx` — transition gallery
- `TRANSITIONS` from `../data/transitions`; grid
  `grid gap-2 [grid-template-columns:repeat(auto-fit,minmax(80px,1fr))]` inside
  `ScrollArea className="flex-1 px-4 max-h-full"`; outer `flex flex-1 flex-col py-4 max-h-full`.
- Tile style (inline, memoized): `backgroundImage: url(${transition.preview})`,
  `backgroundSize:"cover"`, `width:"70px"`, `height:"70px"` (70×70); label row
  `flex w-full h-6 items-center justify-center text-center overflow-hidden text-ellipsis
  whitespace-nowrap text-[12px] capitalize text-muted-foreground` → `transition.name ||
  transition.type`. Whole tile wrapped in `<Draggable data={transition}>`.

### 6.8 `videos.tsx` — Pexels videos
- `usePexelsVideos()`; mount → `loadPopularVideos()`. Search `Search videos...` input
  `h-8 text-xs` + secondary search Button (`Search h-3 w-3`), same as Images. Grid
  `grid-cols-2 gap-2 p-4 pt-2`, 6 skeletons; custom preview `w-40 h-24 rounded overflow-hidden
  bg-black` with `<img src={video.image} class="... opacity-80" />`; hover `bg-black/40` overlay
  + `<PlusIcon className="h-6 w-6 text-white" />`.
- `handleAddVideo` → `addVideoWithAudioExtraction({type:"video", contentType:"video/mp4",
  duration: metadata.duration ?? 5, width ?? 1920, height ?? 1080})`.
- `Load more` Button same as Images. `pexelsError`, `currentPage`, `clearVideos` destructured unused.

### 6.9 `voice-over.tsx` — **STUB panel**
- Header `Generate AI voice over`; `<Textarea placeholder="type your script here"
  className="text-[10px]" />`; label `Speaker voice` (`text-sm`) followed by an **empty
  `<div />`** — no voice selector. Footer container
  `relative bottom-4 mt-8 h-10 w-full px-4` with `<Button onClick={() => createVoiceOver()}
  size="sm" className="w-full">Generate Voice</Button>`.
- `createVoiceOver`: requires `voiceId && textValue`, else throws
  `"Please select a voice and text."` — since `voiceId` is never set, **the button always
  throws**. Calls `voiceOverMedia` (`POST /api/voice-over {voiceId,text}`, polls
  `/api/voice-over/{id}` every **2500 ms** until `COMPLETED`, then `console.log("voice over
  url", url)`; no clip inserted). Module-local `dispatch(ADD_TEXT,...)` only `console.log`s.

---

## 7. `media-toolbar.tsx` — horizontal insert/utility toolbar

### 7.1 Shared `ToolButton`
`<button onClick onDoubleClick title={label} class=cn("flex items-center justify-center
flex-none h-8 w-8 cursor-pointer rounded-lg border border-[rgba(255,255,255,0.06)] bg-[#1B1B22]
text-[#9A9AA3] transition-[color,background-color,border-color] duration-200 shrink-0
hover:bg-[#25252D] hover:text-foreground", isActive ? "!bg-[#292932] !text-foreground
!border-[rgba(167,139,250,0.4)]" : "")>` — **32×32px**, native `title` tooltip (not shadcn).

### 7.2 Container
Outer `div.flex w-full`; hidden `<input id="media-toolbar-file-input" type=file multiple
accept={MEDIA_ACCEPT}>`; strip `relative flex items-center gap-2 py-2 px-2 bg-[#0d0e0f]/95
border-b border-border/30 w-full` (8px); scroll `overflow-x-auto scrollbar-hidden! flex-1
min-w-0 flex items-center`; inner `flex items-center gap-2 w-fit mx-auto px-4` (8px/16px).

### 7.3 Tool buttons — exact order (10)
| # | label (title) | icon (all `w-3.5 h-3.5` = 14px) | action |
|---|---|---|---|
| 1 | `Upload Media` | `Upload` | `fileInputRef.current?.click()` |
| 2 | `Text` | `Type` | `handleAddText` — creates 5 s text clip (`fontFamily:"Inter"`, `fontSize:80`, text `New Text`, scale `DEFAULT_CAPTION_SCALE`), selecting it; track T1 created if needed |
| 3 | `Videos` | `VideoIcon` (`Video as VideoIcon`) | toggles Videos dropdown; `isActive` when open |
| 4 | `Captions` | `CaptionsIcon` | `handleAddCaption` — creates 5 s caption clip (`fontSize:60`, text `Caption`, track S1), selecting it |
| 5 | `Images` | `ImageIcon` (`Image as ImageIcon`) | toggles Images dropdown |
| 6 | `Audio` | `Music` | toggles Audio dropdown |
| 7 | `Snapshot` | `Camera` | **STUB** `onClick={() => {}}` |
| 8 | `Volume` | `VolumeX` if 0, `Volume1` if ≤50, else `Volume2` | toggles volume slider; double-click mutes/unmutes; tooltip `Volume — select a video or audio clip` or `Volume ${n}% · Click for slider · Double-click to ${mute|unmute}` |
| 9 | `Waveform` | `AudioWaveform` | toggles meter; `isActive` = `waveformMeterVisible` |
| 10 | `Keyframes` | `Diamond` | toggles keyframe editor; `isActive` = `keyframeEditorVisible` |

No separators in this toolbar (all buttons in one `gap-2` row).

### 7.4 Media dropdowns (items 3 / 5 / 6)
Common panel `absolute top-full left-1/2 -translate-x-1/2 mt-1 w-56 bg-card border rounded-md
shadow-lg z-50 p-2` (4px top, **224px** wide, 8px pad), click stops propagation.
Header row `flex justify-between items-center mb-2 pb-2 border-b` (8px) with title
`text-sm font-medium` and close `<button className="p-1 hover:bg-muted rounded"><X
className="w-4 h-4" /></button>` (16px). Titles: `Videos`, `Images`, `Audio`.
Empty strings: `No videos uploaded`, `No images uploaded`, `No audio uploaded`
(`text-center py-4 text-muted-foreground text-sm`). Lists:
- Videos/Audio: `flex flex-col gap-2 max-h-48 overflow-y-auto` (192px max), row button
  `w-full flex items-center gap-2 p-2 rounded hover:bg-muted text-left` with `VideoIcon`/
  `Music` `w-4 h-4 shrink-0` + truncated `fileName`. Videos → `addVideoWithAudioExtraction`;
  Audio → `addFileToTimeline`.
- Images: `grid grid-cols-3 gap-2 max-h-48 overflow-y-auto`; buttons `aspect-square rounded
  overflow-hidden hover:ring-2 hover:ring-primary` with `<img object-cover>` → `addFileToTimeline`.
- Footer upload button (each): `w-full mt-2 flex items-center justify-center gap-2 p-2 rounded
  bg-primary text-primary-foreground text-sm hover:bg-primary/90` with `<Upload className="w-4
  h-4" />`; labels **`Upload Video`**, **`Upload Image`**, **`Upload Audio`**.

### 7.5 Volume slider (portal, lines 34–214 / 738–758)
Constants: `VOLUME_RANGE = 200` (percent, 0–200, 100 = unity, shared with Effect Controls),
`VOLUME_TRACK_H = 96` px. Anchored to Volume button rect:
`volumeAnchor = {x: rect.left + rect.width/2, y: rect.top}` updated on resize/scroll(capture).
Portal `div.fixed z-[10010] flex flex-col items-center` with inline
`left:x, top:y-4, transform:"translate(-50%,-100%)"`.
`VolumeSlider`: `role="slider"`, `aria-label="Clip volume"`, `aria-valuemin=0`,
`aria-valuemax=200`, `tabIndex=0`, inline `width:28, paddingTop:26, paddingBottom:8,
touchAction:"none", cursor:"ns-resize"`.
- Value bubble `mb-1.5 px-1.5 py-0.5 rounded-md text-[10px] font-mono tabular-nums
  transition-opacity duration-150 pointer-events-none`, bg `#15151B`, border
  `1px solid rgba(255,255,255,0.09)`, color `#F2F0F5`; content `${dragValue}%` /
  `mix` / empty; opacity 1 when dragging or `mixed`.
- Track `relative w-[3px] rounded-full` (3px), height 96px, bg `rgba(255,255,255,0.12)`;
  fill `absolute bottom-0 left-0 right-0 rounded-full`, height `${pct}%`, bg `var(--pc-accent)`;
  unity tick `absolute left-1/2 -translate-x-1/2 w-[9px] h-px` (9px), `bottom:"50%"`,
  bg `rgba(255,255,255,0.28)`; vertex `absolute left-1/2 rounded-full pointer-events-none`,
  12×12, bg `#F2F0F5`, border `1px solid rgba(0,0,0,0.45)`, `bottom: calc(${pct}% - 6px)`,
  `transform: translateX(-50%)`; drag shadow `0 0 0 3px rgba(167,139,250,0.22), 0 1px 4px
  rgba(0,0,0,0.5)`, idle shadow `0 1px 4px rgba(0,0,0,0.5)`; transition
  `bottom 120ms ease-out, box-shadow 150ms ease` when idle.
- Keyboard: ArrowUp/Down step 1 (Shift = 10), Home = 0, End = 200. Pointer: left button,
  pointer capture, drag coalesced via `requestAnimationFrame`.
- Writes `dispatchEditorCommand(setVolume(cid, clamped))` for each audible volume target
  (extraction-muted video volumes redirect to companion audio); one vertical gesture =
  one batch via `engineStore.beginBatch()/endBatch("Volume")` +
  `nativeContentRouter.batchBegin()/batchEnd()`; safety `endBatch` when the popover unmounts mid-drag.
- `lastNonZeroVolumeRef` default 100 used for double-click unmute.

### 7.6 Waveform info popover
`absolute top-full left-1/2 -translate-x-1/2 mt-1 w-36 bg-card border rounded-md shadow-lg
z-50 p-3 flex flex-col items-center gap-2` (**144px**, 12px pad): heading `Waveform Meter`
(`text-[10px] font-medium text-muted-foreground uppercase tracking-wider`), body
`Real-time dB meter shown on the right side of the timeline` (`text-[10px] centered
leading-tight`), emerald dot `w-1.5 h-1.5 rounded-full bg-emerald-500 animate-pulse` +
`Meter visible` (`text-emerald-500`), `Hide Meter` button `text-[10px] px-2 py-1 rounded
bg-muted hover:bg-muted/80 w-full mt-1`. Toggling emits `CustomEvent("timeline-waveform-toggle",
{detail: visible})`.

### 7.7 Keyframes toggle
Emits `CustomEvent("timeline-keyframe-editor-toggle", {detail: visible})`; local state also
kept in sync by listening to the same event.

---

## 8. `editing-toolbar.tsx` — vertical editing tool rail

`EditorTool` union: `select | trackSelect | rippleEdit | razor | pen | rectangle | hand | text`.
`tools` array (8), every icon `className="w-4 h-4"` (**16px**), cursor from `getToolCursor(id)`:
| # | id | icon | label | shortcut |
|---|---|---|---|---|
| 1 | `select` | `MousePointer2` | `Selection Tool` | `V` |
| 2 | `trackSelect` | `List` | `Track Select Forward` | `A` |
| 3 | `rippleEdit` | `ArrowRightLeft` | `Ripple Edit Tool` | `B` |
| 4 | `razor` | `Scissors` | `Razor Tool` | `C` |
| 5 | `pen` | `Pen` | `Pen Tool` | `P` |
| 6 | `rectangle` | `Square` | `Rectangle Tool` | `R` |
| 7 | `hand` | `Hand` | `Hand Tool` | `H` |
| 8 | `text` | `Type` | `Text Tool` | `T` |

`toolRows = [tools.slice(0,4), tools.slice(4,8)]` is declared but rendering uses a flat
`tools.map` with inline separators.

Geometry: `cn("flex flex-col py-2 px-0.5 bg-[#141419] border-r border-[#2E2E37] w-11
flex-none", className)` — **44px** wide; inner `flex flex-col gap-1 h-full items-center` (4px).
Separators: `(i === 4 || i === 6)` → `<div aria-hidden="true" className="h-px w-5 bg-white/10
my-0.5" />` (20px wide, 2px vertical margin) — **two** separators: after `razor` (idx 3→4)
and after `rectangle` (idx 5→6).
Buttons: `cn("w-8 h-8 flex items-center justify-center rounded-lg
transition-[color,background-color,border-color] duration-150", activeTool===id ?
"bg-[#292932] text-foreground ring-1 ring-[rgba(167,139,250,0.4)]" :
"text-[#9A9AA3] hover:text-foreground hover:bg-[rgba(255,255,255,0.04)]")` (32px, 150ms);
`aria-label` and `title` both `` `${label} (${shortcut})` ``.

Behavior: active tool from `ui.activeTool ?? "select"`; click → `engineDispatch(setToolCommand(id))`;
`text` also calls `doAddText`. `doSplit`/`doSplitAtPlayhead` use `firstSelectedClipId` or
`selectClipAtPlayhead` + `guardedSplitClip` at `ui.playheadTime`. `doDelete` splits selection into
transitions (`removeTransition`) and clips (`deleteClips`) when `selectionLength > 0`.
Body cursor set from `getToolCursor(activeTool)` with `data-tool` attribute. Keyboard (only when
no ctrl/cmd and not in input/textarea): `v/a/b/c/p/r/h` set tool; `c` while `razor` active →
split at playhead; `t` → `doAddText` (does **not** select the tool); `delete/backspace` → `doDelete`.
Unused imports: `Trash2`, `selectAllClips`, `selectTrackClips`, `selectScroll`.

---

## 9. `timeline-toolbar.tsx` — timeline tool rail + Delete

`ToolType` union: `select | cut | rippleEdit | trackSelect | slip | pen | rectangle | hand |
text | zoomIn | zoomOut` (last two unused). String consts `ACTIVE_SPLIT`, `LAYER_DELETE`,
`TIMELINE_SCALE_CHANGED`, `ADD_TEXT` all unused.

`tools` array (9), icons all `w-3.5 h-3.5` (**14px**):
| # | id | icon | label | shortcut |
|---|---|---|---|---|
| 1 | `select` | `MousePointer2` | `Selection` | `V` |
| 2 | `cut` | `Scissors` | `Cut` | `C` |
| 3 | `rippleEdit` | `ArrowRightLeft` | `Ripple Edit` | `B` |
| 4 | `trackSelect` | `List` | `Track Select` | `A` |
| 5 | `slip` | `MoveHorizontal` | `Slip` | `Y` |
| 6 | `pen` | `Pen` | `Pen` | `P` |
| 7 | `rectangle` | `Square` | `Rectangle` | `R` |
| 8 | `hand` | `Hand` | `Hand` | `H` |
| 9 | `text` | `Type` | `Text` | `T` |

Geometry: `cn("flex bg-[#0E0E12] border-r border-[rgba(255,255,255,0.05)] h-full
overflow-hidden", className)`; inner `flex flex-col items-center py-2 px-0.5 gap-0.5 flex-1`
(2px gap). Tool buttons use the **same** 32px rounded-lg active/inactive classes as §8;
`title` = `` `${label}${shortcut ? ` (${shortcut})` : ""}` `` (no `aria-label`).
After the 9 tools: separator `<div className="w-6 h-px bg-border my-1" />` (24px, 4px margin).
Then **Delete** button: `onClick={doDelete}`, `disabled={selectionLength===0}`, classes
`enabled: text-muted-foreground hover:bg-destructive/20 hover:text-destructive`,
`disabled: text-muted-foreground/30 cursor-not-allowed`, `title="Delete (Del)"`,
`<Trash2 className="w-3.5 h-3.5" />`.

Behavior: `activeTool` is **local** state (default `"select"`), not engine; optional
`onToolChange(toolId)` prop. Text click → `doAddText` (creates text clip with
`fontFamily:"Roboto"` — differs from editing toolbar's `Inter`). Split uses `getCurrentTime()`
(time util) rather than engine playhead. Keyboard (no ctrl guard): `v/b/a/y/p/r/h/t`,
`c` (split when cut active), `delete/backspace` → `doDelete`. Unused import: `cloneClip`.

---

## 10. Disabled / STUB inventory (consolidated)

**Hard-disabled menu items** (always `disabled`, tooltip `na` unless noted):
File → New submenu `Project…`, `Production…`, `Team Project…`, `Sequence…`;
`Open Production…`, `Open Team Project…`; Open Recent → `No recent files`;
`Close`, `Close Project`, `Close All Projects`; `Save a Copy…`, `Save as Template…`,
`Save All`, `Revert`; `Link Media`, `Make Offline`; `Import Recent File`,
`Search Adobe Stock`; Export → `Send to Adobe Media Encoder`, `Captions`, `EDL`, `OMF`,
`AAF`, `Final Cut Pro XML`; `Get Media File Properties`, `Project Settings`,
`Production Settings`, `Project Manager`, `Exit`.
Edit → Preferences submenu: all 10 (`General…Trim`).
Sequence → `Sequence Settings…`, `Remove Edit`, `Remove All Edits`.
Graphics & Titles → `New Layer` submenu all 4, `Track Matte Key`, `Essential Graphics`,
`Captions`.
Window → Workspace submenu `Effects`, `Assembly`, `Learning`, `Reset to Saved Layout`.
Help → `User Guide`, `System Requirements`, `About`.

**Conditionally disabled**: Edit Cut/Copy/Duplicate (no active clip), Paste/Select All/Mark
In/Mark Out/Clear In and Out (no `editActions`), Clear/Deselect All (no selection);
Clip Unlink/Link/Speed-Duration/Nest/Enable/Rotoscope (no active clip or no link);
Sequence Delete Tracks (no clips); all Markers nav/clear/edit items (no markers/selection).

**Functional stubs**: Clip `Speed/Duration…` and `Nest…` (notice only); Navbar
`handleCreateProject`; media-toolbar `Snapshot`; Audios/SFX `Clear` buttons;
`elements.tsx` `ControlAllItems` (returns null) and `All` filter (no handler);
`sfx.tsx` entire add flow (console-only `dispatch`); `voice-over.tsx` entire panel
(console-only `dispatch`, no voice selector → always throws); `texts.tsx` `handleAddAudio` /
`handleAddImage` dead helpers; navbar `ResizeVideo`/`RESIZE_OPTIONS` dead code.

**Missing wiring / inconsistencies**: `menu-list.tsx` declares `ariaLabel` but never renders
it, and imports `<Drawer>`/`<MenuItem>` without mounting them; `menu-list-horizontal.tsx`
declares icons but renders label-only buttons; `menu-item.tsx` maps `"voiceOver"` (a string
the rails never emit) to `VoiceOver` while `"ai-voice"` maps to `AiVoice` (file not in read
set); `editing-toolbar.tsx` and `timeline-toolbar.tsx` duplicate tool logic with different
shortcut keys (`razor` vs `cut`), different text font (`Inter` vs `Roboto`), and different
time sources; `timeline-toolbar.tsx` keyboard handler lacks the input/textarea and ctrl/cmd
guards present in `editing-toolbar.tsx`.
