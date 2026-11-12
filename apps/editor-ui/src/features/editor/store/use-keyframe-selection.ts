"use client";

/**
 * Unified keyframe selection model (spec §B — "one selection model").
 *
 * Module-singleton + useSyncExternalStore (same pattern as the keyframe
 * store) so timeline lanes, graph editor, and property rows all share one
 * source of truth without React context plumbing.
 *
 * Selection supports single AND multi-select (Set semantics); multi-drag,
 * copy, delete and interpolation changes all operate on this list, which
 * keeps future features working against one shape:
 *
 *   KeyframeRef { clipId, property, keyframeId }
 */

import { useSyncExternalStore, useCallback } from "react";

export interface KeyframeRef {
  clipId: string;
  /** Canonical property path ("opacity", "effect.blur_1.bluriness", ...). */
  property: string;
  keyframeId: string;
}

let _selected: KeyframeRef[] = [];
let _selectedProperty: string | null = null;
const _listeners = new Set<() => void>();

function emit() {
  for (const l of _listeners) l();
}

function subscribe(l: () => void): () => void {
  _listeners.add(l);
  return () => _listeners.delete(l);
}

function sameRef(a: KeyframeRef, b: KeyframeRef): boolean {
  return a.clipId === b.clipId && a.property === b.property && a.keyframeId === b.keyframeId;
}

export function useKeyframeSelection() {
  const selected = useSyncExternalStore(subscribe, () => _selected, () => _selected);
  const selectedProperty = useSyncExternalStore(
    subscribe,
    () => _selectedProperty,
    () => _selectedProperty
  );

  const selectProperty = useCallback((property: string | null) => {
    _selectedProperty = property;
    emit();
  }, []);

  /** Select exactly one keyframe (replaces selection). */
  const selectKeyframe = useCallback((ref: KeyframeRef | null) => {
    _selected = ref ? [ref] : [];
    _selectedProperty = ref?.property ?? null;
    emit();
  }, []);

  /** Toggle one keyframe inside a multi-selection. */
  const toggleKeyframeSelection = useCallback((ref: KeyframeRef) => {
    const exists = _selected.some((r) => sameRef(r, ref));
    _selected = exists ? _selected.filter((r) => !sameRef(r, ref)) : [..._selected, ref];
    _selectedProperty = ref.property;
    emit();
  }, []);

  /** Select ALL keyframes on one property (shift-click lane header etc.). */
  const selectAllOnProperty = useCallback((clipId: string, property: string, keyframeIds: string[]) => {
    _selected = keyframeIds.map((keyframeId) => ({ clipId, property, keyframeId }));
    _selectedProperty = property;
    emit();
  }, []);

  const clearSelection = useCallback(() => {
    _selected = [];
    // Keep property identity only while something is selected; otherwise the
    // keyframe panel highlights a lane with no selection.
    _selectedProperty = null;
    emit();
  }, []);

  const isSelected = useCallback(
    (ref: KeyframeRef) => _selected.some((r) => sameRef(r, ref)),
    []
  );

  return {
    selected,
    selectedProperty,
    isSelected,
    selectProperty,
    selectKeyframe,
    toggleKeyframeSelection,
    selectAllOnProperty,
    clearSelection,
  };
}

/* ──────────────────────────────────────────────────────────────────────────────
 * Panel focus requests — "open the Keyframe Panel on this property NOW".
 *
 * Fired by every stopwatch/keyframe button across the app (effect panels,
 * transform rows). The panel host (Transition/Keyframes tabs) listens and
 * switches to the Keyframes tab; the panel then focuses the requested
 * property's lane. This is what makes:
 *
 *   click ◆ beside Bluriness  →  Keyframe Panel opens, Gaussian Blur /
 *                                Bluriness lane visible at the playhead
 * ────────────────────────────────────────────────────────────────────────────── */

export interface KeyframePanelFocus {
  clipId: string;
  property: string;
  /** Monotonic counter so repeat clicks re-trigger even for same property. */
  seq: number;
}

let _focus: KeyframePanelFocus | null = null;
let _focusSeq = 0;

/** Fire-and-forget: open the Keyframe Panel focused on this property. */
export function requestKeyframePanelFocus(clipId: string, property: string): void {
  _focus = { clipId, property, seq: ++_focusSeq };
  emit();
}

/** Consume the current focus request (hook). */
export function useKeyframePanelFocus(): KeyframePanelFocus | null {
  return useSyncExternalStore(subscribe, () => _focus, () => _focus);
}
