/**
 * engine/preview-cache-middleware.ts
 *
 * Subscribes to the engine store and forwards every (prev, next, action)
 * triple to `previewCache.invalidateOnEngineChange`. The rules live in
 * `render/preview-cache/invalidate-rules.ts` and are pure; the manager
 * persists the resulting invalidations.
 *
 * Installed once from `editor.tsx` at bootstrap.
 *
 * Performance: The set of actions that NEVER invalidate the cache is
 * short-circuited here so we do not allocate a Promise chain, an
 * import() thunk, or an action object on every high-frequency
 * dispatch (SET_PLAYHEAD fires 60x/sec during playback).
 */
import { engineStore } from "./engine-core";
import type { Project, EditorCommand } from "./engine-core";

/**
 * Actions that are guaranteed not to invalidate any cache entry.
 * We bail out before allocating a single object when the command
 * type is in this set.
 *
 * Keep this set tight: when in doubt, leave the action OUT and let
 * the rules layer decide.  Adding an action here that DOES
 * invalidate would leave stale pixels on the user's screen.
 */
const NO_OP_ACTIONS: ReadonlySet<string> = new Set([
  "SET_PLAYHEAD",
  "SET_PLAYING",
  "SET_PLAYBACK_RATE",
  "SET_SELECTION",
  "SET_ZOOM",
  "SET_SCROLL",
  "SET_TOOL",
  "SET_CROP_TARGET",
  "SET_CROP_AREA",
  "SET_CROP_SRC",
  "SET_CROP_ELEMENT",
  "SET_CROP_STATE",
  "SET_FOCUS",
  "SET_TIMELINE_VISIBLE",
  "SET_VIEW_TIMELINE",
  "SET_BACKGROUND",
  "SET_ROTOSCOPE_PANEL_OPEN",
  "SET_ROTOSCOPE_PANEL_POSITION",
  "SET_TEXT_BEHIND_ROTOSCOPE",
  "SET_SCENE_MOVEABLE_REF",
  "SET_PLAYER_REF",
  "ADD_MARKER",
  "REMOVE_MARKER",
  "UPDATE_MARKER",
  "MOVE_MARKER",
  "CLEAR_MARKERS",
]);

let installed = false;
let prevState: Project | null = null;

export function installPreviewCacheMiddleware(): void {
  if (installed) return;
  installed = true;
  prevState = engineStore.getState();
  engineStore.subscribe((state, command) => {
    const t = (command as EditorCommand | null)?.type;
    if (!t) return;
    // Cheap short-circuit: no allocations when the action is a
    // known no-op for the cache.  This is the difference between
    // 60 alloc/sec during playback and 0.
    if (NO_OP_ACTIONS.has(t)) return;

    const prev = prevState;
    prevState = state;
    if (!prev) return;
    if (state === prev) return;
    // Lazy-import to keep this module out of the critical path.
    void import("../render/preview-cache/manager").then(({ previewCache }) => {
      void previewCache.invalidateOnEngineChange({
        prev,
        next: state,
        action: command as EditorCommand | null,
      });
    });
  });
}