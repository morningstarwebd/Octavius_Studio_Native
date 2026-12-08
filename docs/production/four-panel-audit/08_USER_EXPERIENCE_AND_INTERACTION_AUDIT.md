# 08 — User Experience and Interaction Audit

Scope: the interaction layer of the four panels as verifiable from code and the runtime
workflow executed in this audit. An exhaustive per-button inventory of every control in
all four panels is NOT claimed here; items marked NOT VERIFIED were not exercised.

## Interaction architecture (verified)

- **Shortcuts**: bindable `useShortcut(keys, fn, {id, bindable, description})` registry
  (`hooks/use-shortcuts.ts`) with a shortcuts dialog (`mod+alt+k`) and a
  `surface-shortcut-guard` test. Core bindings verified in code: undo/redo
  (`mod+z`, `mod+shift+z`, `mod+y`), find clips (`mod+f`), Escape leaves fullscreen.
- **Notices**: a single editor notice surface (`editor-notice.tsx`) used by native save
  failures, recovery outcomes and discard failures.
- **Error feedback asymmetry (UX defect, P2)**: native Save failures show a notice;
  autosave failures are console-only (see PR-1). The user cannot distinguish "saved"
  from "silently failing to save" in a long session.
- **Recovery dialog** (`history/recovery-dialog.tsx`): modal with Recover / Discard /
  dismiss; dismissal preserves the snapshot on disk; Escape defers; in-flight actions
  disable both buttons; recovery success hydrates the project and shows a notice.
  This is a well-formed destructive-action UX.
- **Transport semantics**: `octavius_playback_play` returns before playback starts
  (runtime: returned `playing:false`, then advanced in real time). A UI that trusts
  the immediate return value would show a stale paused state; the native driver
  listens to transport events instead (`[NATIVE-PREVIEW][TRANSPORT] play … seq`),
  so the app-level behavior is correct, but synchronous callers can be misled.
- **Source Monitor In/Out** are view state (never serialized; Rust `SourceState`
  documents this). Reopening the app loses the marks. Conventional for NLEs, but it
  does not satisfy a literal "source In/Out restored" reading of the persistence
  requirement; the persisted artifact is the clip's `insertionIn/Out`.

## Professional NLE comparison (flows actually verified)

| Convention | Octavius behavior | Assessment |
|---|---|---|
| Play/pause/stop with a real clock | Verified real-time playhead advance; pause-at-end on content end | Matches convention |
| In/Out source marks, insert/overwrite | Insert/overwrite/add/extract audio/video commands exist; insert path is fail-closed on timeline movement | Matches convention at the command level |
| Nondestructive trim with recovery bounds | Soft/hard recovery bounds captured at clip creation (`trim-logic.ts`) | Matches convention |
| Undo/redo across all edits | Native-authority undo with hydrate; runtime verified move/trim/split/delete/undo/redo | Matches convention |
| Save that is visibly reliable | Autosave failures invisible (PR-1); VCS version UI disabled in dev builds | Below convention |
| Recovery after crash | Recovery dialog exists and is safe; runtime flow BLOCKED BY ENVIRONMENT (VCS disabled) | Implemented, not runtime-verified |

## Controls inventory status

- Transport controls (Preview/Source): present and exercised at the command level.
- Timeline editing commands: exercised at runtime (move/trim/split/delete/undo/redo).
- Project Media import: exercised at runtime (native import).
- Menu/toolbar buttons, context menus, drag-and-drop gestures, dialogs and disabled
  states across all four panels: NOT exhaustively verified in this audit pass. The
  panel documents (02–05) record what their code inspection found; anything not
  listed there is not claimed to work.

## UX defects recorded

| ID | Severity | Defect |
|---|---|---|
| UX-1 | P2 | Autosave failure has no user-visible feedback (PR-1) |
| UX-2 | P3 | Playhead-only position is not restored after restart (PR-3) |
| UX-3 | P3 | Source monitor In/Out marks are not persisted across sessions (documented design) |
| UX-4 | P3 | Dev-build VCS features reject with errors instead of the documented silent no-op for direct IPC callers (UI catches them) |
