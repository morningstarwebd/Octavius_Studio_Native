# 5. State management and event architecture

## 5.1 Verified existing state model

- **[V]** `octavius_app::Store` (`rust/engine/crates/octavius-app/src/dispatch.rs`)
  owns `project`, `history`, `clipboard`, `effect_clipboard`, `batch_depth`,
  `revision`, `last_changed`. Writes go through `Store::dispatch(EditorCommand)`.
- **[V]** The shell holds it as `Mutex<Store>` (`apps/desktop/src-tauri/src/state/core.rs:44`).
- **[V]** Change notification is the event `octavius://project-changed` with
  `ProjectChanged { revision, changed }` (`src/models.rs`); React mirrors it in
  `bridge/native-revision-mirror.ts`. Other events include
  `octavius://playback-tick`, `playback-anchor`, `preview-frame`,
  `preview-surface-state`, `vcs-changed`.
- **[V]** `Store` has no subscriber callback API of its own.
- **[V]** The TS side uses a custom `engineStore` with `useEngineSelector(
  selector, { skipPlayhead })`; `skipPlayhead` defaults to **true** — a
  deliberate performance guard.
- **[V]** React dispatch facade: `useEngineDispatch` →
  `bridge/dispatch-facade.ts` → local reducer + native bridge.

## 5.2 GPUI-side model

**[P]** Three entity classes, each with a single responsibility:

| Entity | Contains | Invalidation |
|---|---|---|
| `EngineBridge` | typed command dispatch, revision/change subscription, error channel | `cx.notify()` on revision change with non-empty `changed` slice |
| `ProjectState` | read-only projection of `Store.project` for panels | rebuilt only when `changed` intersects the panel's slice |
| `TransportState` | high-frequency playhead/rate/playing fields | **separate entity**; localized notify; never rebuild timeline structure |

**[D]** Do not recreate Redux/Zustand in Rust. `octavius_app::Store` remains the
only authoritative project state. GPUI entities are projections, not owners.

## 5.3 Command flow

```
GPUI panel event (click / keybinding / drag commit)
  -> typed EditorCommand (from octavius_core::commands)
  -> EngineBridge::dispatch
  -> Store::dispatch under short-lived lock
  -> (revision, changed) captured in the same critical section
  -> event published off-lock
  -> GPUI app thread: ProjectState / TransportState projection updated
  -> only affected panels notified
```

**[D]** No lock held during `Render`, layout, painting, or awaits.
**[D]** Never block the UI thread on decode, DSP, file I/O, or export.

## 5.4 Drag and high-frequency editing

**[V]** React's `timeline-drag-session.ts` keeps all drag state local, writes
only during the session, and commits ONE native batch on release; Escape
restores a snapshot. `playhead.tsx` positions imperatively, uses a 3px drag
threshold, rAF-throttles seeks and commits synchronously on release.

**[P]** GPUI equivalent:

- `DragSession` entity holds the local candidate; panels render from it.
- During drag: no `Store::dispatch` per pointer move.
- On release: one `BatchBegin` → commands → `BatchEnd` dispatch.
- On Escape: discard candidate, no engine call.
- Playhead drag: local `TransportState` preview + throttled seek + synchronous
  commit on release.

## 5.5 Focus, keyboard and actions

**[V]** gpui 0.2.2 provides `actions!`, `KeyBinding::new`, `Keymap::add_bindings`,
`App::on_action`, `Context::listener`, `Window::listener_for`, and `on_click`.

**[P]** All in-app commands are GPUI actions (undo/redo, play/pause, step frame,
workspace switch, tool select, delete, split). React's `mod+z`,
`mod+shift+z`, `mod+y` matrix is registered verbatim. Text inputs use GPUI focus
handling; Escape closes the topmost overlay and restores trigger focus
(aligns with the installed design guides).

## 5.6 Audio boundary

**[V]** DSP lives in `ner-audio`, `octavius-audio-session`, `octavius-audio-transit`
and vendored Transit crates; `octavius-playback` runs the pump.
**[D]** GPUI mixer sends parameter updates via the existing audio session
interfaces; no DSP in UI entities, and audio processing frequency is independent
of UI frame rate. Audio meters read from the existing tap/ring path, not from
render callbacks.

## 5.7 Error propagation

**[D]** Typed errors from the bridge are surfaced in a GPUI notice entity;
never swallowed into a generic "Saved" message. Engine conflicts (VCS merge,
publication gate) keep their typed variants end-to-end.

## 5.8 Eight-state reporting applied to this area

Currently: **Not implemented** for every GPUI item in §5.2–§5.7. The React/Tauri
counterparts are **Implemented and integration-tested** in the existing app;
they remain the reference and fallback.
