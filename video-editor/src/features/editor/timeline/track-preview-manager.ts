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
  /** "V3" label + order for commit */
  identity: { name: string; order: number } | null;
  source: PreviewSource | null;
  payload: PreviewPayload | null;
  /** helper so caller can avoid recomputing */
  trackGroup: "video";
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

  show(identity: { name: string; order: number }, source: PreviewSource) {
    if (this.collapseTimer) {
      clearTimeout(this.collapseTimer);
      this.collapseTimer = null;
    }
    if (this.state.active && this.state.identity?.name === identity.name && this.state.source === source) return;
    this.state = {
      active: true,
      collapsing: false,
      identity,
      source,
      payload: this.state.payload,
      trackGroup: "video",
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
    if (
      prev &&
      prev.name === payload.name &&
      prev.type === payload.type &&
      prev.durationMs === payload.durationMs &&
      prev.timeMs === payload.timeMs &&
      prev.widthPx === payload.widthPx &&
      prev.x === payload.x
    ) return;
    this.state = { ...this.state, payload };
    if (this.state.active) this.notify();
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
        trackGroup: "video",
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
      trackGroup: "video",
    };
    this.notify();
  }

  /** Visible means either actively open or mid-collapse exit animation */
  isVisible(s: TrackPreviewState) {
    return s.active || s.collapsing;
  }
}

export const trackPreviewManager = new TrackPreviewManagerImpl();

export function useTrackPreview(): TrackPreviewState {
  return useSyncExternalStore(
    trackPreviewManager.subscribe,
    trackPreviewManager.getSnapshot,
    trackPreviewManager.getSnapshot,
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
