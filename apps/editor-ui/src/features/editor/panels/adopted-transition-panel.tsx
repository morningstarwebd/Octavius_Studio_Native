"use client";

/**
 * adopted-transition-panel.tsx
 * ───────────────────────────
 * The Adopted Transitions browser (FINAL_PLAN_FOR_INTEGRATION.md Phase 4):
 * FilmCraft donor transitions beside the existing Transitions tab. Only
 * "ready" and "partial" rows are applicable — "pending-kernel" rows are
 * visibly disabled with the reason, never silently substituted.
 *
 * Apply reuses the engine's APPLY_TRANSITION command with the same guards
 * as the Transitions tab (same track, duplicate, overlap, handles) and the
 * same stored-verification. Ready/partial rows whose host kind has a panel
 * def seed typed default params; kinds without a panel def (e.g. star)
 * apply duration-only params because their kernels consume nothing else.
 */

import React, { useState, useCallback, useMemo } from "react";
import { Search } from "lucide-react";

import { toast } from "sonner";
import { cn } from "@/lib/utils";
import { isNativeShell } from "../bridge/native-event-bridge";
import { pvLog, pvWarn } from "../bridge/preview-diag";
import {
  useEngineSelector,
  useEngineDispatch,
} from "../engine/engine-provider";
import { selectActiveClip, selectClipAtPlayhead } from "../engine/selectors";
import { applyTransition, setSelection } from "../engine/commands";
import { engineStore, type Clip, type TransitionPlacement } from "../engine/engine-core";
import { transitionIntervalMs, resolveVisualTransitionTarget, isVisualTransitionTarget } from "../engine/engine-core";
import {
  computeAvailableOutgoingHandle,
  computeAvailableIncomingHandle,
} from "../engine/transition-overlap";
import {
  getTransitionDef,
} from "../data/video-transitions";
import { defaultTransitionParams } from "../transitions/params";
import {
  ADOPTED_TRANSITIONS,
  ADOPTED_TRANSITION_GROUPS,
  type AdoptedTransitionDef,
} from "../data/adopted-transitions";

/**
 * Wait for the transition to appear in the ENGINE store.
 *
 * WHY THIS IS NOT A SYNCHRONOUS READ
 * ----------------------------------
 * In the native shell the APPLY_TRANSITION command is forwarded to the
 * Rust engine, and the TypeScript store is updated from the engine's
 * snapshot AFTER the dispatch returns. A synchronous read of
 * `engineStore.getState().transitions` therefore ALWAYS said "not stored",
 * and the panel reported "The reducer did not store this transition" for
 * every apply that had actually worked.
 *
 * So the verification waits for the store to catch up - which is the NATIVE
 * store, because in the native shell that store is a mirror of the Rust
 * engine's project. The wait is bounded: when the engine genuinely declines
 * the transition (same track, a duplicate, an overlap, a missing handle) the
 * store never changes and the check reports the decline.
 */
function waitForStoredTransition(
  outgoingClipId: string,
  incomingClipId: string | null | undefined,
  placement: TransitionPlacement,
  timeoutMs = 1500,
): Promise<boolean> {
  const isStored = () =>
    Object.values(engineStore.getState().transitions).some(
      (tr) =>
        tr.outgoingClipId === outgoingClipId &&
        tr.incomingClipId === incomingClipId &&
        tr.placement === placement,
    );
  if (isStored()) return Promise.resolve(true);
  return new Promise((resolve) => {
    let settled = false;
    let unsub: () => void = () => {};
    let timer: ReturnType<typeof setTimeout> | undefined;
    const finish = (ok: boolean) => {
      if (settled) return;
      settled = true;
      if (timer !== undefined) clearTimeout(timer);
      unsub();
      resolve(ok);
    };
    unsub = engineStore.subscribe(() => {
      if (isStored()) finish(true);
    });
    timer = setTimeout(() => finish(isStored()), timeoutMs);
  });
}

const STATUS_BADGE: Record<AdoptedTransitionDef["status"], { label: string; className: string }> = {
  ready: { label: "Ready", className: "text-emerald-400 border-emerald-400/30" },
  partial: { label: "Approx", className: "text-amber-400 border-amber-400/30" },
  "pending-kernel": { label: "Pending", className: "text-muted-foreground border-border" },
};

const AdoptedRow: React.FC<{
  entry: AdoptedTransitionDef;
  onApply: (entry: AdoptedTransitionDef) => void;
  canApply: boolean;
}> = ({ entry, onApply, canApply }) => {
  const applicable = entry.status !== "pending-kernel" && canApply;
  return (
    <div
      className={cn(
        "group flex items-center gap-2 px-2.5 py-1.5 rounded select-none",
        applicable ? "cursor-pointer hover:bg-white/8 transition-colors" : "opacity-60",
      )}
      title={entry.note}
      onClick={() => {
        if (applicable) onApply(entry);
      }}
    >
      <span className="text-[10px] text-foreground/90 truncate flex-1 leading-tight">
        {entry.name}
      </span>
      <span
        className={cn(
          "text-[8px] shrink-0 border rounded px-1 py-px",
          STATUS_BADGE[entry.status].className,
        )}
      >
        {STATUS_BADGE[entry.status].label}
      </span>
    </div>
  );
};

export const AdoptedTransitionBrowser: React.FC = () => {
  const [search, setSearch] = useState("");
  const activeClip = useEngineSelector(selectActiveClip);
  const playheadClip = useEngineSelector(selectClipAtPlayhead, { skipPlayhead: false });
  // PREVIEW_FIX Phase 6: prefer the selected clip only when it is visual —
  // a selected audio clip must never capture a video transition.
  const targetClip = resolveVisualTransitionTarget(activeClip, playheadClip);
  const dispatch = useEngineDispatch();

  const handleApply = useCallback(
    async (entry: AdoptedTransitionDef) => {
      if (entry.status === "pending-kernel" || !entry.hostKind) return;
      if (!targetClip) {
        toast.error("Select a video clip", { description: "Video transitions can only be applied to video or image clips." });
        return;
      }
      if (isNativeShell()) {
        pvLog(`adopted-apply donor=${entry.donorId} host=${entry.hostKind} status=${entry.status} target=${targetClip.id} type=${targetClip.type} track=${targetClip.trackId} (active=${activeClip?.id ?? "none"}:${activeClip?.type ?? "-"} playhead=${playheadClip?.id ?? "none"}:${playheadClip?.type ?? "-"})`);
      }
      const state = engineStore.getState();
      const clip = state.clips[targetClip.id] as Clip | undefined;
      if (!clip) return;

      // Next adjacent clip on the same track → BETWEEN, else OUT fade.
      const next =
        (Object.values(state.clips) as Clip[])
          .filter((c) => c.trackId === clip.trackId && c.id !== clip.id)
          .sort((a, b) => a.display.from - b.display.from)
          .find((c) => c.display.from >= clip.display.to - 1) ?? null;
      const outgoingClipId = clip.id;
      const incomingClipId = next ? next.id : null;
      if (next && next.trackId !== clip.trackId) return;
      // PREVIEW_FIX Phase 6 — the neighbour must be visual too.
      if (next && !isVisualTransitionTarget(next)) {
        toast.error("Select a video clip", { description: "Video transitions can only be applied to video or image clips." });
        return;
      }
      const effectivePlacement: TransitionPlacement = incomingClipId ? "BETWEEN" : "OUT";

      const duplicate = Object.values(state.transitions).some(
        (tr) =>
          tr.outgoingClipId === outgoingClipId &&
          tr.incomingClipId === incomingClipId &&
          tr.placement === effectivePlacement,
      );
      if (duplicate) {
        toast.info("Transition already exists", {
          description: "A transition is already applied here.",
        });
        return;
      }

      const durationMs = entry.defaultDurationMs ?? 500;
      const newInterval = transitionIntervalMs(
        effectivePlacement,
        "center",
        durationMs,
        clip,
        next ?? undefined,
      );
      const overlap = Object.values(state.transitions).some((tr) => {
        const shares =
          tr.outgoingClipId === outgoingClipId ||
          tr.incomingClipId === outgoingClipId ||
          (incomingClipId != null &&
            (tr.outgoingClipId === incomingClipId || tr.incomingClipId === incomingClipId));
        if (!shares) return false;
        const oo = state.clips[tr.outgoingClipId];
        if (!oo) return false;
        const oi = tr.incomingClipId ? state.clips[tr.incomingClipId] : null;
        const other = transitionIntervalMs(
          tr.placement,
          tr.alignment,
          tr.durationMs,
          oo as Clip,
          (oi as Clip | undefined) ?? undefined,
        );
        return newInterval.start < other.end && other.start < newInterval.end;
      });
      if (overlap) {
        toast.error("Cannot apply transition", {
          description: "This overlaps with an existing transition on the same clips.",
        });
        return;
      }

      const leftHandleMs = computeAvailableOutgoingHandle(clip);
      const rightHandleMs = next ? computeAvailableIncomingHandle(next) : 0;
      const clipMs = clip.display.to - clip.display.from;
      const maxDuration =
        effectivePlacement === "OUT"
          ? Math.min(durationMs, clipMs)
          : Math.min(
              durationMs,
              2 * Math.min(leftHandleMs > 0 ? leftHandleMs : clipMs, rightHandleMs > 0 ? rightHandleMs : clipMs),
            );
      if (maxDuration <= 0) {
        toast.error("Cannot apply transition", {
          description: "This clip has no available handles.",
        });
        return;
      }

      // Typed default params from the panel def when one exists; otherwise
      // duration-only (adopted kernels without a panel def consume no params).
      const panelDef = getTransitionDef(entry.hostKind);
      const params = panelDef ? defaultTransitionParams(panelDef) : {};
      dispatch(applyTransition(outgoingClipId, incomingClipId, entry.hostKind, durationMs, params, { placement: effectivePlacement }));

      // Verify against the ENGINE store (the native store in the native
      // shell), waiting for it to catch up with the dispatch.
      const stored = await waitForStoredTransition(
        outgoingClipId,
        incomingClipId,
        effectivePlacement,
      );
      if (stored) {
        if (isNativeShell()) {
          pvLog(`adopted-stored donor=${entry.donorId} host=${entry.hostKind} out=${outgoingClipId} in=${incomingClipId ?? "edge"} placement=${effectivePlacement} dur=${durationMs}ms`);
        }
        toast.success(`Applied ${entry.name}`, {
          description: `${(durationMs / 1000).toFixed(1)}s ${effectivePlacement.toLowerCase()} transition`,
        });
        const storedTr = Object.values(engineStore.getState().transitions).find(
          (tr) =>
            tr.outgoingClipId === outgoingClipId &&
            tr.incomingClipId === (incomingClipId ?? null) &&
            tr.placement === effectivePlacement,
        );
        if (storedTr) {
          dispatch(setSelection([storedTr.id]));
        }
      } else {
        if (isNativeShell()) {
          pvWarn(`adopted-rejected donor=${entry.donorId} host=${entry.hostKind} out=${outgoingClipId} in=${incomingClipId ?? "edge"} reason=reducer-declined (handles/overlap/visual-target?)`);
        }
        toast.error("Cannot apply transition", {
          description: "The reducer did not store this transition.",
        });
      }
    },
    [targetClip, dispatch],
  );

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    if (!q) return ADOPTED_TRANSITIONS;
    return ADOPTED_TRANSITIONS.filter(
      (t) => t.name.toLowerCase().includes(q) || t.donorId.includes(q.replace(/\s+/g, "_")),
    );
  }, [search]);

  return (
    <div className="flex flex-col h-full min-h-0">
      <div className="flex-none px-2.5 pt-2 pb-1.5">
        <div className="text-[10px] text-muted-foreground leading-snug">
          FilmCraft donor transitions. Only <span className="text-emerald-400">Ready</span> and{" "}
          <span className="text-amber-400">Approx</span> apply —{" "}
          <span className="text-muted-foreground">Pending</span> rows need their kernel first.
        </div>
        <div className="relative mt-1.5">
          <Search className="absolute left-2 top-1/2 -translate-y-1/2 w-3 h-3 text-muted-foreground" />
          <input
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Search adopted transitions"
            className="w-full h-7 pl-7 pr-2 text-[11px] bg-background border border-border rounded outline-none focus:border-foreground/30 placeholder:text-muted-foreground/60"
          />
        </div>
      </div>
      <div className="flex-1 overflow-y-auto px-1 pb-2">
        {ADOPTED_TRANSITION_GROUPS.map((group) => {
          const rows = filtered.filter((t) => t.group === group);
          if (rows.length === 0) return null;
          return (
            <div key={group} className="mb-1">
              <div className="px-2.5 pt-2 pb-0.5 text-[9px] font-medium uppercase tracking-wider text-muted-foreground">
                {group}
              </div>
              {rows.map((entry) => (
                <AdoptedRow
                  key={entry.donorId}
                  entry={entry}
                  onApply={handleApply}
                  canApply={targetClip != null}
                />
              ))}
            </div>
          );
        })}
      </div>
    </div>
  );
};
