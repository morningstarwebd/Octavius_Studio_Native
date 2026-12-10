/**
 * timeline-ripple-actions.ts
 *
 * Encapsulates timeline ripple delete actions and preview state.
 */

import { useState, useCallback, useEffect } from "react";
import { toast } from "sonner";
import { engineStore, type Project, type Clip } from "../engine/engine-core";
import { planRippleDelete, type RipplePlan } from "../engine/ripple-delete";
import { rippleDelete } from "../engine/commands";
import { rippleDeleteIntent } from "./timeline-delete-ownership";

interface UseTimelineRippleActionsParams {
  dispatch: (command: any) => void;
  selection: string[];
}

export function useTimelineRippleActions({
  dispatch,
  selection,
}: UseTimelineRippleActionsParams) {
  const [ripplePreview, setRipplePreview] = useState<RipplePlan | null>(null);
  const [rippleProject, setRippleProject] = useState<Project | null>(null);

  const doRipple = useCallback((regions: { from: number; to: number }[]) => {
    const state = engineStore.getState() as Project;
    const scope = { mode: "all-unlocked" as const };
    const plan = planRippleDelete(state, { regions, scope, preserveLinkedSync: true });
    if (!plan.valid) {
      toast.error(plan.validationErrors.join("; "));
      return;
    }
    const hasChange =
      plan.deletes.length > 0 ||
      plan.updates.size > 0 ||
      plan.creates.length > 0 ||
      plan.moves.size > 0;
    if (!hasChange) {
      if (plan.blocked.length > 0) toast.warning(plan.blocked[0].message);
      else toast.info("Nothing to ripple delete");
      return;
    }
    setRippleProject(state);
    setRipplePreview(plan);
  }, []);

  const handleRippleConfirm = useCallback(() => {
    if (!ripplePreview) return;
    const regions = ripplePreview.regions.map((r) => ({ from: r.from, to: r.to }));
    const explicit = ripplePreview.scope.explicitTrackIds;
    const scope =
      explicit.length > 0
        ? { mode: "selected-tracks" as const, trackIds: explicit }
        : { mode: "all-unlocked" as const };
    dispatch(rippleDelete(regions, scope, { preserveLinkedSync: true }));
    const secs = (ripplePreview.summary.removedMs / 1000).toFixed(1);
    toast.success(`Ripple delete complete — ${secs}s removed`);
    if (ripplePreview.blocked.length) toast.warning(ripplePreview.blocked[0].message);
    setRipplePreview(null);
    setRippleProject(null);
  }, [ripplePreview, dispatch]);

  const handleRippleCancel = useCallback(() => {
    setRipplePreview(null);
    setRippleProject(null);
  }, []);

  // Shift+Delete → canonical ripple delete
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (!rippleDeleteIntent(e.key, e.shiftKey)) return;
      const tag = (document.activeElement?.tagName ?? "").toLowerCase();
      if (
        tag === "input" ||
        tag === "textarea" ||
        (document.activeElement as HTMLElement)?.isContentEditable
      )
        return;
      e.preventDefault();
      const state = engineStore.getState();
      const sel = state.ui.selection ?? [];
      let regions: { from: number; to: number }[] = [];
      const markIn = state.ui.markIn;
      const markOut = state.ui.markOut;
      if (markIn != null && markOut != null && markIn !== markOut) {
        regions = [{ from: Math.min(markIn, markOut), to: Math.max(markIn, markOut) }];
      } else if (sel.length > 0) {
        regions = sel
          .map((id) => state.clips[id])
          .filter(Boolean)
          .map((c) => ({ from: (c as Clip).display.from, to: (c as Clip).display.to }));
      } else {
        return;
      }
      if (regions.length === 0) return;
      doRipple(regions);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [selection, doRipple]);

  return {
    ripplePreview,
    rippleProject,
    setRipplePreview,
    setRippleProject,
    doRipple,
    handleRippleConfirm,
    handleRippleCancel,
  };
}
