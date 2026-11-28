# Interaction & Motion Standards

Established by the 2026 frontend audit. New UI code **must** follow these
rules; `tests/frontend-conventions.test.ts` enforces the non-negotiable ones.

## Motion tokens (`src/app/globals.css`)

| Token | Value | Use for |
|---|---|---|
| `--dur-1` | 100ms | micro feedback: hover, pressed, color/opacity ticks |
| `--dur-2` | 180ms | UI transitions: tooltips, popovers, small panels |
| `--dur-3` | 280ms | panels: sidebars, drawers, inspectors |
| `--dur-4` | 420ms | large movement: dialogs, workspace changes (rare) |
| `--ease-standard` | `cubic-bezier(.2,.8,.2,1)` | state changes |
| `--ease-emphasized` | `cubic-bezier(.16,1,.3,1)` | enter/exit choreography |
| `--ease-exit` | `cubic-bezier(.7,0,.84,0)` | reverse of emphasized |

Rules:

- **Never** `transition-all` — list the animatable properties explicitly.
- Animate `transform` / `opacity` when possible; animating
  `width/height/top/left` forces layout every frame. (Known exception, kept
  deliberately: the panel flight animates layout rects so children reflow at
  natural scale instead of being bitmap-scaled.)
- Tooltips: 300ms delay, 200ms skip window (`components/ui/tooltip.tsx`).

## High-frequency interaction patterns

Any code that runs per pointermove / scroll / frame must follow one of these.
They are the reason the timeline feels smooth — do not regress them.

| Pattern | Reference |
|---|---|
| rAF-coalesced drag dispatch (record pointer per event, flush once per frame) | `startClipTrimDrag` + drag flush in `timeline/timeline.tsx` |
| External store for scroll/overlay state (root never re-renders for scroll) | `timeline/scroll-sync.ts`, `track-preview-manager.ts` |
| Store-decoupled playhead (frame-accurate ref, ~10Hz store writes) | `player/live-playhead.ts` |
| skipPlayhead subscriptions for anything not reading the playhead | `engine/engine-provider.tsx` |
| Cached rects, pointer capture, pointercancel safety net | `panels/components/color-controls.tsx` |
| Direct-DOM meters (render once, rAF writes styles, idle when paused) | `timeline/decibel-meter.tsx` |
| Memoized leaf components that own frame-frequency subscriptions | `timeline/header.tsx` (LiveTimecode), `timeline/items/timeline-clip.tsx` |
| Throttled dispatch boundaries for sliders/wheels | `panels/effect-controls-panel.tsx` (`dispatchEditRaf`), `panels/components/color-controls.tsx` (`ControlRow`) |
| Seek coalescing | `engine/commands.ts` (`seekPlayer`) |

## State rules

- `SET_PLAYHEAD` is transient: never undoable (exempt in `engine-core.ts`) and
  never triggers autosave (`editor.tsx` debounced save).
- Autosave is debounced (800ms trailing) and flushes on pagehide/visibility.
- `MAX_HISTORY` is 10 — any per-frame dispatch that is not transient will eat
  the undo stack. If you add a new high-frequency command, exempt it like
  `SET_PLAYHEAD`.

## Keyboard shortcuts

Register global shortcuts through `hooks/use-shortcuts.ts` so they appear in
Help → Keyboard Shortcuts (Ctrl+Alt+K) and cannot silently conflict:

```tsx
useShortcut("mod+z", () => engineStore.undo(), { description: "Undo" });
```

## Native dialogs

Never `window.alert` / `window.prompt` / `window.confirm` (main-thread freeze,
unstyled). Use `showEditorNotice` / `promptEditorText` / `confirmEditor` from
`features/editor/editor-notice.tsx`.
