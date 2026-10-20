"use client";

import { useCallback, useMemo } from "react";
import { engineStore } from "../engine/engine-core";
import { rippleDelete } from "../engine/commands";
import { planRippleDelete, shouldConfirmRippleDelete } from "../engine/ripple-delete";
import type { Interval } from "../engine/ripple-delete/intervals";
import { dispatchEditorCommand } from "../bridge/dispatch-facade";

export function useRippleDelete() {
  const canRippleDelete = useCallback(() => {
    const state = engineStore.getState();
    const sel = state.ui.selection ?? [];
    const markIn = state.ui.markIn;
    const markOut = state.ui.markOut;
    if (markIn != null && markOut != null && markIn !== markOut) return true;
    return sel.length > 0;
  }, []);

  const preview = useCallback((regions?: Interval[], scope?: { mode: "all-unlocked" } | { mode: "selected-tracks"; trackIds: string[] }) => {
    const state = engineStore.getState();
    let r = regions;
    if (!r) {
      const markIn = state.ui.markIn;
      const markOut = state.ui.markOut;
      if (markIn != null && markOut != null && markIn !== markOut) {
        r = [{ from: Math.min(markIn, markOut), to: Math.max(markIn, markOut) }];
      } else {
        const sel = state.ui.selection ?? [];
        r = sel.map((id) => state.clips[id]).filter(Boolean).map((c) => ({ from: (c as { display: { from: number; to: number } }).display.from, to: (c as { display: { from: number; to: number } }).display.to }));
      }
    }
    const s = scope ?? { mode: "all-unlocked" as const };
    return planRippleDelete(state, { regions: r ?? [], scope: s, preserveLinkedSync: true });
  }, []);

  const execute = useCallback(
    (regions?: Interval[], scope?: { mode: "all-unlocked" } | { mode: "selected-tracks"; trackIds: string[] }) => {
      const state = engineStore.getState();
      let r = regions;
      if (!r) {
        const markIn = state.ui.markIn;
        const markOut = state.ui.markOut;
        if (markIn != null && markOut != null && markIn !== markOut) {
          r = [{ from: Math.min(markIn, markOut), to: Math.max(markIn, markOut) }];
        } else {
          const sel = state.ui.selection ?? [];
          r = sel.map((id) => state.clips[id]).filter(Boolean).map((c) => ({ from: (c as { display: { from: number; to: number } }).display.from, to: (c as { display: { from: number; to: number } }).display.to }));
        }
      }
      if (!r || r.length === 0) return { ok: false as const, error: "No deletion target" };
      const s = scope ?? { mode: "all-unlocked" as const };
      const plan = planRippleDelete(state, { regions: r, scope: s, preserveLinkedSync: true });
      if (!plan.valid) return { ok: false as const, error: plan.validationErrors.join("; ") };
      const needsConfirm = shouldConfirmRippleDelete(plan);
      // Caller can check needsConfirm before dispatching
      void dispatchEditorCommand(rippleDelete(r, s, { preserveLinkedSync: true }));
      return { ok: true as const, plan, needsConfirm };
    },
    []
  );

  const impactPolicy = useMemo(() => shouldConfirmRippleDelete, []);

  return { canRippleDelete, preview, execute, shouldConfirm: shouldConfirmRippleDelete };
}
