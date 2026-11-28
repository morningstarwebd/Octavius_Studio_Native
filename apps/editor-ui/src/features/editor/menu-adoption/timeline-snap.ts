"use client";

/** Single shared authority for timeline snapping (menu + header button). */

import { useSyncExternalStore } from "react";

let enabled = true;
const listeners = new Set<() => void>();

export function getTimelineSnap(): boolean { return enabled; }
export function setTimelineSnap(next: boolean | ((prev: boolean) => boolean)): void {
  const value = typeof next === "function" ? next(enabled) : next;
  if (value === enabled) return;
  enabled = value;
  listeners.forEach((l) => l());
}
export function subscribeTimelineSnap(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}
export function useTimelineSnap(): [boolean, (v: boolean | ((prev: boolean) => boolean)) => void] {
  return [useSyncExternalStore(subscribeTimelineSnap, getTimelineSnap, () => true), setTimelineSnap];
}
