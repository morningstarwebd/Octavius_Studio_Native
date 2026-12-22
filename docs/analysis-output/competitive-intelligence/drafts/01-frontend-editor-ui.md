# 01 — Frontend Editor UI (`apps/editor-ui`)

Repo-inspection report for Octavius Studio Native (`D:\Octavius_Studio_Native`).
Evidence-first: every claim cites source (`file:line`). No repository file was
modified; this report is the only write. No build and no full test suite was run
(two static contract tests were run; see §6).

Inspection date: 2026-12-22.

**Path convention.** Unless prefixed, paths are relative to
`D:\Octavius_Studio_Native\apps\editor-ui\` (`src/...`, `tests/...`). Rust-side
references are relative to the repo root (`apps/desktop/src-tauri/...`,
`rust/engine/...`).

---

## 1. Scope & coverage ledger

### 1.1 Inventory (measured in this session)

Counts include `.ts/.tsx` (and `.css` where noted), excluding `node_modules`,
`.next`, `.next.cold-build-audit` and `out`.

| Area | Path | Files | Lines |
|---|---|---:|---:|
| App routes | `src/app` | 6 (incl. `globals.css`, `icon.png`) | 1,096 |
| Shared components | `src/components` | 81 | 7,113 |
| Features | `src/features` | 796 (incl. 2 CSS) | 177,841 |
| Hooks | `src/hooks` | 10 | 573 |
| Lib | `src/lib` | 28 | 1,849 |
| Store | `src/store` | 2 | 1,398 |
| Utils | `src/utils` | 2 | 43 |
| Constants | `src/constants` | 0 (empty dir) | 0 |

Feature sub-tree breakdown (largest first):

| Sub-tree | Files | Lines |
|---|---:|---:|
| `features/editor` | 776 | 173,309 |
| `features/browser-agent` | 15 | 3,815 |
| `features/media-search` | 5 | 717 |

Inside `features/editor` (top-level sub-directories only): `panels` 139 files /
32,802 lines; `ai` 109 / 25,051; `data` 69 / 22,155; `engine` 55 / 13,261;
`player` 46 / 11,942; `timeline` 56 / 11,609; `bridge` 36 / 7,614; `render` 30 /
7,449; `control-item` 27 / 5,267; `rotoscope` 23 / 3,422; `scene` 18 / 3,432;
`export-workspace` 17 / 2,431; `utils` 17 / 2,222; `hooks` 14 / 1,521;
`store` 11 / 2,297; `layout` 10 / 1,809; `history` 9 / 2,645; `captions` 8 /
1,061; `settings` 7 / 1,540; `menu-adoption` 10 / 1,702; `curves` 12 / 2,041;
`transitions` 4 / 635; `audio` 4 / 369.

This is the 921-file / ~188k-line tree the lead notes describe. I did **not**
read every line; the dispositions below are the honest record.

### 1.2 Dispositions

Legend: **R** = read completely; **P** = partially read (exact ranges below);
**S** = surveyed (tree listing + targeted grep, representative files sampled);
**X** = excluded with justification.

| Area | Depth | Disposition |
|---|---|---|
| `src/app` routes + layout | 5 files | **R** (all page/layout files; `globals.css` only grepped) |
| `features/editor/editor.tsx` | 1 file | **R** (1–467) |
| `bridge/` (IPC, dispatch) | 36 files | **R**: `native-event-bridge.ts` (1–212), `native-invoke.ts` (1–91), `dispatch-facade.ts` (1–536), `native-content-driver.ts` (1–783), `native-command-scope.ts` (1–114), `native-ingest.ts` (1–110), `native-authority.ts` (1–23), `native-revision-mirror.ts` (1–157). **P**: `native-persistence-client.ts` 190–229, `native-vcs-client.ts` 1–70. **S**: remaining 28 bridge files (command literals extracted by grep). |
| `engine/engine-core` | 19 files | **R**: `store.ts` (1–662), `index.ts`. **P**: `reducer.ts` 1–80 (of 2,332; structure + exhaustiveness check), `commands.ts` (variant inventory by grep). **S**: factories, selectors, keyframe-engine, ripple-delete, property-registry. |
| `engine/` (non-core) | 36 files | **P**: `engine-provider.tsx` (1–244), `engine-hooks.ts` (1–399), `index.ts` (1–137). **S**: trim-logic, snap-engine, time-scale, split-guard by grep. |
| `timeline/` | 56 files | **R**: `timeline.tsx` (1–773), `timeline-drag-session.ts` (1–524), `timeline-trim-handler.ts` (1–98), `timeline-overlays-layer.tsx` (1–163), `timeline-header-toolbar.tsx` (1–38), `context-menu.tsx` (1–109). **P**: `timeline-clip-interactions.ts` 1–160, `header.tsx` 1–120, `clip-context-menu.tsx` 1–140. **S**: ruler, playhead, track headers, drop helpers, new-track-drop-resolver by grep/tree. |
| `panels/` | 139 files | **R**: `project-panel.tsx` (1–1276, in two reads), `effect-controls/effect-controls-inner.tsx` (1–142), `subtitle-panel.tsx` (1–127). **P**: `effect-controls-panel.tsx` 1–270 (of 292), `transition-panel.tsx` 1–180 (of 633), `effects-tab/part_02.tsx` 1–120 (of 375), `audio-lab/AudioLabPanel.tsx` 1–100 (of 849), `session-health-notice.tsx` 1–50, `rotoscope/rotoscope-panel.tsx` 1–60, `player/mask-overlay.tsx` 1–60. **S**: the other 130 panel files. |
| `player/` | 46 files | **R**: `native-preview-surface-host.ts` (1–190). **P**: `webgpu-preview-canvas.tsx` 1–110 (of 618). **S**: native-preview, transport drivers, mask overlay, playback diagnostics by grep/tree. |
| `scene/` | 18 files | **R**: `scene.tsx` (1–221), `preview-transport.tsx` (1–374), `empty.tsx` (1–108). **S**: interactions, native-preview-surface, guides. |
| `layout/` | 10 files | **R**: `editor-areas.tsx` (1–262), `resizable-panel-wrapper.tsx` (1–212), `sidebar-panels.tsx` (1–136), `keyboard-shortcuts-dialog.tsx` (1–211), `editor-context.tsx` (1–65). **P**: `editor-storage.ts` 1–120 (of 336). **S**: genie/animation files. |
| `hooks/` | 14 files | **R**: `use-shortcuts.ts` (1–235), `shortcut-bindings.ts` (1–133), `use-timeline-events.ts` (1–195), `surface-shortcut-guard.ts` (1–58). **S**: zoom, raf-throttle, caption import. |
| `store/` | 11 files | **R**: `use-store.ts` (1–98), `use-layout-store.ts` (1–121). **P**: `use-keyframe-store.ts` 1–240 (of 875). **S**: `use-preset-store`, crop/download/keyframe-selection/layout stores. |
| `src/store` | 2 files | **R**: `upload-store.ts` (1–1424). **S**: `extracted-audio-window.ts`. |
| `src/hooks`, `src/lib`, `src/utils` | 40 files | **R**: `hooks/use-media-query.ts`, `lib/*` only by tree. **S**: animation drivers/curves. |
| `settings/` | 7 files | **R**: `app-preferences.ts` (1–164). **P**: `preferences-dialog.tsx` 1–130 (of 356). **S**: project/sequence settings. |
| `menu-adoption/` | 10 files | **R**: `catalog.ts` (1–273), `plan.ts` (1–139), `useMenuAdoptions.tsx` (1–392), `adoption-dialogs.tsx` (1–128), `workspace-storage.ts` (1–62). **P**: `dialogs.tsx` 1–120, `actions.ts` 1–130. |
| `history/` | 9 files | **R**: `save-version-dialog.tsx` (1–179). **P**: `history-workspace-modal.tsx` by grep. **S**: remaining. |
| `export-workspace/` | 17 files | **R**: `export-client.ts` (1–219), `use-export-workspace.ts` (1–380). **S**: panels (video/audio/color/presets/queue). |
| `render/` | 30 files | **R**: `tauri-export-adapter.ts` (1–219). **S**: export snapshot/validator, preview cache, diagnostics. |
| `ai/` | 109 files | **P**: `ui/ai-panel.tsx` 1–150 (of 1,091). **S**: gateway client, tools, capability map, runtime by tree/grep. |
| `browser-agent/` | 15 files | **R**: `index.ts` (1–48), `browser-agent-window.tsx` (1–384). **P**: `browser-agent-client.ts` by command grep. **S**: remaining. |
| `media-search/` | 5 files | **R**: `state/media-search-store.ts` (1–219), `components/MediaSearchPanel.tsx` (1–143). **S**: result card, sources dialog/store. |
| `components/` | 81 files | **R**: `ui/resizable.tsx`, `editor-loader.tsx`, `loading-screen.tsx`. **P**: `color-picker/*` sampled (5 files, headers). **S**: `ui/*` (28), `shared/*` (16). |
| `data/` | 69 files | **S**: effect/transition/font registries. Large data tables; not logic. |
| `tests/` | 378 test files + fixtures/helpers | **S** all; **R** `panels-parity.test.ts`, `editor-layout-contract.test.ts`, `invoke-arg-case.test.ts`. |

Excluded: `node_modules/`, `.next/`, `.next.cold-build-audit/`, `out/`,
`public/` (static assets), `pnpm-lock.yaml` and build artifacts.

### 1.3 Not inspected

- The bodies of the large AI subsystem (109 files / 25k lines) beyond the panel
  header.
- Most of the 139 panel files, most of the 56 timeline files and most of the
  2,332-line TS reducer.
- The full Rust implementations behind the IPC handlers (separate drafts).
- No rendered UI was observed; all UI claims are static reading of JSX.

---

## 2. Architecture reconstructed

### 2.1 Runtime shape

The frontend is a Next.js 16 / React 19 single-page editor (`package.json`
dependencies `next ^16.0.7`, `react ^19.0.0`). There are **no API routes**:
`src/app` contains only `layout.tsx`, `page.tsx`, `edit/page.tsx`,
`edit/[...id]/page.tsx`, `export/page.tsx` and `globals.css` (inventory §1.1;
no `route.ts` exists anywhere under `apps/`).

The editor is client-only: `src/app/page.tsx:1-13` marks the page `"use client"`
and dynamically imports `@/features/editor` with `ssr: false`.
`src/components/editor-loader.tsx:6-9` does the same for the `/edit` routes.
`src/app/layout.tsx:34-62` is the only server component (metadata + providers:
`ThemeProvider`, `QueryProvider`, `StoreInitializer`, `BackgroundUploadRunner`,
`Toaster`, Vercel Analytics).

The app is designed to run inside the Tauri WebView. That is not an inference
from docs: `bridge/native-authority.ts:12-15` states the packaged app always runs
with a Tauri host, and `bridge/native-event-bridge.ts:10-14` says the adapter is
"inert outside the Tauri host" by design.

### 2.2 Routes and entry points

| Route | File | Behaviour |
|---|---|---|
| `/` | `src/app/page.tsx:1-13` | Editor |
| `/edit` | `src/app/edit/page.tsx:1-5` | Editor |
| `/edit/[...id]` | `src/app/edit/[...id]/page.tsx:1-12` | Editor; reads `params.id[0]` into `sceneId` and then **never uses it** (`<EditorLoader />` is rendered without props). |
| `/export` | `src/app/export/page.tsx:1-37` | Full-page export workspace (`useExportWorkspace`) |

Two routes (`/` and `/edit`) render the same editor; `/edit/[...id]` accepts an
id it ignores.

### 2.3 State ownership

There is no Redux/RTK and no single framework: state is split across one custom
external store, module singletons, React contexts and eight zustand stores.

| Store | Kind | Owner | Contents | Persisted |
|---|---|---|---|---|
| `engineStore` | Custom external store (`Map` of listeners) | `engine/engine-core/store.ts:260-657` | The whole `Project` (clips, tracks, sequences, effects, keyframes, uploads, UI state) + undo/redo stacks | Via autosave to `localStorage` (`layout/editor-storage.ts:15-18,85-120`) |
| Keyframe store | Module singleton + `useSyncExternalStore` | `store/use-keyframe-store.ts:124-198` | Hot keyframe read path, hydrated from `Project.keyframesByClip` (`:185-193`) | Through the engine project |
| `audioEditorStore` | Custom external store | `panels/audio-workspace/audio-editor-store.ts:1-30` | Audio workspace UI (tool, view mode, snap, range selection) | No |
| `trackPreviewManager` | Module singleton | `timeline/track-preview-manager.ts` | Drag preview strip | No |
| `timelineScrollSync` | Module singleton | `timeline/scroll-sync.ts` | Shared scroll offset | No |
| `pointerMediaDragSession` | Module singleton | `drag/pointer-media-drag.ts` | Pointer drag session | No |
| App preferences | Module + `localStorage` | `settings/app-preferences.ts:88-136` | Snap default, rendering profile | `octavius.app-preferences.v2` |
| Shortcut overrides | Module + `localStorage` | `hooks/shortcut-bindings.ts:11-13` | Rebound shortcuts | `octavius.shortcuts.v1` |
| Workspace layouts | Module + `localStorage` | `menu-adoption/workspace-storage.ts:7` | Panel visibility only (not sizes) | `octavius.workspaces.v1` |
| `useAIStore` | zustand | `ai/store/ai-store.ts:1` | AI chat/model/provider state | Vault restore at boot (`editor.tsx:137-142`) |
| `useSourceMonitorStore` | zustand | `panels/source-monitor/source-monitor-store.ts:16` | Source monitor sessions | No (cache by design, `:1-14`) |
| `useMediaSearchStore` / `useMediaSourcesStore` | zustand | `features/media-search/state/*` | Media search runs, provider keys | In memory (`media-sources-store.ts:6`) |
| `useSkillsStore` / `useUsageStore` / `useFontLibrary` / `frame-capture` | zustand | `ai/skills/skills-store.ts:9`, `ai/runtime/usage-store.ts:6`, `store/use-font-library.ts:1`, `ai/runtime/frame-capture.ts:17` | Skills, token usage, fonts, capture | Fonts via boot (`editor.tsx:343-361`) |
| React contexts | Context | `panel-visibility-context.tsx:66`, `layout/editor-context.tsx:28`, `panels/mask-drawing-context.tsx`, `panels/hsl-eyedropper-context.tsx`, `player/monitor-compare.tsx` | Panel visibility, fullscreen/selection, mask drawing, eyedropper, compare side | No |

State-ownership notes:

- The engine store is the single project owner; `use-store.ts:1-4` and
  `upload-store.ts:1-4` explicitly say "Pure React implementation ... Uses engine
  store for state, no Zustand".
- `engineStore.subscribe` is reference-counted per listener function
  (`store.ts:295-319`) and supports `skipPlayhead` (`:307,424-425`) so ~100+
  subscribers are not woken by playback ticks.
- Under native authority the local undo stacks stop growing
  (`editor.tsx:124` → `engineStore.setHistoryRecording(false)`), because Rust
  owns undo (`store.ts:264-278`; `dispatch-facade.ts:32-41`).

### 2.4 Data flow and the dispatch boundary

```
UI component / AI tool / menu
  → command factory (engine/commands/*.ts → { type, payload })
  → useEngineDispatch (engine/engine-provider.tsx:157-186)       ← React path
    or dispatchEditorCommand (bridge/dispatch-facade.ts:391-393) ← non-React path
  → createEditorDispatcher (bridge/dispatch-facade.ts:232-382)
      1. preview-mode read-only guard        (:244-251)
      2. project-switch barrier             (:258)
      3. deep-clone command (freeze)         (:224-230, :267)
      4. local engineStore.dispatch          (:268 → store.ts:327-410)
      5. native-command scope filter        (:280 → native-command-scope.ts:95-106)
      6. if in Tauri shell:                 (:282)
           nativeContentRouter.dispatchFenced / dispatch
           (bridge/native-content-driver.ts:475-575 / :446-464)
             → invokeNative("octavius_dispatch_fenced" | "octavius_dispatch")
  → Rust octavius-app Store (authoritative in the shell)
```

Facts that shape this pipeline:

- The local leg runs first and synchronously; a broken shell cannot break the
  web editor (`dispatch-facade.ts:25-31`).
- Under native authority the local leg is forced to `skipHistory: true`
  (`:266`), so it is an optimistic preview, not a second undo authority.
- Declines and failures are reconciled by re-reading Rust truth
  (`:132-138`, `:309-340`, `:350-380`).
- One gesture = one native batch: `createEditorBatchDispatcher`
  (`:419-446`) and `mirrorOrderedBatch` (`:449-531`) replay commands in order
  inside `octavius_batch_begin/end`, cancelling with `restore: true` on failure.
- A 424-line `CommandMailbox` (`bridge/command-mailbox.ts`) serialises commands,
  coalesces interactive ones by key and gives critical commands priority
  (`native-content-driver.ts:312-365,399-443`).

### 2.5 IPC surface

**Wrappers (two, and only two):**

| Wrapper | File | Contract |
|---|---|---|
| `invokeNative<T>(command, args?, opts?)` | `bridge/native-invoke.ts:67-90` | Reads `window.__TAURI_INTERNALS__.invoke`; returns `null` off-shell; 60 s default timeout (`:44`), rejects on timeout; Tauri v2 args are camelCase. |
| `listenNativeEvent<T>(event, handler, sub?)` | `bridge/native-event-bridge.ts:154-211` | Registers a callback via `transformCallback`, invokes `plugin:event|listen` with `target: {kind:"Any"}`, unwraps the `{event,payload,id}` envelope (`:33-38`), and tears down with `plugin:event|unlisten` (`:173-180`). |

There is deliberately **no `@tauri-apps/api` dependency** (`package.json`
dependencies; `native-event-bridge.ts:6-14` explains why).

**Command inventory.** A literal scan of `src/**/*.ts(x)` finds **215 distinct
`octavius_*` command names** (plus the unrelated default filename
`Octavius_Export`, `export/export-config.ts:225`). The Rust shell registers
**274** command names in one macro, `apps/desktop/src-tauri/src/app.rs:13-409`
(`octavius_registered_commands!`, expanded at `:655`).

- Every one of the 215 frontend command names is registered in Rust (no
  frontend command is missing a native handler).
- **59 Rust-registered commands have no literal frontend caller** (list in
  Appendix C). They are candidate dead surface (legacy audio transport, native
  snap/scopes/cache/effect-clipboard, some VCS verbs). Caveat: this is a
  source-text scan; an indirect caller (Rust-internal, another binary or a test
  harness) would not appear.
- The full command → call-site index is Appendix A.

**Events (frontend listeners → Rust emitters).** 17 distinct native events are
listened to, and each name occurs at least once under
`apps/desktop/src-tauri/src` (Appendix B), so no listener is orphaned.

Representative IPC by area (full list in Appendix A):

| Command | Called from | Native handler (registration) |
|---|---|---|
| `octavius_dispatch` | `bridge/native-content-driver.ts:457` (also `dispatch-facade.ts:15` comment) | `app.rs:100` |
| `octavius_dispatch_fenced` | `bridge/native-content-driver.ts:518,600` | `app.rs:102` |
| `octavius_project_envelope` | `bridge/native-content-driver.ts:466,495,505,587,618` | `app.rs:104` |
| `octavius_transaction_status` | `bridge/native-content-driver.ts:470,552` | `app.rs:106` |
| `octavius_batch_begin/end/cancel` | `bridge/native-content-driver.ts:593,614,625,634,641,649` | `app.rs:113-117` |
| `octavius_clipboard_copy/paste` | `bridge/native-content-driver.ts:657,661` | registered (macro) |
| `octavius_keyframe_add/update/remove/move` | `bridge/native-content-driver.ts:665-707` | registered (macro) |
| `octavius_mask_add/update/remove` | `bridge/native-content-driver.ts:711-741` | registered (macro) |
| `octavius_get_project` | `bridge/native-persistence-client.ts:221` | registered (macro) |
| `octavius_project_io_begin` | `bridge/native-persistence-client.ts:196` | `app.rs:78` |
| `octavius_project_save / save_copy / save_current` | `bridge/native-persistence-client.ts:199,202,205` | `app.rs:79-81` |
| `octavius_project_load` | `bridge/native-persistence-client.ts:210` | `app.rs:83` |
| `octavius_new_project` | `bridge/native-persistence-client.ts:217` — **no caller** | `app.rs:75` |
| `octavius_playback_play/pause/seek/...` | `player/native-transport-driver.ts:212,233,249`; `export-workspace/use-export-workspace.ts:332,342` | registered (macro) |
| `octavius_preview_attach_stream` + `octavius://preview-frame` | `player/webgpu-preview-canvas.tsx` (stream attach), `native-preview.ts`, `preview-context.ts` | registered / emitted |
| `octavius_export_start/status/cancel/capabilities` | `export-workspace/export-client.ts:172-188`; `render/tauri-export-adapter.ts:139,216` | registered (macro) |
| `octavius_browser_*` (≈30) | `features/browser-agent/browser-agent-client.ts` | registered (macro) |
| `octavius_ai_*` (12) | `ai/gateway/gateway-client/part_01.ts`, `part_02.ts` | registered (macro) |
| `octavius_audio_session_*` (≈20) | `bridge/native-audio-transport.ts` | registered (macro) |
| `octavius_vcs_*` (22) | `bridge/native-vcs-client.ts` | registered (macro) |

### 2.6 Native authority and persistence

Three persistence layers coexist:

1. **`localStorage` autosave** (`layout/editor-storage.ts`, key
   `acs_project_v1`, backup `acs_project_v1_recovery`, debounce 800 ms). Its
   header (`:9-13`) declares it the session's only cross-launch persistence and
   the boot/session-recovery authority. Autosave is scheduled from the editor
   shell (`editor.tsx:237-337`), flushed on `pagehide`/`visibilitychange`, and
   failures surface as notices (`:251-259`).
2. **Native project files** via the persistence client (`Save`, `Save As`,
   `Open`; `navbar.tsx:147-233`). Save/Open are desktop-only with explicit
   notices otherwise (`:151,179,200`).
3. **Native VCS versions** (`history/`, `bridge/native-vcs-client.ts`) — but see
   §4.3: the client is disabled by a hard-coded kill switch.

Hydration order at boot is documented as load-bearing: hydrate native, then
init asset storage, then migrate, then reconcile (`editor.tsx:143-190`).

### 2.7 Layout and panels

- Two responsive shells: ≥1024 px uses resizable panels
  (`editor.tsx:383-429`); <1024 px uses a vertical scene + media toolbar
  (`:431-450`).
- Panel set and default visibility: `panel-visibility-context.tsx:8-32`
  (project, effect controls, preview, source monitor, keyframe panel, timeline
  visible; video scopes, rotoscope, audio lab, AI chat hidden).
- Sizing is `react-resizable-panels` (`components/ui/resizable.tsx:9-23`);
  the main workspace layout is `layout/editor-areas.tsx:32-235`
  (outer main 80 / effect controls 20 in `editor.tsx:392-402`; vertical 60/40;
  top row Source 31 / Preview 47 / Transitions 22; bottom row Project 31 /
  Timeline 69).
- Panels can be expanded to a fullscreen/floating layer
  (`layout/resizable-panel-wrapper.tsx:16-210`, `layout/use-panel-fullscreen-animation.ts`)
  with a genie/FLIP animation (`panel-visibility-context.tsx:106-210`,
  `panels/panel-animation-layer.tsx`).
- Panel sizes are **not persisted**: no `autoSaveId` exists anywhere in `src`,
  and the workspace snapshot explicitly stores visibility only
  (`menu-adoption/workspace-storage.ts:3,15`).

### 2.8 Timeline UX

`timeline/timeline.tsx` is the coordinator (773 lines). Implemented interactions:

| Interaction | Evidence |
|---|---|
| Track/clip rendering, ordered tracks, virtual preview lane | `timeline.tsx:96-152`, `timeline-tracks-layer.tsx:394` |
| Playhead + ruler + markers, scroll-synced overlays | `timeline.tsx:698-702` |
| Lane seek: press/drag/scrub on `[data-timeline-seek-surface]`, exclusion list, rAF-throttled, resumes playback on release | `timeline.tsx:359-495`, `SEEK_EXCLUSION` `:366-367` |
| Clip select (linked group, Shift/Ctrl toggle), razor cut, ripple tool, track-select-forward | `timeline-clip-interactions.ts:72-160` |
| Clip move drag: 3 px deadzone, snap, auto-scroll, new-track affordance, Escape cancel, one native batch on release, overwrite resolution | `timeline-drag-session.ts:160-524` (`flush` `:183-249`, `begin` `:308-336`, `cancel` `:338-346`, `finalize` `:348-471`) |
| Trim: edge drag, frame snapping, source-rate/reverse aware, Shift = full recovery, ripple when ripple tool active, native batch | `timeline-trim-handler.ts:21-98` |
| Split: razor click at hover frame or playhead; `C` twice splits at playhead | `timeline-clip-interactions.ts:138-145`; `editing-toolbar.tsx:182-189,337-344` |
| Ripple delete with live preview regions | `timeline-ripple-actions.ts:104`; `timeline-overlays-layer.tsx:136-160` |
| Snap toggle (magnet), magnetic snap engine | `timeline.tsx:112-121`; `engine/subsystems/snap-engine.ts` (381 lines) |
| Copy/cut/paste with native clipboard authority | `timeline.tsx:201-301` |
| Drop media (HTML5 DnD + pointer drag), gap fit, new-track strip | `timeline.tsx:497-524,535-688`, `new-track-drop-resolver.ts`, `timeline-media-drop.ts` |
| Pan with hand tool | `timeline.tsx:325-357` |
| Context menu on clip/empty area | `timeline-context-menu-manager.tsx:417`, `clip-context-menu.tsx:349` |
| Transition handles: left/right resize with native batch | `timeline.tsx:726-758` |
| Audio workspace mode (`audioOnly`) with audio tools/range overlay | `timeline.tsx:75,90-121,303,760-762` |
| Track headers: mute/solo/lock/height resize | `track-headers/part_02.tsx` (512) |

Notable inconsistencies inside the timeline:

- `TimelineOverlaysLayer` still supports an external drop ghost, but the
  timeline passes a permanently invisible one
  (`timeline.tsx:759` → `dragGhost={{ x:0, y:0, width:0, height:36, visible:false }}`;
  consumer `timeline-overlays-layer.tsx:119-134`). The feature is dead; the
  preview strip superseded it.
- `setDropError` is kept only for its setter (`timeline.tsx:133`), and
  `dropError={null}` is passed to the tracks layer (`:725`), so drop errors are
  never displayed by the timeline itself.
- Two separate drag mechanisms coexist: native HTML5 DnD (`onDragOver/onDrop`,
  `:703-714`) and the custom pointer drag (`:625-688`).

### 2.9 Preview and playback

- The Program Monitor's pixel surface is `NativePreviewSurface`
  (`scene/scene.tsx:157-165`), which by default is an ordinary `<canvas>` fed by
  the Rust frame stream over `octavius_preview_attach_stream`; the JS side does
  a WebGPU blit with a WebGL2 fallback (`player/webgpu-preview-canvas.tsx:1-48`,
  `:27-29`, `:50-110`). Frame format is ORPV v2 with a documented binary header
  (`:31-47`).
- A separate **native HWND surface experiment** exists, activated only by the
  Rust-side env var `OCTAVIUS_NATIVE_PREVIEW_SURFACE`
  (`player/native-preview-surface-host.ts:4-14`); React queries status and
  reports geometry (`:95-190`). Default is the WebView canvas.
- Playback clock authority is Rust: the frontend mirrors ticks and drives
  `octavius_playback_*` (`hooks/use-timeline-events.ts:1-13`,
  `player/native-transport-driver.ts:711`).
- Transport UI (play/pause/step/seek bar/volume/timecode/grid/guides/display
  mode) is `scene/preview-transport.tsx:74-374`.
- Two preview consumers share the scene: the main monitor and a compare side
  (`player/monitor-compare.tsx`, `scene.tsx:24-26,101`).

### 2.10 Media pipeline

- Import is native-only: `handleFileUpload` (`store/upload-store.ts:1251-1424`)
  calls `nativeMediaClient.importMedia(path)` when the picker supplied a real
  path, otherwise `streamFileToNativeStorage` (`:1287-1297`), which uses the
  `octavius_ingest_blob_*` session in 1 MiB chunks
  (`bridge/native-ingest.ts:4-18,27,45-110`). Off-shell the ingest start returns
  null and the function throws "Native blob ingest is unavailable outside the
  desktop app" (`:60-66`).
- Uploads live in `Project.uploads` and mirror the native `MediaAsset`
  (`upload-store.ts:1323-1396`); both rows share the native id.
- Placement into the timeline is `addFileToTimeline` (`:368-778`),
  `addVideoWithAudioExtraction` (`:786-1087`) and `placeMediaDrop`
  (`:1104-1167`). Video drops place the video first, then extract audio in the
  background into a paired audio track (`:839-1087`).
- Media is stored by the native shell (`octavius_assets_init`), with asset URLs
  (`bridge/native-asset-url.ts`).

### 2.11 AI, browser and media search

- Agent X is a full in-app agent (`ai/`, 109 files): gateway client over native
  `octavius_ai_*`, a tool registry (`ai/tools/registry.ts`, `buildEditorTools`
  at `:224`), capability planner, runtime and UI. The AI panel is mounted only
  when `panelVisibility.aiChat` is true (`editor.tsx:403-412`, default false
  per `panel-visibility-context.tsx:31`), toggled by the navbar "Agent X"
  button (`navbar.tsx:446-453`).
- Media search is a Pexels-backed stock search. The UI is rendered inside the
  AI panel as a tool visual (`ai/ui/ai-panel.tsx:1079`;
  `features/media-search/components/MediaSearchPanel.tsx:57-143`), fed by
  `useMediaSearchStore.applyEvent` (`media-search-store.ts:195-229`) from the
  `media_search` tool (`ai/tools/media-search-tools/part_01.ts:76,188-195`).
  Native command `octavius_media_search` is the packaged path; the browser-dev
  fallback fetches `/api/media-search` (`part_01.ts:69-139`) which does **not
  exist** in this Next app.
- The browser agent hosts a real Chromium window (native host) with no React
  browser chrome; React only reports the surface rectangle
  (`browser-agent/browser-agent-window.tsx:26-40,333-384`). It is mounted at the
  editor root (`editor.tsx:461`) and hidden by default.

---

## 3. Feature inventory evidence table

Status vocabulary: fully-implemented-and-reachable · implemented-incompletely-integrated · implemented-unused · partial · placeholder-mock · duplicated · legacy · broken-inconsistent · unverified.

| # | Feature | Files:lines | Status | Limitations / evidence |
|---|---|---|---|---|
| 1 | App shell, providers, boot | `app/layout.tsx:34-62`, `editor.tsx:453-467`, `components/editor-loader.tsx:1-13` | fully-implemented-and-reachable | Two routes render the same editor; `/edit/[...id]` ignores its id (`app/edit/[...id]/page.tsx:8-11`). |
| 2 | Responsive layout switch | `editor.tsx:383-450`, `hooks/use-media-query.ts:28-38` | partial | Below 1024 px the layout has **no timeline, project panel or effect controls** (`editor.tsx:431-450`). |
| 3 | Resizable panels | `components/ui/resizable.tsx:9-23`, `layout/editor-areas.tsx:91-232` | fully-implemented-and-reachable | No size persistence (`workspace-storage.ts:3`; no `autoSaveId`). |
| 4 | Panel visibility + genie/floating expansion | `panel-visibility-context.tsx:66-241`, `layout/resizable-panel-wrapper.tsx:16-210` | fully-implemented-and-reachable | Reduced-motion fallback implemented (`panel-visibility-context.tsx:114-117`). |
| 5 | Workspace save/restore | `menu-adoption/useMenuAdoptions.tsx:327-360`, `workspace-storage.ts:36-62` | partial | Visibility only; panel split sizes not captured (`:3`). |
| 6 | Project/media panel (list/grid, folders, bins, sort, metadata, relink) | `panels/project-panel.tsx:754-1271` | fully-implemented-and-reachable | Inline `ContextMenu` implementation (`:96-158`); dead `dispatch` stub (`:56-58`); an orphaned comment block (`:773-778`). |
| 7 | Media import (native ingest, folders, assets) | `store/upload-store.ts:1251-1424`, `bridge/native-ingest.ts:45-110`, `bridge/native-media-client.ts` | fully-implemented-and-reachable (desktop shell) | Browser-only: throws (`native-ingest.ts:63-65`). Three separate file inputs drive it (`navbar.tsx:311-318`, `media-toolbar.tsx:252-260`, `project-panel.tsx:1092`). |
| 8 | Three-point media placement (gap-fit / exact, stream kinds) | `store/upload-store.ts:368-778,1104-1167` | fully-implemented-and-reachable | Unknown-duration media is refused rather than fabricated (`:386-395`). |
| 9 | Video + extracted-audio companion placement | `store/upload-store.ts:786-1087` | fully-implemented-and-reachable | Extraction is backgrounded; failures keep the video audible (`:839-852,931-951`). |
| 10 | Timeline core (tracks, clips, ruler, playhead, markers) | `timeline/timeline.tsx:690-770` | fully-implemented-and-reachable | `dragGhost` overlay dead (`:759`); drop errors not shown (`:133,725`). |
| 11 | Clip move drag | `timeline/timeline-drag-session.ts:160-524` | fully-implemented-and-reachable | Escape/blur cancel (`:491-515`); native batch mirror (`:119-158`). |
| 12 | Trim (normal + ripple + recovery) | `timeline/timeline-trim-handler.ts:21-98`, `engine/trim-logic.ts` (270) | fully-implemented-and-reachable | Gesture uses raw window mouse listeners, not pointer events (`:96-97`). |
| 13 | Split / razor | `timeline/timeline-clip-interactions.ts:138-145`, `editing-toolbar.tsx:182-189,337-344`, `engine/split-guard.ts` | fully-implemented-and-reachable | Two split entry points (razor click, C-at-playhead). |
| 14 | Ripple delete + preview | `engine/ripple-delete/*` (8 files, 1,582 lines), `timeline/timeline-ripple-actions.ts:104`, `timeline-overlays-layer.tsx:136-160` | fully-implemented-and-reachable | Planner is a substantial subsystem; only partially read. |
| 15 | Snapping | `engine/subsystems/snap-engine.ts` (381), `timeline/timeline-drag-session.ts:218-229`, `menu-adoption/timeline-snap.ts` | fully-implemented-and-reachable | Rust `octavius_snap_*` commands exist but are not called by the frontend (Appendix C). |
| 16 | Overwrite resolution on drop | `timeline/timeline-overwrite.ts` (239), `timeline-drag-session.ts:453-460` | fully-implemented-and-reachable | One `RESOLVE_OVERWRITE` command, TS+Rust reducers converge (comment `:453-457`). |
| 17 | Transition create/edit/resize | `panels/transition-panel.tsx:69-691`, `timeline/timeline.tsx:726-758`, `transitions/*` (4 files, 635) | fully-implemented-and-reachable | Header comment still says Keyframes is a placeholder (`transition-panel.tsx:6-9`) though it is implemented (`:589-598`). |
| 18 | Keyframes (store, panel, strip, curve editor) | `store/use-keyframe-store.ts` (875), `panels/keyframe-panel.tsx` (817), `panels/keyframe-editor-strip.tsx` (321), `curves/*` (12 files, 2,041) | fully-implemented-and-reachable | Dual store (module singleton + project mirror) with documented hydration (`use-keyframe-store.ts:12-18,185-193`). Only partially read. |
| 19 | Effect Controls inspector | `panels/effect-controls-panel.tsx:1-292`, `panels/effect-controls/*`, `layout/sidebar-panels.tsx:70-72` | fully-implemented-and-reachable | Inner empty state unreachable (`effect-controls-inner.tsx:103-110` vs `sidebar-panels.tsx:71`). |
| 20 | Effects browser + apply | `panels/effects-tab/part_01.tsx`, `part_02.tsx:85-375` | fully-implemented-and-reachable | "stub"/"analysis" effects are rendered disabled ("coming soon") (`part_02.tsx:274-295,315-358`). |
| 21 | Colour / Lumetri panel | `panels/components/lumetri-color-panel.tsx:36-323`, `panels/components/lumetri-color/*` (10 files), `panels/components/color-controls/*` (4 parts, 1,136) | fully-implemented-and-reachable | Mounted as a custom effect panel (`effect-controls/custom-effect-panels.tsx:4,37`). |
| 22 | Colour picker component | `components/color-picker/*` (31 files) | fully-implemented-and-reachable | Appears adapted from `react-gcolor-picker` (comment `index.tsx:72`); no attribution header found in sampled files (open question). |
| 23 | Audio Lab panel | `panels/audio-lab/*` (8 files), `bridge/native-audio-lab-client.ts` (115) | fully-implemented-and-reachable | Opened from timeline context menu via `octavius:open-audio-lab` (`timeline-context-menu-manager.tsx:309`, `AudioLabWrapper.tsx:99`). Native-only processing. |
| 24 | Audio FX graph | `panels/components/audio-effect-graph.tsx` (1,582), `panels/audio-graph-panel.tsx` (148), `panels/audio-graph-mount.tsx:5-12` | fully-implemented-and-reachable | Always mounted at editor root (`editor.tsx:459`). |
| 25 | Audio session health HUD | `panels/session-health-notice.tsx:1-117`, `panels/audio-health-banner.tsx` | fully-implemented-and-reachable | Polls every 750 ms (`:32`). |
| 26 | Captions: add caption clip | `media-toolbar.tsx:196-244`, `engine/commands` | fully-implemented-and-reachable | Duplicates the text-track search logic (`:205-228`). |
| 27 | Captions: generate (native model) | `timeline/header.tsx:23-39` (imports), `bridge/native-captions-client.ts` (151), `captions/*` (8 files, 1,061), `panels/caption-preview.tsx` (795) | fully-implemented-and-reachable (desktop) | Requires a model profile (`captions/model-setup-dialog.tsx:207`). |
| 28 | Captions: import SRT/VTT | `captions/caption-file-import.ts` (119), `captions/caption-import-adapter.ts` (99), `timeline/caption-import-dialog.tsx` (75), `hooks/use-caption-import.ts` (94) | fully-implemented-and-reachable | Fixtures exist (`tests/fixtures/acceptance.srt`, `.vtt`). |
| 29 | Subtitle edit panel | `panels/subtitle-panel.tsx:19-127`, `panels/subtitle-edit-panel.tsx` (537), `control-item/common/caption-words*.tsx` | fully-implemented-and-reachable | Tab in right sidebar (`sidebar-panels.tsx:66-78`). |
| 30 | Source Monitor | `panels/source-monitor/*` (7 files), `bridge/native-source` via `source-monitor-actions.ts` | fully-implemented-and-reachable (desktop) | Polls `octavius_source_status` while playing (`source-monitor-store.ts:100-120`); native source commands only. |
| 31 | Program Monitor / preview | `scene/*`, `player/webgpu-preview-canvas.tsx`, `player/preview-context.ts`, `player/preview-blit-renderers.ts` | fully-implemented-and-reachable | WebGPU→WebGL2 fallback (`webgpu-preview-canvas.tsx:27-29`). |
| 32 | Preview transport | `scene/preview-transport.tsx:74-374` | fully-implemented-and-reachable | `gridMode`/`onCycleGrid` props are ignored (`:74-81` vs `scene.tsx:208-213`). |
| 33 | Native preview surface (HWND) | `player/native-preview-surface-host.ts:1-190`, `scene/native-preview-surface.tsx` (407) | implemented-incompletely-integrated | Experimental, gated by env var `OCTAVIUS_NATIVE_PREVIEW_SURFACE` (`:4-14`). |
| 33b | Historical preview | `history/historical-preview.ts:26`, `preview-mode.ts:1-30`, `history/historical-preview-banner.tsx` | broken-inconsistent | `HISTORICAL_PREVIEW_AVAILABLE = true` but the VCS client is disabled (§4.3), so version preview cannot fetch a version. |
| 34 | Video scopes | `panels/video-scopes-panel/*` (2 files, 471), `panels/video-scopes/compute-scopes.ts` (246), `render-scopes.ts` (336) | fully-implemented-and-reachable | Computed in TS/GPU; the native `octavius_compute_scopes` command is unused (Appendix C). |
| 35 | Rotoscope / subject masks | `panels/rotoscope/rotoscope-panel.tsx` (757), `rotoscope/*` (23 files, 3,422, MediaPipe worker + native matte staging) | fully-implemented-and-reachable | Partially verified. Opens via menu (`menu-bar.tsx` Rotoscope Subject / Window menu). |
| 36 | Mask editing overlay | `player/mask-overlay.tsx` (1,117), `player/mask-overlay-host.tsx`, `control-item/common/mask-*.tsx` | fully-implemented-and-reachable | Withheld when the native surface is active (`scene.tsx:94-98,166-180`). |
| 37 | Crop modal | `crop-modal/crop-modal.tsx` (174), `crop-modal/element-crop.tsx` (359) | fully-implemented-and-reachable | Mounted twice (editor and preview) (`editor.tsx:419,441`; `editor-areas.tsx:136,248`). |
| 38 | Guides & composition overlays | `scene/guides/*` (8 files, 1,600) | fully-implemented-and-reachable | Withheld when native surface is active (`scene.tsx:191`). |
| 39 | AI Panel (Agent X) | `ai/ui/*` (11 files), `ai-panel.tsx` (1,091), `ai-input.tsx` (600), `ai-settings-dialog.tsx` (812) | fully-implemented-and-reachable | Hidden by default (`panel-visibility-context.tsx:31`). |
| 40 | AI tools + gateway | `ai/tools/*` (50 files), `ai/gateway/*`, `bridge/native-...` via `octavius_ai_*` | fully-implemented-and-reachable (desktop) | Native provider required. |
| 41 | Media search (Pexels) | `features/media-search/*` (5 files), `ai/tools/media-search-tools/*`, `lib/media-search/*` | fully-implemented-and-reachable (desktop) | Pexels only; API key in memory (`media-sources-store.ts:6,22-23`); web fallback `/api/media-search` route missing. |
| 42 | Browser agent (embedded Chromium) | `features/browser-agent/*` (15 files), `browser-agent-client.ts` (1,172) | fully-implemented-and-reachable (desktop) | No React browser chrome by design (`browser-agent-window.tsx:25-40`); hidden by default; 1 s native-window poll (`:264-292`). |
| 43 | Export workspace page | `app/export/page.tsx:19-37`, `export-workspace/*` (17 files), `use-export-workspace.ts:86-380` | fully-implemented-and-reachable (desktop) | Browser: "Export requires the native desktop shell" (`:276-279`). |
| 44 | Quick export from navbar | `navbar.tsx:248-257,480-548`, `render/tauri-export-adapter.ts:102-212` | fully-implemented-and-reachable (desktop) | Two export transports coexist: Tauri IPC and legacy WebSocket (`tauri-export-adapter.ts:42-57`); default is `tauri-ipc` in shell, `legacy-ws` in browser. |
| 45 | Native export setup modal | `native-export-setup-modal.tsx:1-271`, `native-export/config.ts:1-30` | partial | Shows "Coming Soon" when installers are unavailable (`:212`; `config.ts:6`). |
| 46 | Connector export (Premiere/Resolve) | `interchange/adapter.ts:1-221`, `interchange/runtime-client.ts` (315), `connector-export-modal.tsx` (139) | fully-implemented-and-reachable | Uses the linked `@octavius/connector` package (`adapter.ts:17-20`). |
| 47 | Project management: Save/Open/Save As/Save a Copy | `navbar.tsx:147-233`, `menu-adoption/useMenuAdoptions.tsx:133-143`, `bridge/native-persistence-client.ts:190-229` | fully-implemented-and-reachable (desktop) | Browser shows explicit "unavailable outside the desktop app" notices (`navbar.tsx:151,179,200`). |
| 48 | Project management: New Project | `menu-adoption/catalog.ts:47-60`, `adoption-dialogs.tsx:46-60`, `dialogs.tsx:51-81` | partial | Clears timeline + sets canvas/fps/name locally (`adoption-dialogs.tsx:53-57`); `nativePersistenceClient.newProject` has **no caller** (`native-persistence-client.ts:214-219`), so the native project identity/file is not reset. |
| 49 | Project name editing | `navbar.tsx:324-327`, `project-name-action.ts:12`, `project-name-label.tsx` | fully-implemented-and-reachable | — |
| 50 | Autosave + recovery notices | `editor.tsx:237-337`, `layout/editor-storage.ts:85-120`, `editor-notice.tsx` | fully-implemented-and-reachable | localStorage is the only cross-launch persistence (`editor-storage.ts:9-13`). |
| 51 | Undo/redo | `navbar.tsx:131-137`, `bridge/native-history-actions.ts` (70), `bridge/native-history-state.ts` (69), `engine-hooks.ts:335-399` | fully-implemented-and-reachable | Native owns history in shell; TS stack capped (`store.ts:85-88,394-395`). |
| 52 | Clipboard copy/cut/paste | `timeline/clip-clipboard.ts` (22), `timeline.tsx:201-301` | fully-implemented-and-reachable | TS buffer is a mirror; native clipboard is authoritative in shell (`native-content-driver.ts:233-248`). |
| 53 | VCS / History workspace / Save Version | `history/*` (9 files, 2,645), `bridge/native-vcs-client.ts` (455), `navbar.tsx:81-123,380-442` | broken-inconsistent | `VCS_ENABLED = false` (`native-vcs-client.ts:29`) makes every VCS call a no-op; dialogs then report "unavailable outside the desktop app" even in the desktop app (`save-version-dialog.tsx:81-83`). |
| 54 | Crash recovery dialog | `history/recovery-dialog.tsx` (227), `bridge/native-vcs-client.ts` | broken-inconsistent | Recovery commands go through the disabled VCS client. |
| 55 | Sequence settings | `settings/sequence-settings-dialog.tsx` (297), `settings/sequence-settings-model.ts` (189) | fully-implemented-and-reachable | Single root sequence only (`project-settings-dialog.tsx:272`). |
| 56 | Project settings | `settings/project-settings-dialog.tsx` (279) | fully-implemented-and-reachable | One root sequence. |
| 57 | Preferences | `settings/preferences-dialog.tsx` (356), `settings/app-preferences.ts` (164) | partial | 5 of 10 categories are explicit "not implemented in this build" placeholders (`preferences-dialog.tsx:82-88`). |
| 58 | Keyboard shortcuts | `hooks/use-shortcuts.ts` (235), `hooks/shortcut-bindings.ts` (133), `layout/keyboard-shortcuts-dialog.tsx` (211) | partial | Registry holds only 12 `useShortcut` sites; 29 global `keydown` listeners + 34 JSX `onKeyDown` handlers bypass it (grep counts). The dialog therefore lists a fraction of the real map (`keyboard-shortcuts-dialog.tsx:5-9,106`). |
| 59 | Tool palette & tool keys (V A B C P R H T, Delete) | `editing-toolbar.tsx:64-146,312-380`, `toolbox/StaggeredMenu.tsx` (909) | fully-implemented-and-reachable | Keys are an ad-hoc window listener (`:371`), not the shortcut registry. |
| 60 | Context menus | `project-panel.tsx:96-158`, `timeline/context-menu.tsx:18-109`, `timeline/clip-context-menu.tsx:104-349`, `panels/components/effect-context-menu.tsx:25-141` | duplicated | Four independent implementations (two generic, two specialised); Radix `dropdown-menu` is also available in `components/ui`. |
| 61 | Drag and drop | HTML5 (`timeline.tsx:703-714`, `media-drop-contract.ts`), pointer (`drag/pointer-media-drag.ts` 285), `react-draggable` (`rotoscope-panel.tsx:9`, `text-preset-picker.tsx:8`, `font-family-picker.tsx:5`, `audio-graph-panel.tsx:4`) | duplicated | Three drag mechanisms coexist. |
| 62 | Text clip creation | `editing-toolbar.tsx:210-283`, `media-toolbar.tsx:143-194`, `menu-adoption/actions.ts` (`addTextClipCommands`), `ai/tools/text-tools.ts:49` | duplicated | Same "find best text track" algorithm repeated in at least the two toolbars. |
| 63 | Time stretch | `audio/time-stretch/apply.ts:64-109` | partial | Pitch-preserving (WSOLA) path throws "not yet supported natively" (`:98-108`). |
| 64 | Voice-over / AI voice / SFX menu items | `menu-item/voice-over-add.ts` (58), `ai-voice-add.ts:82-120`, `sfx-add.ts:30-93` | partial | Voice generation backend routes do not exist (`ai-voice-add.ts:8-11`; `voice-over-add.ts:10`); failures are honest. |
| 65 | Loading / error / empty states | `components/loading-screen.tsx:5-25`, `scene/empty.tsx:12-108`, `editor-notice.tsx` (140), `panels/session-health-notice.tsx`, `panels/audio-health-banner.tsx`, `panels/effect-controls-inner.tsx:103-110` | partially consistent | Many panels define their own empty states; two Effect Controls empty states, one unreachable (`sidebar-panels.tsx:19-41,71` vs `effect-controls-inner.tsx:103-110`). |
| 66 | Accessibility | 304 `aria-*` attributes across 91 of 314 TSX files (grep count) | partial | Custom modal overlays lack dialog roles/focus traps (e.g. `history/save-version-dialog.tsx:93`, `layout/keyboard-shortcuts-dialog.tsx:109-115`); no dedicated a11y test found. |
| 67 | Fonts | `data/fonts/*`, `utils/fonts.ts` (101), `store/use-font-library.ts`, `editor.tsx:343-361` | fully-implemented-and-reachable | ~30 `@fontsource` families in `package.json`. |
| 68 | Performance telemetry (store, preview, stage 5) | `bridge/stage5-telemetry.ts` (179), `render/perf-probe.ts` (205), `bridge/preview-perf-transport.ts` (412), `utils/debug-logger.ts` (315) | fully-implemented-and-reachable | Probe-gated; debug logging is a subsystem of its own. |

---

## 4. Runtime reachability

### 4.1 Shell vs plain browser

The same Next.js bundle runs in two environments, with very different reachability.

| Capability | Tauri shell | Plain browser | Evidence |
|---|---|---|---|
| Render editor, timeline, panels | yes | yes | `editor.tsx` mounts regardless |
| Import media | yes (native path) | **no** — ingest throws | `upload-store.ts:1287-1298`; `native-ingest.ts:60-66` |
| Add media to timeline | yes | only if a row already exists with a playable URL | `upload-store.ts:404-427` |
| Save / Open / Save As | yes | **no** (explicit notice) | `navbar.tsx:151,179,200` |
| Undo/redo | yes (Rust authority) | yes (TS store) | `native-authority.ts:21-23`, `store.ts:604-653` |
| Export | yes (native) | **no** by default; legacy WS runtime probe `ws://127.0.0.1:9876` | `use-native-runtime.ts:167-189`; `use-export-workspace.ts:276-279` |
| Preview frames | yes (Rust frame stream) | WebView canvas path only (no Rust) | `webgpu-preview-canvas.tsx:1-48` |
| AI agent | yes (`octavius_ai_*`) | **no** (commands return null) | `gateway-client/part_01.ts` invoke sites |
| Browser agent | yes (native Chromium) | **no** | `browser-agent-client.ts` invoke sites; `native-event-bridge.ts` |
| VCS / versions | **no** (kill switch) | no | `native-vcs-client.ts:29` |
| Autosave to localStorage | yes | yes | `editor-storage.ts:85-120` |

Conclusion: in a plain browser the editor is a **degraded shell** with no media
import, no save/open, no export and no AI; the code itself documents this as a
"degraded fallback, not a product mode" (`native-authority.ts:12-15`).

### 4.2 Panel reachability

Defaults (`panel-visibility-context.tsx:21-32`): Project, Effect Controls,
Preview, Source Monitor, Keyframe Panel, Timeline visible; Video Scopes,
Rotoscope, Audio Lab, AI Chat hidden. Hidden ones are reachable via the Window
menu (`menu-bar.tsx:593-605`), navbar Agent X button (`navbar.tsx:446-453`) or
timeline context menu (`timeline-context-menu-manager.tsx:309`). On screens
<1024 px, only Scene + Media toolbar render (`editor.tsx:431-450`).

### 4.3 Version control kill switch

`bridge/native-vcs-client.ts:23-39`:

```
* Development-mode kill-switch ... Mirrors `VCS_ENABLED` in the native shell.
const VCS_ENABLED = false;              // :29
function invokeVcs(...) { if (!VCS_ENABLED) return null; ... }  // :32-39
```

Every consumer treats `null` as "unavailable": `navbar.tsx:81-88` (state stays
null → VCS badge hidden), `save-version-dialog.tsx:66-83` (reports unavailable),
`history-workspace-modal.tsx:216-332` (restore/rollback/cherry-pick/milestone/
branch all report unavailable). `HISTORICAL_PREVIEW_AVAILABLE = true`
(`history/historical-preview.ts:26`) makes the Preview button enabled
(`history-workspace-modal.tsx:890`), but the preview commands also go through
the disabled client. This is an intentional-looking kill switch whose UI
consequences are misleading messages, not a clean disabled state.

### 4.4 Export reachability

Two export surfaces: the `/export` workspace and the navbar quick export. Both
are native-only. The `/export` page also reads `octavius://playback-tick` for
its preview scrubber (`use-export-workspace.ts:166-169`) and renders preview
frames via `octavius_render_frame` (`export-client.ts:198-219`).

---

## 5. Defects, stubs and dead code

Severity is my judgement (High/Medium/Low). Classification uses the mission vocabulary.

| ID | Severity | Defect | Classification | Evidence |
|---|---|---|---|---|
| D-01 | High | VCS kill switch disables History/Save Version/recovery while the UI still offers them and reports a misleading "unavailable outside the desktop app". | broken-inconsistent | `bridge/native-vcs-client.ts:29`; `save-version-dialog.tsx:81-83`; `navbar.tsx:81-88` |
| D-02 | High | In a plain browser, media import is impossible (native-only ingest). The web shell renders a full editor whose primary action fails. | broken-inconsistent (by design, documented) | `store/upload-store.ts:1287-1298`; `bridge/native-ingest.ts:60-66`; `bridge/native-authority.ts:12-15` |
| D-03 | High | Below 1024 px the layout drops the timeline, project panel and effect controls entirely. | partial (responsive) | `editor.tsx:431-450` |
| D-04 | High | 378 frontend test files exist, but no CI workflow runs them (only `pnpm typecheck`). | legacy/unverified test evidence | `.github/workflows/engine-workspace-gate.yml:89-107`; `package.json` `test` script |
| D-05 | Medium | `octavius_new_project` is implemented in the client but never called; File > New clears the timeline without resetting the native project identity. | implemented-unused | `bridge/native-persistence-client.ts:214-219`; `menu-adoption/adoption-dialogs.tsx:46-60` |
| D-06 | Medium | Two parallel `useEngineSelector`/`useEngineSelection`/`useEngineZoom`/`useEngineHistory` implementations; the barrel exports the provider ones, but deep importers of `engine-hooks` get whole-project subscriptions. | duplicated | `engine/engine-hooks.ts:45-48,62-65,83-86,110-122` vs `engine/engine-provider.tsx:88-155,188-206,233-244`; barrel `engine/index.ts:45-59,62-88` |
| D-07 | Medium | Shortcut surface is split: 12 registered shortcuts vs 29 ad-hoc global `keydown` listeners and 34 JSX `onKeyDown` handlers. The Keyboard Shortcuts dialog under-reports the real bindings and most are not rebindable. | broken-inconsistent | `hooks/use-shortcuts.ts:46-49`; `editing-toolbar.tsx:312-380`; `navbar.tsx:110-116`; grep counts |
| D-08 | Medium | Four context-menu implementations with different behaviour (portal, clamping, keyboard handling). | duplicated | `project-panel.tsx:96-158`; `timeline/context-menu.tsx:18-109`; `clip-context-menu.tsx:104`; `effect-context-menu.tsx:25` |
| D-09 | Medium | Panel split sizes are never persisted; saved workspaces capture visibility only. | partial | `menu-adoption/workspace-storage.ts:3,15`; no `autoSaveId` in `src` |
| D-10 | Medium | `/edit/[...id]` reads the route id and discards it. | broken-inconsistent | `app/edit/[...id]/page.tsx:8-11` |
| D-11 | Medium | `HISTORICAL_PREVIEW_AVAILABLE = true` while the VCS client that powers it is disabled. | broken-inconsistent | `history/historical-preview.ts:26`; `native-vcs-client.ts:29` |
| D-12 | Medium | Pitch-preserving time stretch is unimplemented and throws at runtime. | partial | `audio/time-stretch/apply.ts:98-108` |
| D-13 | Medium | 5 of 10 Preferences categories are non-functional placeholders (Audio devices, Media, Memory, Graphics, Labels). | placeholder | `settings/preferences-dialog.tsx:82-88` |
| D-14 | Medium | Two export transports (Tauri IPC and legacy WebSocket runtime) coexist behind a localStorage flag; the legacy runtime path depends on a separate process on port 9876. | legacy | `render/tauri-export-adapter.ts:42-57`; `hooks/use-native-runtime.ts:37-49,167-189` |
| D-15 | Medium | Three drag mechanisms (HTML5 DnD, pointer session, `react-draggable`) and duplicated text-creation logic. | duplicated | `timeline.tsx:625-714`; `drag/pointer-media-drag.ts`; `react-draggable` imports; `editing-toolbar.tsx:210-283` vs `media-toolbar.tsx:143-194` |
| D-16 | Low | `preview-transport.tsx` accepts `gridMode`/`onCycleGrid` but never uses them; grid cycling is therefore not wired from the monitor chrome. | implemented-unused | `preview-transport.tsx:74-81`; `scene.tsx:208-213` |
| D-17 | Low | Drop-ghost overlay permanently invisible. | implemented-unused | `timeline.tsx:759`; `timeline-overlays-layer.tsx:119-134` |
| D-18 | Low | Dead states/callbacks: `videoThumbnails` + `extractVideoThumbnail`; `desiredSize`; `handleCreateProject`; `isMediumScreen`/`isSmallScreen` in Navbar; `ResizeVideo`/`ResizeOption`; console-only `dispatch`. | implemented-unused | `media-toolbar.tsx:113-131`; `scene/empty.tsx:15,29`; `navbar.tsx:66-67,298,596-648`; `project-panel.tsx:56-58` |
| D-19 | Low | Stale comments/config: transition panel says Keyframes is a placeholder; layout comment says bottom row 29/71 while code is 31/69; `tsconfig.json:42-43` excludes `tests/audio/browser/**` and `playwright.audio.config.ts`, neither of which exists; `panels-parity.test.ts:10` references a non-existent `source-panel-removed-contract.test.ts`. | legacy | `transition-panel.tsx:6-9`; `editor-areas.tsx:29` vs `:185,201`; `tsconfig.json:42-43`; `tests/panels-parity.test.ts:10` |
| D-20 | Low | No `role`/`aria-modal`/focus trap on custom overlays. | partial (a11y) | `history/save-version-dialog.tsx:93`; `layout/keyboard-shortcuts-dialog.tsx:109-115` |
| D-21 | Low | `reactStrictMode: false`. | legacy | `next.config.ts:4` |
| D-22 | Low | Effect Controls' own empty state is unreachable because its only mount guards on selection. | implemented-unused | `effect-controls-inner.tsx:103-110`; `sidebar-panels.tsx:71` |
| D-23 | Low | Three separate file inputs trigger the same import flow. | duplicated | `navbar.tsx:311-318`; `media-toolbar.tsx:252-260`; `project-panel.tsx:1092` |

Additional stub/unimplemented inventory (explicit, not inferred):

- `native-export-setup-modal.tsx:212` "Coming Soon" when native export installers are unavailable; `native-export/config.ts:6` documents the phase.
- `project-settings-dialog.tsx:272`: additional independent sequences are not implemented.
- `menu-bar.tsx:343` "Get Media File Properties" disabled in the base menu (replaced by the adoption row `catalog.ts:82-95`).
- `menu-item/ai-voice-add.ts:8-11`, `voice-over-add.ts:10`: generation backend routes do not exist.
- `effects-tab/part_02.tsx:274-295,315`: effects with `stub`/`analysis` status are disabled with "coming soon"/"analysis only".
- `menu-adoption/actions.ts:64-67`: Lift intentionally not implemented (no menu row).

---

## 6. Test evidence

- **378 test files, 60,306 lines** in `apps/editor-ui/tests` (measured). Runner:
  `node --import tsx --test tests/*.test.ts` (`package.json`).
- 137 of 378 test files read source text from disk (`node:fs`) — contract/source
  scans; 315 import `src` modules (some do both).
- Broad areas covered by file names: native IPC contracts (`native-*.test.ts`,
  ~50 files), timeline/clip semantics (`clip-time`, `ripple-delete`,
  `timeline-*`, `trim`, `snap-engine-hysteresis`), preview/playback
  (`native-preview-*`, `preview-*`, `webgpu-preview-contract`), keyframes
  (`keyframe-*`, 12 files), captions (8), audio (20+), export (5), browser agent
  (20+), AI agent/tools (30+), history/VCS (6), layout/panels
  (`editor-layout-contract`, `panels-parity`), shortcuts
  (`shortcut-bindings`, `shortcut-disabled-deps`, `surface-shortcut-guard`),
  storage (`editor-storage-*`).
- **What I actually ran:** two static contract test files
  (`tests/editor-layout-contract.test.ts`, `tests/shortcut-bindings.test.ts`):
  12 tests, 12 passed, 0 failed (~0.44 s). No other test was executed; I cannot
  claim the suite is green.
- **CI gap:** none of the four workflows runs this suite
  (`.github/workflows/engine-workspace-gate.yml:89-107` runs only
  `pnpm typecheck`; `windows-release-gate.yml` builds). Test evidence therefore
  exists as sources, not as continuously verified behaviour.
- TypeScript is `strict: true` (`tsconfig.json:12`) and Next build errors are
  not ignored (`next.config.ts:5-7`).

---

## 7. Open questions

1. **Web build intent.** Is the plain-browser editor a supported deployment, or
   only the dev server? The code calls it a "degraded fallback, not a product
   mode" (`native-authority.ts:12-15`), and media import/save/export cannot work
   there.
2. **VCS re-enable.** `VCS_ENABLED = false` is labelled "development-mode
   kill-switch" (`native-vcs-client.ts:23-29`). When will it be true, and should
   the UI hide version features until then instead of showing "unavailable
   outside the desktop app"?
3. **Rust-only commands.** Are the 59 registered-but-unreferenced commands
   (Appendix C) called from Rust internals, other binaries, or nowhere? This
   inspection only scanned `apps/editor-ui/src`.
4. **Color-picker provenance.** The component resembles `react-gcolor-picker`
   (`components/color-picker/index.tsx:72`). No attribution header was found in
   the sampled files; is the licence recorded elsewhere?
5. **Panel-size persistence.** Is losing split sizes on reload intended?
6. **Native preview surface.** Is the `OCTAVIUS_NATIVE_PREVIEW_SURFACE` HWND
   experiment intended to ship, or is it a research branch?
7. **`/edit/[...id]`.** Was the route meant to open a project/scene by id? It
   currently discards the parameter.
8. **`reactStrictMode: false`.** Was it disabled to mask double-invoke bugs?
9. **`octavius_new_project`.** Should File > New reset the native project
   identity (currently it only clears content)?
10. **`use-engine-hooks` duplicates.** Are deep imports of `engine-hooks`
    `useEngineSelector`/`useEngineZoom`/`useEngineSelection` audited for the
    whole-project subscription cost?

---

## Appendix A — IPC command reference index

215 distinct `octavius_*` command names appear as string literals in
`apps/editor-ui/src`. Columns: command | first literal call site | distinct
call-site count. (One command can appear in several files; this is the complete
unique-name set from the literal scan, not a runtime trace.)

| Command | First call site | Sites |
|---|---|---:|
| `octavius_ai_activate_provider` | features\editor\ai\gateway\gateway-client\part_01.ts:327 | 1 |
| `octavius_ai_cancel` | features\editor\ai\gateway\gateway-client\part_02.ts:182 | 1 |
| `octavius_ai_clear` | features\editor\ai\gateway\gateway-client\part_01.ts:337 | 1 |
| `octavius_ai_configure` | features\editor\ai\gateway\gateway-client\part_01.ts:309 | 1 |
| `octavius_ai_discover` | features\editor\ai\gateway\gateway-client\part_02.ts:192 | 1 |
| `octavius_ai_generate` | features\editor\ai\gateway\gateway-client\part_01.ts:359 | 1 |
| `octavius_ai_status` | features\editor\ai\gateway\gateway-client\part_01.ts:295 | 1 |
| `octavius_ai_stream` | features\editor\ai\gateway\gateway-client\part_02.ts:147 | 1 |
| `octavius_ai_stream_probe` | features\editor\ai\gateway\gateway-client\part_02.ts:222 | 1 |
| `octavius_ai_test` | features\editor\ai\gateway\gateway-client\part_02.ts:203 | 1 |
| `octavius_ai_trace` | features\editor\ai\runtime\ai-trace.ts:68 | 1 |
| `octavius_ai_trace_path` | features\editor\ai\runtime\ai-trace.ts:97 | 1 |
| `octavius_assets_init` | features\editor\bridge\native-media-client.ts:187 | 1 |
| `octavius_audio_analyze` | features\editor\ai\capability-map\categories\media-effects\audio-and-masks.ts:198 | 2 |
| `octavius_audio_diagnose` | features\editor\bridge\native-readback-client.ts:178 | 1 |
| `octavius_audio_effect_curve` | features\editor\bridge\native-audio-transport.ts:502 | 1 |
| `octavius_audio_lab_apply` | features\editor\bridge\native-audio-lab-client.ts:110 | 1 |
| `octavius_audio_lab_process` | features\editor\bridge\native-audio-lab-client.ts:99 | 1 |
| `octavius_audio_session_clip_preview` | features\editor\bridge\native-audio-transport.ts:518 | 1 |
| `octavius_audio_session_create` | features\editor\bridge\native-audio-transport.ts:330 | 1 |
| `octavius_audio_session_dispose` | features\editor\bridge\native-audio-transport.ts:526 | 1 |
| `octavius_audio_session_is_active` | features\editor\bridge\native-audio-transport.ts:349 | 1 |
| `octavius_audio_session_is_playing` | features\editor\bridge\native-audio-transport.ts:352 | 1 |
| `octavius_audio_session_pause` | features\editor\bridge\native-audio-transport.ts:339 | 1 |
| `octavius_audio_session_play` | features\editor\bridge\native-audio-transport.ts:337 | 1 |
| `octavius_audio_session_playhead` | features\editor\bridge\native-audio-transport.ts:346 | 1 |
| `octavius_audio_session_prep_stats` | features\editor\bridge\native-audio-transport.ts:498 | 1 |
| `octavius_audio_session_seek` | features\editor\bridge\native-audio-transport.ts:343 | 1 |
| `octavius_audio_session_set_clip_keyframes` | features\editor\bridge\native-audio-transport.ts:389 | 1 |
| `octavius_audio_session_set_clip_pan` | features\editor\bridge\native-audio-transport.ts:397 | 1 |
| `octavius_audio_session_set_clip_range_effects` | features\editor\bridge\native-audio-transport.ts:452 | 1 |
| `octavius_audio_session_set_clip_volume` | features\editor\bridge\native-audio-transport.ts:372 | 1 |
| `octavius_audio_session_set_effect_param` | features\editor\bridge\native-audio-transport.ts:362 | 1 |
| `octavius_audio_session_set_track_effect_param` | features\editor\bridge\native-audio-transport.ts:406 | 1 |
| `octavius_audio_session_set_volume` | features\editor\bridge\native-audio-transport.ts:380 | 1 |
| `octavius_audio_session_stats` | features\editor\ai\capability-map\categories\media-effects\audio-and-masks.ts:214 | 3 |
| `octavius_audio_session_tap` | features\editor\bridge\native-audio-transport.ts:476 | 1 |
| `octavius_audio_session_track_tap` | features\editor\bridge\native-audio-transport.ts:430 | 1 |
| `octavius_audio_waveform_bytes` | features\editor\bridge\native-waveform-client.ts:102 | 1 |
| `octavius_audio_waveform_peaks` | features\editor\bridge\native-waveform-client.ts:110 | 1 |
| `octavius_batch_begin` | features\editor\bridge\native-content-driver.ts:593 | 2 |
| `octavius_batch_cancel` | features\editor\bridge\native-content-driver.ts:625 | 2 |
| `octavius_batch_end` | features\editor\bridge\native-content-driver.ts:614 | 2 |
| `octavius_browser_act` | features\browser-agent\browser-agent-client.ts:786 | 12 |
| `octavius_browser_add_to_timeline` | features\browser-agent\browser-agent-client.ts:1005 | 2 |
| `octavius_browser_authorize` | features\browser-agent\browser-agent-client.ts:984 | 2 |
| `octavius_browser_clear_session` | features\browser-agent\browser-agent-client.ts:567 | 1 |
| `octavius_browser_close` | features\browser-agent\browser-agent-client.ts:565 | 2 |
| `octavius_browser_command` | features\browser-agent\browser-agent-client.ts:455 | 17 |
| `octavius_browser_diag_events` | features\browser-agent\browser-diagnostics.ts:67 | 1 |
| `octavius_browser_diag_snapshot` | features\browser-agent\browser-diagnostics.ts:53 | 1 |
| `octavius_browser_host_destroy` | features\browser-agent\browser-agent-client.ts:1196 | 1 |
| `octavius_browser_host_ensure` | features\browser-agent\browser-agent-client.ts:1064 | 1 |
| `octavius_browser_host_geometry_proof` | features\browser-agent\browser-agent-client.ts:1138 | 1 |
| `octavius_browser_host_runtime_version` | features\browser-agent\browser-agent-client.ts:1181 | 2 |
| `octavius_browser_host_session_info` | features\browser-agent\browser-agent-client.ts:1146 | 1 |
| `octavius_browser_host_set_bounds` | features\browser-agent\browser-agent-client.ts:1080 | 1 |
| `octavius_browser_host_set_surface` | features\browser-agent\browser-agent-client.ts:1107 | 1 |
| `octavius_browser_host_set_visible` | features\browser-agent\browser-agent-client.ts:1114 | 1 |
| `octavius_browser_host_window_state` | features\browser-agent\browser-agent-client.ts:1168 | 1 |
| `octavius_browser_import_download` | features\browser-agent\browser-agent-client.ts:992 | 2 |
| `octavius_browser_list_sessions` | features\browser-agent\browser-agent-client.ts:571 | 1 |
| `octavius_browser_open` | features\browser-agent\browser-agent-client.ts:560 | 2 |
| `octavius_browser_perceive` | features\browser-agent\browser-agent-client.ts:754 | 1 |
| `octavius_browser_research_acquire` | features\browser-agent\browser-agent-client.ts:728 | 3 |
| `octavius_browser_research_discover` | features\browser-agent\browser-agent-client.ts:648 | 2 |
| `octavius_browser_research_expand` | features\browser-agent\browser-agent-client.ts:634 | 2 |
| `octavius_browser_research_fulfill` | features\browser-agent\browser-agent-client.ts:704 | 2 |
| `octavius_browser_research_resume` | features\browser-agent\browser-agent-client.ts:687 | 2 |
| `octavius_browser_research_start` | features\browser-agent\browser-agent-client.ts:623 | 2 |
| `octavius_browser_research_status` | features\browser-agent\browser-agent-client.ts:656 | 2 |
| `octavius_browser_research_takeover` | features\browser-agent\browser-agent-client.ts:669 | 2 |
| `octavius_browser_status` | features\browser-agent\browser-agent-client.ts:555 | 1 |
| `octavius_browser_stop` | features\browser-agent\browser-agent-client.ts:577 | 2 |
| `octavius_browser_window_front` | features\browser-agent\browser-agent-client.ts:601 | 1 |
| `octavius_browser_window_minimize` | features\browser-agent\browser-agent-client.ts:598 | 1 |
| `octavius_cancel_import` | features\editor\bridge\native-media-client.ts:173 | 1 |
| `octavius_captions_cancel_download` | features\editor\bridge\native-captions-client.ts:118 | 1 |
| `octavius_captions_cancel_generate` | features\editor\bridge\native-captions-client.ts:154 | 1 |
| `octavius_captions_download` | features\editor\bridge\native-captions-client.ts:111 | 1 |
| `octavius_captions_generate` | features\editor\bridge\native-captions-client.ts:141 | 1 |
| `octavius_captions_import` | features\editor\bridge\native-captions-client.ts:127 | 1 |
| `octavius_captions_probe` | features\editor\bridge\native-captions-client.ts:99 | 1 |
| `octavius_captions_status` | features\editor\bridge\native-captions-client.ts:103 | 1 |
| `octavius_clipboard_copy` | features\editor\bridge\native-content-driver.ts:657 | 1 |
| `octavius_clipboard_paste` | features\editor\bridge\native-content-driver.ts:661 | 1 |
| `octavius_clipping_cancel` | features\editor\bridge\native-clipping-client.ts:156 | 1 |
| `octavius_clipping_delete` | features\editor\bridge\native-clipping-client.ts:174 | 1 |
| `octavius_clipping_import` | features\editor\bridge\native-clipping-client.ts:183 | 2 |
| `octavius_clipping_results` | features\editor\bridge\native-clipping-client.ts:168 | 2 |
| `octavius_clipping_start` | features\editor\bridge\native-clipping-client.ts:147 | 2 |
| `octavius_clipping_status` | features\editor\bridge\native-clipping-client.ts:161 | 2 |
| `octavius_clock_anchor` | features\editor\bridge\stage5-telemetry.ts:138 | 1 |
| `octavius_dispatch` | features\editor\bridge\dispatch-facade.ts:15 | 3 |
| `octavius_dispatch_fenced` | features\editor\bridge\native-content-driver.ts:518 | 2 |
| `octavius_export_cancel` | features\editor\export-workspace\export-client.ts:188 | 2 |
| `octavius_export_capabilities` | features\editor\export-workspace\export-client.ts:172 | 1 |
| `octavius_export_save` | features\editor\download-progress-modal.tsx:54 | 1 |
| `octavius_export_start` | features\editor\export-workspace\export-client.ts:184 | 2 |
| `octavius_export_status` | features\editor\export-workspace\export-client.ts:178 | 1 |
| `octavius_extract_audio` | features\editor\bridge\native-media-client.ts:180 | 1 |
| `octavius_get_media` | features\editor\bridge\native-media-client.ts:175 | 1 |
| `octavius_get_project` | features\editor\bridge\native-persistence-client.ts:221 | 1 |
| `octavius_import_media` | features\editor\bridge\native-media-client.ts:170 | 1 |
| `octavius_ingest_blob_abort` | features\editor\bridge\native-media-client.ts:199 | 1 |
| `octavius_ingest_blob_chunk` | features\editor\bridge\native-media-client.ts:195 | 1 |
| `octavius_ingest_blob_finish` | features\editor\bridge\native-media-client.ts:203 | 1 |
| `octavius_ingest_blob_start` | features\editor\bridge\native-media-client.ts:190 | 1 |
| `octavius_keyframe_add` | features\editor\bridge\native-content-driver.ts:665 | 1 |
| `octavius_keyframe_move` | features\editor\bridge\native-content-driver.ts:695 | 1 |
| `octavius_keyframe_remove` | features\editor\bridge\native-content-driver.ts:686 | 1 |
| `octavius_keyframe_update` | features\editor\bridge\native-content-driver.ts:676 | 1 |
| `octavius_mask_add` | features\editor\bridge\native-content-driver.ts:711 | 1 |
| `octavius_mask_remove` | features\editor\bridge\native-content-driver.ts:736 | 1 |
| `octavius_mask_segment_frame` | features\editor\control-item\common\mask-intelligent-controls.tsx:67 | 2 |
| `octavius_mask_track_sequence` | features\editor\control-item\common\mask-tracking-run.ts:335 | 1 |
| `octavius_mask_update` | features\editor\bridge\native-content-driver.ts:720 | 1 |
| `octavius_matte_preview_sync` | features\editor\rotoscope\bridge\matte-preview-stager.ts:85 | 1 |
| `octavius_matte_stage_abort` | features\editor\rotoscope\bridge\matte-preview-stager.ts:84 | 2 |
| `octavius_matte_stage_append` | features\editor\rotoscope\bridge\matte-stage-client.ts:290 | 1 |
| `octavius_matte_stage_begin` | features\editor\rotoscope\bridge\matte-stage-client.ts:250 | 1 |
| `octavius_matte_stage_finish` | features\editor\rotoscope\bridge\matte-stage-client.ts:299 | 1 |
| `octavius_media_fetch` | features\editor\ai\tools\media-search-tools\part_02.ts:234 | 1 |
| `octavius_media_search` | features\editor\ai\tools\media-search-tools\part_01.ts:76 | 1 |
| `octavius_new_project` | features\editor\bridge\native-persistence-client.ts:217 | 1 |
| `octavius_perf_snapshot` | features\editor\bridge\stage5-telemetry.ts:158 | 1 |
| `octavius_pick_media` | features\editor\bridge\native-media-client.ts:160 | 1 |
| `octavius_ping` | features\editor\bridge\native-event-bridge.ts:125 | 1 |
| `octavius_playback_get_transport` | features\editor\player\native-transport-driver.ts:243 | 1 |
| `octavius_playback_pause` | features\editor\export-workspace\use-export-workspace.ts:342 | 3 |
| `octavius_playback_play` | features\editor\export-workspace\use-export-workspace.ts:342 | 3 |
| `octavius_playback_seek` | features\editor\export-workspace\use-export-workspace.ts:332 | 3 |
| `octavius_playback_set_loop` | features\editor\player\native-transport-driver.ts:233 | 2 |
| `octavius_playback_set_rate` | features\editor\player\native-transport-driver.ts:227 | 1 |
| `octavius_playback_step_frame` | features\editor\player\native-transport-driver.ts:212 | 2 |
| `octavius_playback_stop` | features\editor\player\native-transport-driver.ts:223 | 1 |
| `octavius_playback_sync_from_store` | features\editor\player\native-transport-driver.ts:249 | 2 |
| `octavius_preview_ack` | features\editor\player\webgpu-preview-canvas.tsx:415 | 1 |
| `octavius_preview_attach_stream` | features\editor\player\webgpu-preview-canvas.tsx:527 | 1 |
| `octavius_preview_config` | features\editor\player\native-preview-driver.ts:165 | 1 |
| `octavius_preview_decode_diagnosis` | features\editor\bridge\native-readback-client.ts:180 | 1 |
| `octavius_preview_detach_stream` | features\editor\player\webgpu-preview-canvas.tsx:327 | 1 |
| `octavius_preview_diag` | features\editor\bridge\native-readback-client.ts:184 | 2 |
| `octavius_preview_diagnostics` | features\editor\bridge\native-readback-client.ts:176 | 1 |
| `octavius_preview_fetched` | features\editor\player\webgpu-preview-canvas.tsx:491 | 1 |
| `octavius_preview_perf_export` | features\editor\bridge\preview-perf-transport.ts:407 | 2 |
| `octavius_preview_perf_reset` | features\editor\bridge\preview-perf-transport.ts:417 | 2 |
| `octavius_preview_perf_snapshot` | features\editor\bridge\preview-perf-transport.ts:397 | 2 |
| `octavius_preview_readback` | features\editor\bridge\native-readback-client.ts:174 | 1 |
| `octavius_preview_render_cancel` | features\editor\bridge\native-preview-render-client.ts:123 | 1 |
| `octavius_preview_render_clear` | features\editor\bridge\native-preview-render-client.ts:128 | 1 |
| `octavius_preview_render_generate` | features\editor\bridge\native-preview-render-client.ts:116 | 1 |
| `octavius_preview_render_set_enabled` | features\editor\bridge\native-preview-render-client.ts:112 | 1 |
| `octavius_preview_render_status` | features\editor\bridge\native-preview-render-client.ts:126 | 1 |
| `octavius_preview_surface_attach` | features\editor\player\native-preview-surface-host.ts:144 | 1 |
| `octavius_preview_surface_detach` | features\editor\player\native-preview-surface-host.ts:183 | 2 |
| `octavius_preview_surface_geometry_proof` | features\editor\player\native-preview-surface-host.ts:134 | 1 |
| `octavius_preview_surface_set_bounds` | features\editor\player\native-preview-surface-host.ts:122 | 1 |
| `octavius_preview_surface_set_visible` | features\editor\player\native-preview-surface-host.ts:150 | 2 |
| `octavius_preview_surface_status` | features\editor\player\native-preview-surface-host.ts:52 | 1 |
| `octavius_probe_media` | features\editor\bridge\native-media-client.ts:167 | 1 |
| `octavius_project_envelope` | features\editor\bridge\native-content-driver.ts:466 | 5 |
| `octavius_project_hydrate` | features\editor\bridge\native-persistence-client.ts:226 | 1 |
| `octavius_project_io_begin` | features\editor\bridge\native-persistence-client.ts:196 | 1 |
| `octavius_project_load` | features\editor\bridge\native-persistence-client.ts:210 | 1 |
| `octavius_project_save` | features\editor\bridge\native-persistence-client.ts:199 | 1 |
| `octavius_project_save_copy` | features\editor\bridge\native-persistence-client.ts:202 | 1 |
| `octavius_project_save_current` | features\editor\bridge\native-persistence-client.ts:205 | 1 |
| `octavius_record_timeline_metric` | store\upload-store.ts:75 | 1 |
| `octavius_redo` | features\editor\bridge\native-history-client.ts:71 | 1 |
| `octavius_render_frame` | features\editor\export-workspace\export-client.ts:206 | 2 |
| `octavius_research_extract` | features\editor\ai\capability-map\categories\research-browser.ts:547 | 2 |
| `octavius_resource_telemetry_export` | features\editor\bridge\stage5-telemetry.ts:156 | 1 |
| `octavius_resource_telemetry_summary` | features\editor\bridge\stage5-telemetry.ts:155 | 1 |
| `octavius_source_ack` | features\editor\player\webgpu-preview-canvas.tsx:398 | 1 |
| `octavius_source_attach_stream` | features\editor\player\webgpu-preview-canvas.tsx:523 | 1 |
| `octavius_source_close` | features\editor\panels\source-monitor\source-monitor-store.ts:224 | 2 |
| `octavius_source_detach_stream` | features\editor\player\webgpu-preview-canvas.tsx:323 | 1 |
| `octavius_source_fetched` | features\editor\player\webgpu-preview-canvas.tsx:484 | 1 |
| `octavius_source_open` | features\editor\panels\source-monitor\source-monitor-store.ts:173 | 1 |
| `octavius_source_pause` | features\editor\panels\source-monitor\source-monitor-store.ts:275 | 1 |
| `octavius_source_play` | features\editor\panels\source-monitor\source-monitor-store.ts:260 | 1 |
| `octavius_source_seek` | features\editor\panels\source-monitor\source-monitor-store.ts:302 | 1 |
| `octavius_source_status` | features\editor\panels\source-monitor\source-monitor-store.ts:110 | 1 |
| `octavius_source_step_frame` | features\editor\panels\source-monitor\source-monitor-store.ts:316 | 1 |
| `octavius_store_revision` | features\editor\bridge\native-history-client.ts:81 | 1 |
| `octavius_system_telemetry` | features\editor\bridge\preview-perf-transport.ts:424 | 3 |
| `octavius_track_forward_selection` | features\editor\engine\track-forward-selection.ts:32 | 1 |
| `octavius_track_mask` | features\editor\bridge\native-mask-tracking-client.ts:117 | 1 |
| `octavius_transaction_status` | features\editor\bridge\native-content-driver.ts:470 | 2 |
| `octavius_undo` | features\editor\bridge\native-history-client.ts:69 | 1 |
| `octavius_undo_redo_state` | features\editor\bridge\native-history-client.ts:75 | 1 |
| `octavius_vcs_cherry_pick` | features\editor\bridge\native-vcs-client.ts:422 | 1 |
| `octavius_vcs_combine_branches` | features\editor\bridge\native-vcs-client.ts:407 | 1 |
| `octavius_vcs_compare_versions` | features\editor\bridge\native-vcs-client.ts:288 | 1 |
| `octavius_vcs_create_branch` | features\editor\bridge\native-vcs-client.ts:309 | 1 |
| `octavius_vcs_create_milestone` | features\editor\bridge\native-vcs-client.ts:439 | 1 |
| `octavius_vcs_current_state` | features\editor\bridge\native-vcs-client.ts:255 | 1 |
| `octavius_vcs_delete_milestone` | features\editor\bridge\native-vcs-client.ts:452 | 1 |
| `octavius_vcs_discard_recovery_candidate` | features\editor\bridge\native-vcs-client.ts:487 | 1 |
| `octavius_vcs_get_graph` | features\editor\bridge\native-vcs-client.ts:275 | 1 |
| `octavius_vcs_historical_export` | features\editor\bridge\native-vcs-client.ts:380 | 1 |
| `octavius_vcs_list_versions` | features\editor\bridge\native-vcs-client.ts:280 | 1 |
| `octavius_vcs_preview_begin` | features\editor\bridge\native-vcs-client.ts:343 | 1 |
| `octavius_vcs_preview_end` | features\editor\bridge\native-vcs-client.ts:364 | 1 |
| `octavius_vcs_preview_frame` | features\editor\bridge\native-vcs-client.ts:355 | 1 |
| `octavius_vcs_preview_version` | features\editor\bridge\native-vcs-client.ts:333 | 1 |
| `octavius_vcs_recover_candidate` | features\editor\bridge\native-vcs-client.ts:478 | 1 |
| `octavius_vcs_restore_version` | features\editor\bridge\native-vcs-client.ts:323 | 1 |
| `octavius_vcs_rollback_branch` | features\editor\bridge\native-vcs-client.ts:463 | 1 |
| `octavius_vcs_save_version` | features\editor\bridge\native-vcs-client.ts:264 | 1 |
| `octavius_vcs_scan_recovery` | features\editor\bridge\native-vcs-client.ts:473 | 1 |
| `octavius_vcs_switch_branch` | features\editor\bridge\native-vcs-client.ts:296 | 1 |
| `octavius_vcs_trigger_recovery_snapshot` | features\editor\bridge\native-vcs-client.ts:496 | 1 |
| `octavius_web_search` | features\editor\ai\capability-map\categories\research-browser.ts:563 | 2 |

## Appendix B — Native event names listened to by the frontend

All 17 are emitted from `apps/desktop/src-tauri/src` (occurrence counts from a
literal grep):

| Event | Frontend listener(s) | Rust emitter occurrences |
|---|---|---:|
| `octavius://project-changed` | `bridge/native-revision-mirror.ts:141` | 6 |
| `octavius://preview-frame` | `player/*` (preview stream) | 3 |
| `octavius://preview-render-status` | `hooks/use-preview-render-status.ts` | 2 |
| `octavius://preview-surface-state` | `player/native-preview-surface-host.ts:28,49` | 2 |
| `octavius://playback-tick` | `player/*`, `export-workspace/use-export-workspace.ts:166` | 2 |
| `octavius://playback-anchor` | `player/*` | 2 |
| `octavius://export-progress` | `render/tauri-export-adapter.ts:170`; `export-workspace/use-export-workspace.ts:159` | 5 |
| `octavius://export-done` | `render/tauri-export-adapter.ts:184`; `use-export-workspace.ts:163` | 5 |
| `octavius://captions-progress` | `bridge/native-captions-client.ts` | 1 |
| `octavius://captions-model-event` | `bridge/native-captions-client.ts` | 1 |
| `octavius://clipping-progress` | `bridge/native-clipping-client.ts` | 1 |
| `octavius://clipping-done` | `bridge/native-clipping-client.ts` | 1 |
| `octavius://mask-track-progress` | `bridge/native-mask-tracking-client.ts` | 2 |
| `octavius://browser-event` | `browser-agent-client.ts:1014` | 5 |
| `octavius://browser-host-state` | `browser-agent-client.ts:1031` | 7 |
| `octavius://browser-tab-event` | `browser-agent-client.ts:1046` | 3 |
| `octavius://vcs-changed` | `bridge/native-vcs-client.ts:11-14` | 16 |

## Appendix C — Rust-registered commands with no frontend literal caller

From `apps/desktop/src-tauri/src/app.rs:13-409` (274 registered) minus the 215
frontend names. Caveat: literal-scan only; indirect callers would not appear.

`octavius_audio_is_active`, `octavius_audio_load`, `octavius_audio_pause`,
`octavius_audio_play`, `octavius_audio_playhead`, `octavius_audio_seek`,
`octavius_audio_session_is_rerendering`, `octavius_audio_set_fade`,
`octavius_audio_set_volume`, `octavius_browser_auth_prompt`,
`octavius_browser_diagnostics`, `octavius_browser_set_popup_policy`,
`octavius_browser_spawn_matrix`, `octavius_browser_spawn_reproducer`,
`octavius_cache_clear`, `octavius_cache_invalidate`,
`octavius_cache_set_capacity`, `octavius_cache_stats`, `octavius_cache_tier`,
`octavius_clipboard_cut`, `octavius_clock_probe`, `octavius_compute_scopes`,
`octavius_drop_media`, `octavius_effect_copy`, `octavius_effect_copy_all`,
`octavius_effect_paste`, `octavius_evaluate_scene`,
`octavius_evaluate_scene_at_playhead`, `octavius_export_clear`,
`octavius_mask_invalidate_range`, `octavius_mask_refine_matte`,
`octavius_media_slot_metrics`, `octavius_media_slot_metrics_reset`,
`octavius_playback_tick`, `octavius_preview_get_config`,
`octavius_preview_presentation_status`, `octavius_preview_stream_status`,
`octavius_resource_telemetry_start`, `octavius_resource_telemetry_stop`,
`octavius_runtime_status`, `octavius_shape_add`, `octavius_snap_begin`,
`octavius_snap_end`, `octavius_snap_evaluate`, `octavius_timeline_metrics`,
`octavius_track_mask_cancel`, `octavius_vcs_abandon_conflict`,
`octavius_vcs_garbage_collect`, `octavius_vcs_history_page`,
`octavius_vcs_list_blocking_transactions`, `octavius_vcs_list_milestones`,
`octavius_vcs_render_dependency_manifest`, `octavius_vcs_resolve_conflict`,
`octavius_vcs_revert_commit`, `octavius_vcs_unprotect_milestone`,
`octavius_vcs_update_milestone`, `octavius_vcs_verify_integrity`,
`octavius_vcs_verify_render_dependencies`, `octavius_versions`.
