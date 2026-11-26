"use client";

import {
  createContext,
  useContext,
  useRef,
  useState,
  useEffect,
  useCallback,
  useMemo,
} from "react";
import type { ReactNode } from "react";
import { createEditorDispatcher } from "../bridge/dispatch-facade";

import { engineStore, type EditorCommand, type Project } from "./engine-core";
import { shallowEqual } from "./shallow-equal";
import { perfProbeEnabled } from "../render/perf-probe";
import {
  selectActiveClip,
  selectAllClips,
  selectOrderedTracks,
  selectSelection,
  selectZoom,
  selectScroll,
  selectPlayheadTime,
  selectDuration,
  selectFps,
  selectCanvasSize,
  selectSelectedClips,
  selectHasSelection,
  selectClipCount,
} from "./selectors";
import { useCanUndo, useCanRedo } from "./engine-hooks";

const EngineContext = createContext<typeof engineStore | null>(null);

export function EngineProvider({ children }: { children: ReactNode }) {
  return <EngineContext.Provider value={engineStore}>{children}</EngineContext.Provider>;
}

export function useEngine() {
  return useContext(EngineContext);
}

export function useEngineStore() {
  return useContext(EngineContext);
}

/**
 * A stable, human-readable label for one `useEngineSelector` subscription.
 *
 * Cost attribution (Phase 0) needs to name the thing that burned the
 * milliseconds, and a component has no other identity at the store boundary.
 * Two sources, cheapest first:
 *   1. the selector's own `.name` — `selectPlayheadTime` reads as itself, and a
 *      named export is the convention this codebase already follows;
 *   2. the nearest application frame from a one-time stack capture, for inline
 *      arrow selectors, which is how `Timeline` / `KeyframePanel` / etc. get
 *      named.
 *
 * Computed ONCE per component instance (a ref initializer), never per render:
 * building a stack on every render of every subscriber would itself be the main
 * thread cost this instrumentation exists to measure.
 */
function describeSubscription(selector: (state: Project) => unknown): string {
  const named = selector.name;
  if (named && named.length > 0 && named !== "selector") return named;
  if (typeof Error === "undefined") return "inline-selector";
  const stack = new Error().stack;
  if (!stack) return "inline-selector";
  const frame = stack
    .split("\n")
    .slice(2)
    .find((line) => line.includes("/features/editor/"));
  if (!frame) return "inline-selector";
  const match = frame.match(/at\s+([^\s(]+)/);
  const symbol = match?.[1] ?? "unknown";
  return symbol.replace(/^.*\//, "");
}

export function useEngineSelector<T>(
  selector: (state: Project) => T,
  opts?: { skipPlayhead?: boolean },
): T {
  const store = useContext(EngineContext);
  const [value, setValue] = useState<T>(() => {
    // Initial value
    if (!store) return selector({} as Project);
    try {
      return selector(store.getState());
    } catch {
      return selector({} as Project);
    }
  });

  // Cache selector in ref. Assigned in an effect (not during render) so the
  // store callback can never observe a half-updated render.
  const selectorRef = useRef(selector);
  useEffect(() => {
    selectorRef.current = selector;
  });

  // `skipPlayhead` decides store-side membership, so a change has to
  // re-subscribe. It is a plain value (not a ref) precisely so it can be a
  // dependency: reading it from a ref here — the previous shape — silently
  // ignored a caller that flipped it after mount.
  const skipPlayhead = opts?.skipPlayhead ?? true;

  // One stack capture per instance, only while the probe is armed.
  //
  // KNOWN LIMITATION, deliberate: a subscriber that mounted while the probe was
  // disarmed keeps an empty name, so arming the probe mid-session attributes
  // newly-mounted subscribers but not the ones already on screen. Re-mounting
  // (or a reload with the probe armed from boot) names everything. The
  // alternative — capturing a stack on every render of every subscriber — is
  // exactly the main-thread cost this instrumentation exists to measure.
  const listenerNameRef = useRef<string | null>(null);
  if (listenerNameRef.current === null) {
    listenerNameRef.current = perfProbeEnabled() ? describeSubscription(selector) : "";
  }
  const listenerName = listenerNameRef.current;

  // Subscribe to store changes
  useEffect(() => {
    if (!store) return;

    const unsubscribe = store.subscribe(
      () => {
        try {
          const newValue = selectorRef.current(store.getState());
          setValue((prev) => (shallowEqual(prev, newValue) ? prev : newValue));
        } catch (e) {
          // Ignore errors during state updates
        }
      },
      // Most selectors don't read ui.playheadTime, so they're not woken by the
      // SET_PLAYHEAD cascade the native clock publishes on every tick. Selectors
      // that DO depend on the playhead (selectPlayheadTime /
      // selectClipAtPlayhead) must opt out of the skip (pass
      // { skipPlayhead: false }).
      { skipPlayhead, name: listenerName || undefined },
    );

    return unsubscribe;
  }, [store, skipPlayhead, listenerName]);

  return value;
}

export function useEngineDispatch() {
  const store = useContext(EngineContext);
  // The facade is built lazily inside the callback so this hook keeps working
  // when there is no store (returns a no-op) and never breaks hook ordering.
  // Lock 1: every dispatch through this hook takes the single platform branch
  // in bridge/dispatch-facade.ts — local TS store, plus Rust in the shell.
  const dispatchThroughFacade = useMemo(() => {
    if (!store) return null;
    // Bound once per store: local leg is this store's dispatch, native leg is
    // the shared content router. Callers keep passing the SAME frozen command
    // object to both legs (D1 invariant).
    return createEditorDispatcher(
      (command, dispatchOpts) => store.dispatch(command, dispatchOpts),
    );
  }, [store]);
  // NOTE: intentionally `void`-returning, exactly like the old
  // `(command, opts?) => store.dispatch(command, opts)` signature, so all 60+
  // fire-and-forget call sites (including `Draggable onStop`, whose handler
  // type forbids a Promise return) keep compiling unchanged. The facade's
  // promise never rejects (native failures resolve null via reporter), so
  // `void` here cannot produce an unhandled rejection. Callers that NEED the
  // native outcome import the facade (or mirror helper) directly.
  return useCallback((
    command: EditorCommand,
    opts?: { skipHistory?: boolean; onNativeError?: (error: unknown) => void },
  ) => {
    if (!dispatchThroughFacade) return;
    void dispatchThroughFacade(command, opts);
  }, [dispatchThroughFacade]);
}

export function useEngineSelection() {
  return useEngineSelector(selectSelection);
}

export function useEngineActiveId() {
  return useEngineSelector((state) => selectActiveClip(state)?.id ?? null);
}

export function useEnginePlayhead() {
  return useEngineSelector(selectPlayheadTime, { skipPlayhead: false });
}

export function useEngineZoom() {
  return useEngineSelector(selectZoom);
}

export function useEngineScroll() {
  return useEngineSelector(selectScroll);
}

export function useEngineDuration() {
  return useEngineSelector(selectDuration);
}

// New: Get timeline duration based on actual clips (not sequence)
export function useTimelineDuration() {
  const clips = useEngineSelector(selectAllClips);
  const tracks = useEngineSelector(selectOrderedTracks);
  
  // If no clips, default to 10 seconds
  if (clips.length === 0) return 10000;
  
  // Find max clip end time across all tracks - exact match to clips
  const maxEnd = Math.max(...clips.map(c => c.display.to));
  return maxEnd;
}

export function useEngineFps() {
  return useEngineSelector(selectFps);
}

export function useEngineCanvasSize() {
  return useEngineSelector(selectCanvasSize);
}

export function useEngineHistory() {
	const store = useContext(EngineContext);
	const canUndo = useCanUndo();
	const canRedo = useCanRedo();
	return useEngineSelector(() => ({
		canUndo,
		canRedo,
		clipCount: selectClipCount(store?.getState() ?? {} as Project),
		hasSelection: selectHasSelection(store?.getState() ?? {} as Project),
		selectedClips: selectSelectedClips(store?.getState() ?? {} as Project),
	}));
}