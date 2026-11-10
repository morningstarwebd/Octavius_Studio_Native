"use client";

import { useSyncExternalStore, useCallback } from "react";

export type PreviewSource = "external" | "internal";
export type PreviewPayload = {
  name: string;
  type: string;
  /** seconds → ms in render, but keep as provided (dragData stores seconds) */
  durationMs: number;
  /** timeline time the ghost rect starts (ms) */
  timeMs: number;
  /** ghost width/position already scaled by pixelsPerMs at the call site */
  widthPx: number;
  x: number;
};

export type TrackPreviewState = {
  active: boolean;
  collapsing: boolean;
  /** "V3" / "A2" label + order for commit */
  identity: { name: string; order: number } | null;
  source: PreviewSource | null;
  payload: PreviewPayload | null;
  /** which group the ghost commits into — video stack top (upward) or audio stack bottom (downward) */
  trackGroup: "video" | "audio";
  /**
   * An eligible drag of a video-group or audio-group item is in progress.
   * The affordance lane renders quietly during eligibility (borderless
   * dashed strip labeled "Drop here to create new track"); it becomes
   * `active` only when the affordance itself is hovered (drop-target
   * commit). `null` once the drag commit/cancel completes.
   */
  affordance: "video" | "audio" | null;
};

type Listener = () => void;

class TrackPreviewManagerImpl {
  private state: TrackPreviewState = {
    active: false,
    collapsing: false,
    identity: null,
    source: null,
    payload: null,
    trackGroup: "video",
    affordance: null,
  };
  private listeners = new Set<Listener>();
  private collapseTimer: ReturnType<typeof setTimeout> | null = null;
  notify() {
    for (const l of this.listeners) l();
  }
  subscribe = (listener: Listener) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };
  getSnapshot = (): TrackPreviewState => this.state;

  /** Open the affordance while an eligible video/audio drag is in flight — idempotent. */
  setAffordance(kind: "video" | "audio"): void {
    if (this.state.affordance === kind && this.state.active === false) return;
    this.state = { ...this.state, affordance: kind };
    this.notify();
  }

  /** Close the affordance (drag committed, cancelled or left the timeline). */
  clearAffordance(): void {
    if (this.state.affordance === null && !this.state.collapsing && !this.state.active) return;
    this.state = { ...this.state, affordance: null };
    this.notify();
  }

  show(identity: { name: string; order: number }, source: PreviewSource, kind: "video" | "audio" = "video") {
    if (this.collapseTimer) {
      clearTimeout(this.collapseTimer);
      this.collapseTimer = null;
    }
    if (this.state.active && this.state.identity?.name === identity.name && this.state.source === source && this.state.trackGroup === kind) return;
    this.state = {
      active: true,
      collapsing: false,
      identity,
      source,
      payload: this.state.payload,
      trackGroup: kind,
      affordance: this.state.affordance,
    };
    this.notify();
  }

  updatePayload(partial: Partial<PreviewPayload> | PreviewPayload) {
    const payload: PreviewPayload = {
      name: "Media",
      type: "video",
      durationMs: 5000,
      timeMs: 0,
      widthPx: 100,
      x: 0,
      ...(this.state.payload ?? {}),
      ...partial,
    } as PreviewPayload;
    const prev = this.state.payload;
    // Round to whole pixels — sub-pixel jitter is invisible but forces a
    // full track-layer re-render on every pointer event.
    const next: PreviewPayload = {
      ...payload,
      timeMs: Math.round(payload.timeMs),
      x: Math.round(payload.x),
      widthPx: Math.round(payload.widthPx),
    };
    if (
      prev &&
      prev.name === next.name &&
      prev.type === next.type &&
      prev.durationMs === next.durationMs &&
      prev.timeMs === next.timeMs &&
      prev.widthPx === next.widthPx &&
      prev.x === next.x
    ) return;
    this.state = { ...this.state, payload: next };
    // Notify on material change even when the preview target is not armed —
    // the in-lane drop shadow follows the pointer through this channel.
    this.notify();
  }

  collapse() {
    if (!this.state.active && !this.state.collapsing) return;
    if (this.collapseTimer) clearTimeout(this.collapseTimer);
    this.state = { ...this.state, active: false, collapsing: true };
    this.notify();
    this.collapseTimer = setTimeout(() => {
      this.collapseTimer = null;
      this.state = {
        active: false,
        collapsing: false,
        identity: null,
        source: null,
        payload: null,
        trackGroup: this.state.trackGroup,
        affordance: null,
      };
      this.notify();
    }, 170);
  }

  commit() {
    if (this.collapseTimer) {
      clearTimeout(this.collapseTimer);
      this.collapseTimer = null;
    }
    this.state = {
      active: false,
      collapsing: false,
      identity: null,
      source: null,
      payload: null,
      trackGroup: this.state.trackGroup,
      affordance: null,
    };
    this.notify();
  }

  /** Visible means either actively open or mid-collapse exit animation */
  isVisible(s: TrackPreviewState) {
    return s.active || s.collapsing;
  }
}

export const trackPreviewManager = new TrackPreviewManagerImpl();

export type TrackPreviewSnapshot = TrackPreviewState;

/**
 * Non-payload view of the preview state — identity, group, collapse/arm
 * flags. Changes only at drag open/arm/collapse moments, never per payload
 * pixel, so subscribing to it does not repaint the timeline at pointer rate.
 */
export type TrackPreviewNonPayload = Pick<
  TrackPreviewState,
  "active" | "collapsing" | "trackGroup" | "affordance" | "identity"
>;

let lastNonPayload: TrackPreviewNonPayload | null = null;

function computeNonPayload(s: TrackPreviewState): TrackPreviewNonPayload {
  if (
    lastNonPayload &&
    lastNonPayload.active === s.active &&
    lastNonPayload.collapsing === s.collapsing &&
    lastNonPayload.affordance === s.affordance &&
    lastNonPayload.trackGroup === s.trackGroup &&
    lastNonPayload.identity === s.identity
  ) {
    return lastNonPayload;
  }
  lastNonPayload = {
    active: s.active,
    collapsing: s.collapsing,
    affordance: s.affordance,
    trackGroup: s.trackGroup,
    identity: s.identity,
  };
  return lastNonPayload;
}

export function useTrackPreview(): TrackPreviewState {
  return useSyncExternalStore(
    trackPreviewManager.subscribe,
    trackPreviewManager.getSnapshot,
    trackPreviewManager.getSnapshot,
  );
}

/**
 * Subscribe to the preview state without the payload — the whole timeline
 * uses this so per-pixel pointer moves during a drag do NOT repaint the
 * canvas/ruler/headers/clips. Only the strip lane and the in-lane ghost
 * subscribe to the full payload at pointer rate.
 */
export function useTrackPreviewNonPayload(): TrackPreviewNonPayload {
  return useSyncExternalStore(
    trackPreviewManager.subscribe,
    () => computeNonPayload(trackPreviewManager.getSnapshot()),
    () => (lastNonPayload ?? computeNonPayload(trackPreviewManager.getSnapshot())),
  );
}

export function useTrackPreviewActions() {
  const show = useCallback((identity: { name: string; order: number }, source: PreviewSource) => {
    trackPreviewManager.show(identity, source);
  }, []);
  const updatePayload = useCallback((p: Partial<PreviewPayload>) => {
    trackPreviewManager.updatePayload(p);
  }, []);
  const collapse = useCallback(() => trackPreviewManager.collapse(), []);
  const commit = useCallback(() => trackPreviewManager.commit(), []);
  return { show, updatePayload, collapse, commit };
}
