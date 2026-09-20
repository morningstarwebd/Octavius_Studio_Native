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

  // Cache selector in ref
  const selectorRef = useRef(selector);
  selectorRef.current = selector;

  const skipPlayhead = useRef(opts?.skipPlayhead ?? true);
  skipPlayhead.current = opts?.skipPlayhead ?? true;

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
      // ~10Hz SET_PLAYHEAD cascade during playback. Selectors that DO depend on
      // the playhead (selectPlayheadTime / selectClipAtPlayhead) must opt out of
      // the skip (pass { skipPlayhead: false }).
      { skipPlayhead: skipPlayhead.current },
    );

    return unsubscribe;
  }, [store]);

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
  return useCallback((command: EditorCommand, opts?: { skipHistory?: boolean }) => {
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