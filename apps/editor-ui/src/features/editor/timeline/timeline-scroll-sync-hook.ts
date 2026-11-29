/**
 * timeline-scroll-sync-hook.ts
 *
 * Encapsulates timeline viewport scrolling behaviors:
 * 1. Playhead anchor preservation across zoom updates
 * 2. Playhead auto-follow during playback
 * 3. Track-header vertical scroll synchronization
 * 4. Native horizontal scroll sync with external store
 * 5. Single-axis mouse wheel scroll lock
 */

import { useEffect, useRef } from "react";
import { engineStore } from "../engine/engine-core";
import { zoomToPixelsPerMs } from "../engine/time-scale";
import { timelineScrollSync } from "./scroll-sync";

interface ScrollSyncParams {
  timelineRef: React.RefObject<HTMLDivElement | null>;
  trackHeadersRef: React.RefObject<HTMLDivElement | null>;
  zoom: number;
  tracks: unknown[];
  segmentHeights: Record<string, number>;
}

export function useTimelineScrollSync({
  timelineRef,
  trackHeadersRef,
  zoom,
  tracks,
  segmentHeights,
}: ScrollSyncParams) {
  const scrollLeftRef = useRef(0);
  const prevZoomRef = useRef(zoom);

  // 1. Anchor scroll to playhead when zoom changes
  useEffect(() => {
    const prevZoom = prevZoomRef.current;
    const tlRef = timelineRef.current;
    if (!tlRef || prevZoom === zoom) return;

    const prevPpm = zoomToPixelsPerMs(prevZoom > 0 ? prevZoom : 0.1);
    const newPpm = zoomToPixelsPerMs(zoom > 0 ? zoom : 0.1);
    if (prevPpm === newPpm) {
      prevZoomRef.current = zoom;
      return;
    }

    const anchorMs = (tlRef.scrollLeft + tlRef.clientWidth / 2) / prevPpm;
    const newScrollLeft = Math.max(0, anchorMs * newPpm - tlRef.clientWidth / 2);

    tlRef.scrollLeft = newScrollLeft;
    timelineScrollSync.set(tlRef.scrollLeft);
    prevZoomRef.current = zoom;
  }, [zoom, timelineRef]);

  // 2. Auto-scroll to follow playhead during playback
  useEffect(() => {
    const unsub = engineStore.subscribe((state) => {
      const tlRef = timelineRef.current;
      if (!tlRef) return;

      const isPlaying = state.ui?.isPlaying ?? false;
      if (!isPlaying) return;

      const timeMs = state.ui?.playheadTime ?? 0;
      const z = state.ui?.zoom ?? 0.1;
      const ppm = zoomToPixelsPerMs(z > 0 ? z : 0.1);
      const playheadPx = timeMs * ppm;

      const visibleLeft = tlRef.scrollLeft;
      const visibleWidth = tlRef.clientWidth;
      const triggerLeft = visibleLeft + visibleWidth * 0.75;

      if (playheadPx > triggerLeft) {
        const newScrollLeft = Math.max(0, playheadPx - visibleWidth * 0.25);
        tlRef.scrollLeft = newScrollLeft;
        timelineScrollSync.set(tlRef.scrollLeft);
      }
    });
    return unsub;
  }, [timelineRef]);

  // 3. Sync track headers' scrollTop with timeline content's scrollTop
  useEffect(() => {
    const tl = timelineRef.current;
    const th = trackHeadersRef.current;
    if (!tl || !th) return;
    let rafId: number | null = null;
    const ensureHeights = () => {
      const thInner = th.firstElementChild as HTMLElement | null;
      if (thInner && Math.abs(thInner.scrollHeight - tl.scrollHeight) > 2) {
        thInner.style.minHeight = `${tl.scrollHeight}px`;
      }
    };
    const apply = () => {
      rafId = null;
      ensureHeights();
      if (th.scrollTop !== tl.scrollTop) {
        th.scrollTop = tl.scrollTop;
      }
    };
    const onNativeScroll = () => {
      if (rafId === null) rafId = requestAnimationFrame(apply);
    };
    ensureHeights();
    apply();
    const ro = new ResizeObserver(() => ensureHeights());
    ro.observe(tl);
    if (th.firstElementChild) ro.observe(th.firstElementChild as Element);
    tl.addEventListener("scroll", onNativeScroll, { passive: true });
    return () => {
      tl.removeEventListener("scroll", onNativeScroll);
      ro.disconnect();
      if (rafId !== null) cancelAnimationFrame(rafId);
    };
  }, [tracks, segmentHeights, timelineRef, trackHeadersRef]);

  // 4. Horizontal scroll: native listener + external store sync
  useEffect(() => {
    const el = timelineRef.current;
    if (!el) return;
    scrollLeftRef.current = el.scrollLeft;
    timelineScrollSync.set(el.scrollLeft);
    const onNativeScroll = () => {
      scrollLeftRef.current = el.scrollLeft;
      timelineScrollSync.set(el.scrollLeft);
    };
    el.addEventListener("scroll", onNativeScroll, { passive: true });
    return () => {
      el.removeEventListener("scroll", onNativeScroll);
    };
  }, [timelineRef]);

  // 5. Lock wheel scroll to dominant axis
  useEffect(() => {
    const el = timelineRef.current;
    if (!el) return;
    const onWheelLock = (e: WheelEvent) => {
      const absX = Math.abs(e.deltaX);
      const absY = Math.abs(e.deltaY);
      if (absX > 0 && absY > 0) {
        // Scroll the axis the user actually moved; the old code applied the
        // *other* delta, so a diagonal wheel gesture scrolled backwards.
        if (absX >= absY) {
          e.preventDefault();
          el.scrollLeft += e.deltaX;
        } else {
          e.preventDefault();
          el.scrollTop += e.deltaY;
        }
      }
    };
    el.addEventListener("wheel", onWheelLock, { passive: false });
    return () => {
      el.removeEventListener("wheel", onWheelLock);
    };
  }, [timelineRef]);

  return { scrollLeftRef };
}
