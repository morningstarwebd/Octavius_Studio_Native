/**
 * timeline/timeline.tsx â€” ENGINE-FIRST
 * Fixed version with proper clip rendering and tool behavior
 */

"use client";

import { useState, useCallback, useMemo, useEffect, useRef, useSyncExternalStore } from "react";
import Header from "./header";
import { Magnet, Bookmark } from "lucide-react";
import Ruler from "./ruler";
import PreviewRenderBar from "./preview-render-bar";
import { PREVIEW_RENDER_IN_TO_OUT_EVENT } from "../hooks/use-preview-render-status";
import Playhead from "./playhead";
import TrackHeaders from "./track-headers";
import TimelineMarkersLayer from "../panels/timeline-markers";
import TimelineClip from "./items/timeline-clip";
import { timelineScrollSync } from "./scroll-sync";
import { isTransitionDisabled } from "../data/video-transitions";
import { getEffectDef } from "../data/video-effects";
import { getAudioEffectDef, defaultAudioParams } from "../data/audio-effects";
import { pickApplyTargetClip } from "../utils/effect-apply-target";

import {
  useEngineSelector,
  useEngineDispatch,
  useEngineZoom,
  useEnginePlayhead,
} from "../engine/engine-provider";

/** Subscribes to live playhead â€” isolated so playhead ticks don't rerender the full Timeline */
const TimecodeDisplay = (() => {
  const Comp = () => {
    const playheadTime = useEnginePlayhead();
    const t = Math.max(0, Math.floor(playheadTime));
    const m = Math.floor(t / 60000);
    const s = Math.floor((t % 60000) / 1000);
    const ml = t % 1000;
    return (
      <div
        className="shrink-0 border-b border-[rgba(255,255,255,0.05)] bg-[#14141A] flex items-center justify-center"
        style={{ height: 28 }}
      >
        <span className="text-[10px] font-mono text-zinc-400 tracking-wider select-none">
          {`${m.toString().padStart(3, "0")}:${s.toString().padStart(2, "0")}:${ml.toString().padStart(3, "0")}`}
        </span>
      </div>
    );
  };
  return Comp;
})();

/**
 * Overlay leaf that re-renders ONLY on horizontal scroll. The scroll value
 * lives in the external scroll-sync store (see scroll-sync.ts), so scrolling
 * never touches the Timeline root â€” this wrapper and its render-prop child
 * are the only things that update, keeping scroll at browser-native speed.
 */
function ScrollAwareOverlay({ child }: {
  child: (scrollLeft: number) => React.ReactNode;
}) {
  const scrollLeft = useSyncExternalStore(
    timelineScrollSync.subscribe,
    timelineScrollSync.get,
    timelineScrollSync.get,
  );
  return <>{child(scrollLeft)}</>;
}
import {
  selectAllClips,
  selectSelection,
  selectDuration,
  selectOrderedTracks,
  selectTrackClips,
  selectNaturalEndMs,
  selectFps,
  selectTransitions,
  selectClipAtPlayhead,
} from "../engine/selectors";
import { removeTransition, updateTransition, applyTransition, addUpload as addUploadCmd, trimClipEdge } from "../engine/commands";
import { nativeContentRouter } from "../bridge/native-content-driver";
import { nativePersistenceClient } from "../bridge/native-persistence-client";
import { hydrateFromNativeProject } from "../bridge/native-authority-hydrate";
import { isNativeShell } from "../bridge/native-event-bridge";
import { showEditorNotice } from "../editor-notice";
import { preferredMediaSrc } from "../bridge/native-asset-url";
import { setSelection, setPlayhead, splitClip, moveClip, linkClips, unlinkClips, addTrack, addClip, selectClip, setClipLabel, setRotoscopePanelOpen, setPlaying, mergeClips, unmergeClip, setPlaybackRate, updateDetails, updateTransform, removeTrack, rippleDelete } from "../engine/commands";
import { planRippleDelete, shouldConfirmRippleDelete, type RipplePlan } from "../engine/ripple-delete";
import { toast } from "sonner";
import { msToPx, pxToMs, zoomToPixelsPerMs } from "../engine/time-scale";
import { driveNativeTransport } from "../player/native-transport-driver";
import { driveNativeAudio } from "../player/native-audio-driver";
import { getToolCursor } from "../utils/cursors";
import { engineStore, nanoid, newEffectId, validateClipMoveToTrack, getTrackGroup, getLinkedClipIds, createTrack, type Clip, type Project, type EditorCommand } from "../engine/engine-core";
import { snapEngine } from "../engine/subsystems/snap-engine";
import RippleDeletePreviewPanel from "../panels/ripple-delete-preview-panel";
import { computeTrackForwardSelection } from "../engine/track-select";
import { getDragData, setDragData, clearDragData } from "@/components/shared/drag-data";
import { applyMediaDropEffect, parseJsonRecord, readMediaDragPayload } from "@/components/shared/media-drop-contract";
import { placeMediaDrop, resolveMediaInsertionRange, validateFileTypeForTrack, type UploadedFile } from "@/store/upload-store";
import ClipContextMenu from "./clip-context-menu";
import AutoCutSilencePanel from "./auto-cut-silence-panel";
import { setClipboard, getClipboard } from "./clip-clipboard";
import { LABEL_COLORS } from "./clip-context-menu";
import {
  PREVIEW_TRACK_ID,
  computeNewVideoTrackIdentity,
  deriveFileTypeGroup,
  getTopVideoLaneTopY,
  hasVideoTracks,
  isVideoGroupFileType,
  shouldActivateNewTrackPreview,
} from "./new-track-drop-resolver";
import { trackPreviewManager, useTrackPreview } from "./track-preview-manager";
import { pointerMediaDragSession, type MediaPointerDropHit, type MediaDragPayload } from "../drag/pointer-media-drag";
import { NewTrackPreviewLane } from "./track-preview-lane";

const TRACK_HEIGHT = 36;
const TRACK_LABEL_WIDTH = 140;
const GROUP_SEPARATOR_HEIGHT = 4;

// Track type validation
const FILE_TYPE_TO_TRACK_GROUP: Record<string, string> = {
  video: "video",
  image: "video",
  audio: "audio",
  text: "text",
  caption: "subtitle",
  adjustment: "video",
  colormatte: "video",
  overlay: "video",
  shape: "video",
  transition: "video",
};

function getTrackGroupForFileType(fileType: string): string {
  return FILE_TYPE_TO_TRACK_GROUP[fileType] || "video";
}

// Track group hover colors â€” matches clip colors at 25% opacity for valid drag targets
const TRACK_GROUP_HOVER_COLOR: Record<string, string> = {
  video: "rgba(77, 82, 217, 0.25)",
  audio: "rgba(84, 227, 168, 0.25)",
  text: "rgba(124, 92, 255, 0.25)",
  subtitle: "rgba(163, 163, 163, 0.25)",
};

function isTrackValidForFileType(trackGroup: string, fileType: string): boolean {
  const requiredGroup = getTrackGroupForFileType(fileType);
  return trackGroup === requiredGroup;
}

// Helper to get file type from drag data
function getFileTypeFromDrag(dragData: Record<string, any> | null): string {
  if (!dragData) return "video";
  if (dragData.mediaType) return dragData.mediaType;
  if (dragData.type === "track-item") return dragData.fileType || "video";
  return dragData.type || dragData.fileType || "video";
}

function getDragPayload(e: React.DragEvent): Record<string, any> | null {
  const shared = getDragData();
  const media = readMediaDragPayload(e.dataTransfer, shared);
  if (media) {
    setDragData(media as Record<string, any>);
    return media as unknown as Record<string, any>;
  }
  const parsed = parseJsonRecord(e.dataTransfer.getData("text/plain"));
  if (parsed) {
    setDragData(parsed as Record<string, any>);
    return parsed as unknown as Record<string, any>;
  }
  return shared;
}

function getDragTiming(dragData: Record<string, any>): {
  sourceDurationMs: number;
  sourceInMs: number;
  sourceOutMs: number;
  placedDurationMs: number;
} {
  const rawDurationMs = Number(dragData.durationMs);
  const rawDurationSeconds = Number(dragData.duration);
  const rawDisplayTo = Number(dragData.display?.to);
  const sourceDurationMs = Number.isFinite(rawDurationMs) && rawDurationMs > 0
    ? rawDurationMs
    : Number.isFinite(rawDurationSeconds) && rawDurationSeconds > 0
      ? rawDurationSeconds * 1000
      : Number.isFinite(rawDisplayTo) && rawDisplayTo > 0
        ? rawDisplayTo * 1000
        : 5000;
  const resolved = resolveMediaInsertionRange(sourceDurationMs, {
    sourceInMs: dragData.sourceInMs,
    sourceOutMs: dragData.sourceOutMs,
  });
  return {
    sourceDurationMs,
    sourceInMs: resolved.sourceInMs,
    sourceOutMs: resolved.sourceOutMs,
    placedDurationMs: resolved.durationMs,
  };
}

function getTrackGroups(tracks: { id: string; type: string; group?: string; name?: string }[]) {
  const groups: { group: string; tracks: { id: string; type: string; group?: string; name?: string }[] }[] = [];
  
  const groupMap = new Map<string, { id: string; type: string; group?: string }[]>();
  
  for (const track of tracks) {
    const group = getTrackGroup(track);
    if (!groupMap.has(group)) {
      groupMap.set(group, []);
    }
    groupMap.get(group)!.push(track);
  }
  
  for (const group of ["subtitle", "text", "video", "audio"]) {
    const groupTracks = groupMap.get(group);
    if (groupTracks && groupTracks.length > 0) {
      // Visual tracks (video/text/subtitle) grow upward: reverse so V2 renders above V1
      const tracks = group === "audio" ? groupTracks : [...groupTracks].reverse();
      groups.push({ group, tracks });
    }
  }
  
  return groups;
}


const Timeline = () => {
  const dispatch = useEngineDispatch();
  const tracks = useEngineSelector(selectOrderedTracks);
  const clips = useEngineSelector(selectAllClips);
  const transitions = useEngineSelector(selectTransitions);
  const selection = useEngineSelector(selectSelection);
  const zoom = useEngineZoom();
  const sequenceDuration = useEngineSelector(selectDuration);
  const fps = useEngineSelector(selectFps) || 30;
  const [snapEnabled, setSnapEnabled] = useState(true);
  const [showRulers, setShowRulers] = useState(true);
  const [ripplePreview, setRipplePreview] = useState<RipplePlan | null>(null);
  const [rippleProject, setRippleProject] = useState<Project | null>(null);

  /** Read playhead directly from store â€” avoids subscribing Timeline to playhead ticks */
  const getPlayheadTime = useCallback(() => engineStore.getState().ui?.playheadTime ?? 0, []);
  const [segmentHeights, setSegmentHeights] = useState<Record<string, number>>({});
  const [snapGuideline, setSnapGuideline] = useState<{ x: number; visible: boolean }>({ x: 0, visible: false });
  const [snapBoundaryClipId, setSnapBoundaryClipId] = useState<string | null>(null);
  
  useEffect(() => {
    snapEngine.setEnabled(true);
  }, []);

  const doRipple = useCallback(
    (regions: { from: number; to: number }[]) => {
      const state = engineStore.getState() as Project;
      const scope = { mode: "all-unlocked" as const };
      const plan = planRippleDelete(state, { regions, scope, preserveLinkedSync: true });
      if (!plan.valid) {
        toast.error(plan.validationErrors.join("; "));
        return;
      }
      const hasChange = plan.deletes.length > 0 || plan.updates.size > 0 || plan.creates.length > 0 || plan.moves.size > 0;
      if (!hasChange) {
        if (plan.blocked.length > 0) toast.warning(plan.blocked[0].message);
        else toast.info("Nothing to ripple delete");
        return;
      }
      // Show floating preview — same plan will be used for execution (deterministic)
      setRippleProject(state);
      setRipplePreview(plan);
    },
    []
  );

  const handleRippleConfirm = useCallback(() => {
    if (!ripplePreview) return;
    const regions = ripplePreview.regions.map((r) => ({ from: r.from, to: r.to }));
    // The plan stores the RESOLVED scope (explicit/implicit/blocked track ids),
    // not the request that produced it. Reconstruct the request from the plan's
    // explicit set: a non-empty explicit set means the user scoped to specific
    // tracks; an empty one means the plan covered every unlocked track.
    // `preserveLinkedSync` re-adds the implicit linked tracks the plan already
    // accounted for, so execution is deterministic against the previewed plan.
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

  // Shift+Delete → canonical ripple delete (same operation as context menu / AI)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== "Delete" || !e.shiftKey) return;
      const tag = (document.activeElement?.tagName ?? "").toLowerCase();
      if (tag === "input" || tag === "textarea" || (document.activeElement as HTMLElement)?.isContentEditable) return;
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

  // Listen for ruler visibility toggle
  useEffect(() => {
    const handleToggleRulers = (e: CustomEvent) => setShowRulers(e.detail);
    window.addEventListener("toggle-rulers", handleToggleRulers as EventListener);
    return () => window.removeEventListener("toggle-rulers", handleToggleRulers as EventListener);
  }, []);

  // Enter → Render Previews In-to-Out (menu-bar Sequence ▸ same funnel).
  // Strictly scoped so ordinary Enter press handling is untouched: must have
  // both marks set to a range, nothing text-editable in focus, and no widget
  // (button/select) has keyboard focus. The bar/panel/hook consumes the event.
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== "Enter" || e.repeat || e.shiftKey || e.ctrlKey || e.altKey || e.metaKey) return;
      const active = document.activeElement;
      const tag = (active?.tagName ?? "").toLowerCase();
      if (active && active !== document.body &&
          (tag === "input" || tag === "textarea" || tag === "button" || tag === "select" ||
           (active as HTMLElement).isContentEditable)) return;
      const state = engineStore.getState();
      const markIn = state.ui?.markIn ?? null;
      const markOut = state.ui?.markOut ?? null;
      if (markIn == null || markOut == null || markIn === markOut) return;
      e.preventDefault();
      window.dispatchEvent(new CustomEvent(PREVIEW_RENDER_IN_TO_OUT_EVENT, {
        detail: { fromMs: Math.min(markIn, markOut), toMs: Math.max(markIn, markOut) },
      }));
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const getTrackHeight = (group: string) => segmentHeights[group] ?? 36;

  // Track-group resize: the child sends the CUMULATIVE delta from drag start
  // (rAF-coalesced); we convert to per-flush increments here. The old version
  // applied the cumulative delta against already-updated state on every event,
  // so heights compounded to the 24/72 clamp within a few pixels of dragging.
  const lastResizeDeltaRef = useRef<Record<string, number>>({});
  const handleSegmentResizeStart = useCallback((group: string) => {
    lastResizeDeltaRef.current[group] = 0;
  }, []);
  const handleSegmentResize = useCallback((group: string, deltaY: number) => {
    const lastDelta = lastResizeDeltaRef.current[group] ?? 0;
    if (deltaY === lastDelta) return;
    const increment = deltaY - lastDelta;
    lastResizeDeltaRef.current[group] = deltaY;
    setSegmentHeights(prev => {
      const current = prev[group] ?? 36;
      return { ...prev, [group]: Math.max(24, Math.min(72, current + increment)) };
    });
  }, []);

  // â”€â”€ New-track preview: presentation-layer virtual track (never in engine state while hovering)
  const previewState = useTrackPreview();
  const previewVisible = previewState.active || previewState.collapsing;

  const displayTracks = useMemo(() => {
    if (!previewVisible || !previewState.identity) return tracks;
    const vt = {
      id: PREVIEW_TRACK_ID,
      type: "video" as const,
      group: "video" as const,
      name: previewState.identity.name,
      order: previewState.identity.order,
      locked: false,
      muted: false,
      hidden: false,
      clipIds: [] as string[],
    };
    return [...tracks, vt as unknown as (typeof tracks)[number]];
  }, [tracks, previewVisible, previewState.identity]);

  // Pointer Y relative to the timeline content (same coordinate space as layout walks)
  const getPointerRelativeY = useCallback((clientY: number, timelineElement: HTMLElement): number | null => {
    const innerContainer = timelineElement.querySelector("[data-timeline-content]") as HTMLElement | null;
    let trackAreaTop: number;
    let scrollTop = 0;
    if (innerContainer) {
      const innerRect = innerContainer.getBoundingClientRect();
      trackAreaTop = innerRect.top;
      // The real vertical scroller is the timeline's own overflow-auto wrapper,
      // marked `data-timeline`. The old lookup used `.timeline-area`, a class
      // that does not exist in this tree, so `closest` returned null and
      // `scrollTop` was silently 0 — a vertically-scrolled timeline resolved
      // the wrong lane.
      const scrollContainer = timelineElement.closest("[data-timeline]") as HTMLElement | null;
      scrollTop = scrollContainer?.scrollTop ?? 0;
    } else {
      const rect = timelineElement.getBoundingClientRect();
      trackAreaTop = rect.top + 50;
    }
    return clientY - trackAreaTop + scrollTop;
  }, []);

  // UI geometry uses displayTracks (includes virtual preview when open) so lanes, hit-testing,
  // ghost and scroll height stay in lock-step. Engine-state consumers keep using `tracks`.
  const timelineInnerHeight = useMemo(() => {
    let height = 0;
    const trackGroups = getTrackGroups(displayTracks);
    for (let gi = 0; gi < trackGroups.length; gi++) {
      const { group, tracks: groupTracks } = trackGroups[gi];
      if (gi > 0) height += GROUP_SEPARATOR_HEIGHT;
      const trackHeight = segmentHeights[group] ?? 36;
      height += groupTracks.length * trackHeight;
    }
    return Math.max(height, 200);
  }, [displayTracks, segmentHeights]);

  const activeTool = useEngineSelector((state) => state.ui?.activeTool ?? "select");
  const scrollX = useEngineSelector((state) => state.ui?.scrollX ?? 0);

  const timelineRef = useRef<HTMLDivElement>(null);
  const timelineContentRef = useRef<HTMLDivElement>(null);
  const trackHeadersRef = useRef<HTMLDivElement>(null);
  // Horizontal scroll position lives in the external scroll-sync store
  // (scroll-sync.ts) â€” NOT in root state. Root re-rendering on scroll was
  // the single biggest timeline jank source. Synchronous consumers read
  // timelineScrollSync.get() inside their handlers; overlay leaves wrap in
  // <ScrollAwareOverlay>.
  const [isDraggingClip, setIsDraggingClip] = useState(false);
  const [dragClipId, setDragClipId] = useState<string | null>(null);
  const [dragStartX, setDragStartX] = useState(0);
  const [dragStartY, setDragStartY] = useState(0);
  const [dragStartTime, setDragStartTime] = useState(0);
  const [dragStartTrackId, setDragStartTrackId] = useState<string | null>(null);
  
  // Track hover state for drag and drop
  const [hoveredTrackId, setHoveredTrackId] = useState<string | null>(null);
  const [hoveredTrackGroup, setHoveredTrackGroup] = useState<string>("video");
  const [isDragOverTimeline, setIsDragOverTimeline] = useState(false);
  const [dropError, setDropError] = useState<string | null>(null);
  
  // Clip context menu state
  const [clipContextMenu, setClipContextMenu] = useState<{
    x: number;
    y: number;
    clipId: string;
    clipName: string;
    clipType: string;
    isEnabled: boolean;
    isLocked: boolean;
    isLinked: boolean;
  } | null>(null);

  // Auto Cut Silence panel state
  const [autoCutClipId, setAutoCutClipId] = useState<string | null>(null);
  const [renameTarget, setRenameTarget] = useState<{ clipId: string; name: string } | null>(null);
  const [renameValue, setRenameValue] = useState("");
  const [speedTarget, setSpeedTarget] = useState<{ clipId: string; rate: number; durationMs: number } | null>(null);
  const [speedValue, setSpeedValue] = useState(1);

  // Shared clipboard (module-level, also used by menu bar)
  const [, forceClipboardTick] = useState(0);

  // Mark In/Out range state for visual overlay
  const markIn = useEngineSelector((s) => s.ui?.markIn ?? null);
  const markOut = useEngineSelector((s) => s.ui?.markOut ?? null);

  const naturalEndMs = useEngineSelector(selectNaturalEndMs);

  // â”€â”€ Real Copy / Paste (structured, not the old name-only hack) â”€â”€
  const handleCopy = useCallback(() => {
    const cid = clipContextMenu?.clipId;
    setClipContextMenu(null);
    const ids = (selection && selection.length > 0 ? selection : cid ? [cid] : []) as string[];
    const state = engineStore.getState();
    const toCopy = ids.map(id => state.clips[id]).filter(Boolean) as Clip[];
    if (toCopy.length === 0) return;
    setClipboard(toCopy);
    // Clipboard truth lives natively (Phase 2): buffer the same EXISTING ids.
    void nativeContentRouter.copyToClipboard(toCopy.map(c => c.id)).catch((error: unknown) => {
      console.error("[timeline] native clipboard copy failed", error);
    });
    forceClipboardTick(v => v + 1);
  }, [clipContextMenu, selection]);

  const handlePaste = useCallback(() => {
    setClipContextMenu(null);
    // Phase 2 cutover: in the shell Rust performs the paste (authoritative
    // ids + selection, one undo entry); TS hydrates via get_project +
    // LOAD_PROJECT. `false` is an empty native clipboard (no-op); null is
    // off-shell (web keeps the local construction below).
    if (isNativeShell()) {
      void (async () => {
        try {
          const playhead = engineStore.getState().ui?.playheadTime ?? 0;
          const pasted = await nativeContentRouter.pasteFromClipboard(playhead);
          if (pasted === null) {
            pasteTimelineLocally();
            return;
          }
          if (!pasted) return;
          const project = await nativePersistenceClient.getProject();
          if (!project) {
            showEditorNotice("Paste applied natively but the project could not be re-read.");
            return;
          }
          await hydrateFromNativeProject(project);
        } catch (error) {
          console.error("[timeline] native paste failed", error);
          showEditorNotice(`Paste failed: ${error instanceof Error ? error.message : error}`);
        }
      })();
      return;
    }
    pasteTimelineLocally();
  }, []);

  // Web-only paste construction (off-shell path + shell-vanished fallback).
  const pasteTimelineLocally = useCallback(() => {
    const buffered = getClipboard();
    if (!buffered || buffered.length === 0) return;
    const state = engineStore.getState();
    const playhead = state.ui?.playheadTime ?? 0;
    const minFrom = Math.min(...buffered.map(c => c.display.from));
    const newIds: string[] = [];
    // SAME objects feed both stores (D1): collect while applying locally.
    const nativeCmds: EditorCommand[] = [];
    engineStore.beginBatch();
    for (const src of buffered) {
      const newId = nanoid();
      const offset = playhead - minFrom;
      const newFrom = Math.max(0, src.display.from + offset);
      const dur = src.display.to - src.display.from;
      const newTo = newFrom + dur;
      const clip: Clip = {
        ...JSON.parse(JSON.stringify(src)),
        id: newId,
        display: { from: newFrom, to: newTo },
        linkGroupId: undefined as any,
      } as Clip;
      const cmd = addClip(clip, src.trackId);
      // DELIBERATELY direct: this is the LOCAL half of the hand-rolled native
      // batch mirror below (one native undo entry). Routing it through the
      // facade would mirror every ADD_CLIP outside that batch, and the native
      // reducer declines an ADD_CLIP whose lane does not exist yet.
      engineStore.dispatch(cmd);
      nativeCmds.push(cmd);
      newIds.push(newId);
    }
    engineStore.endBatch("Paste clips");
    const selectCmd = newIds.length ? setSelection(newIds) : null;
    if (selectCmd) engineStore.dispatch(selectCmd);
    // Native mirror in ONE undo entry (batch contract). Off-shell every leg
    // resolves null. On failure cancel with restore=true and report (Lock 7).
    void (async () => {
      try {
        await nativeContentRouter.batchBegin();
        for (const cmd of nativeCmds) await nativeContentRouter.dispatch(cmd);
        if (selectCmd) await nativeContentRouter.dispatch(selectCmd);
        await nativeContentRouter.batchEnd();
      } catch (error) {
        try { await nativeContentRouter.batchCancel(true); } catch { /* ignore */ }
        console.error("[timeline] native paste mirror failed; rolled back natively", error);
      }
    })();
  }, []);

  const handleCut = useCallback(() => {
    const cid = clipContextMenu?.clipId;
    const ids = (selection && selection.length > 0 ? selection : cid ? [cid] : []) as string[];
    const state = engineStore.getState();
    const toCopy = ids.map(id => state.clips[id]).filter(Boolean) as Clip[];
    if (toCopy.length === 0) { setClipContextMenu(null); return; }
    setClipboard(toCopy);
    void nativeContentRouter.copyToClipboard(toCopy.map(c => c.id)).catch((error: unknown) => {
      console.error("[timeline] native clipboard cut-copy failed", error);
    });
    forceClipboardTick(v => v + 1);
    setClipContextMenu(null);
    // Lock 1: cut commit through the facade.
    dispatch({ type: "DELETE_CLIP", payload: { clipIds: ids } });
  }, [clipContextMenu, selection]);

  // Group/Ungroup â€” works for any clip types when >=2 selected, via same linkGroupId
  const handleGroup = useCallback(() => {
    setClipContextMenu(null);
    const ids = (selection && selection.length > 0 ? selection : []) as string[];
    if (ids.length < 2) return;
    // Lock 1: group commit through the facade.
    dispatch(linkClips(ids));
  }, [selection]);

  const handleUngroup = useCallback(() => {
    setClipContextMenu(null);
    const ids = (selection && selection.length > 0 ? selection : []) as string[];
    if (ids.length === 0) return;
    // Lock 1: ungroup commit through the facade.
    dispatch(unlinkClips(ids));
  }, [selection]);

  const openRename = useCallback(() => {
    const cid = clipContextMenu?.clipId;
    const name = clipContextMenu?.clipName ?? "";
    setClipContextMenu(null);
    if (!cid) return;
    setRenameTarget({ clipId: cid, name });
    setRenameValue(name);
  }, [clipContextMenu]);

  const confirmRename = useCallback(() => {
    if (!renameTarget) return;
    const v = renameValue.trim();
    if (v && v !== renameTarget.name) {
      // Lock 1: rename commit through the facade.
      dispatch({ type: "UPDATE_CLIP", payload: { clipId: renameTarget.clipId, name: v } });
    }
    setRenameTarget(null);
  }, [renameTarget, renameValue]);

  const openSpeedDialog = useCallback(() => {
    const cid = clipContextMenu?.clipId;
    setClipContextMenu(null);
    if (!cid) return;
    const clip = engineStore.getState().clips[cid] as Clip | undefined;
    if (!clip) return;
    const rate = (clip.details?.playbackRate as number) ?? 1;
    const dur = clip.display.to - clip.display.from;
    setSpeedTarget({ clipId: cid, rate, durationMs: dur });
    setSpeedValue(rate);
  }, [clipContextMenu]);

  const confirmSpeed = useCallback(() => {
    if (!speedTarget) return;
    const clamped = Math.max(0.1, Math.min(4, Number(speedValue) || 1));
    // Lock 1: rate commit through the facade.
    dispatch(setPlaybackRate(speedTarget.clipId, clamped));
    setSpeedTarget(null);
  }, [speedTarget, speedValue]);

  const applyScale = useCallback((mode: "cover" | "contain") => {
    const cid = clipContextMenu?.clipId;
    setClipContextMenu(null);
    if (!cid) return;
    const state = engineStore.getState();
    const clip = state.clips[cid] as Clip | undefined;
    if (!clip) return;
    // Source dims: prefer details, else upload, else assume 1920x1080
    let srcW = (clip.details?.width as number) ?? 0;
    let srcH = (clip.details?.height as number) ?? 0;
    if (!srcW || !srcH) {
      const up = (state.uploads ?? []).find((u: any) => u.id === (clip as any).assetId || (u as any).objectUrl === (clip.details as any)?.src);
      srcW = (up as any)?.width ?? 0;
      srcH = (up as any)?.height ?? 0;
    }
    if (!srcW || !srcH) { srcW = 1920; srcH = 1080; }
    const seq = state.sequences[state.rootSequenceId] as any;
    const canvasW = seq?.canvas?.width ?? 1920;
    const canvasH = seq?.canvas?.height ?? 1080;
    const sCover = Math.max(canvasW / srcW, canvasH / srcH);
    const sContain = Math.min(canvasW / srcW, canvasH / srcH);
    const s = mode === "cover" ? sCover : sContain;
    // Lock 1: scale commit through the facade.
    dispatch(updateTransform(cid, { scaleX: s, scaleY: s, x: 0, y: 0 }));
  }, [clipContextMenu]);
  
  // Razor hover state â€” tracks where a frame-snapped cut would land when the razor
  // tool is active and the cursor is over a clip. Used to draw the white cut-line
  // overlay and to perform a precise frame-accurate split on click.
  const [razorHover, setRazorHover] = useState<
    | {
        clipId: string;
        trackId: string;
        frame: number;
        frameMs: number;
        x: number; // pixels relative to the timeline content area
        top: number; // top of the clip in pixels (relative to content)
        height: number;
        visible: boolean;
      }
    | null
  >(null);
  // Ref mirror so event handlers can read the latest razor hover without
  // taking it as a dependency (which would churn their identity per move
  // and invalidate memoized clips).
  const razorHoverRef = useRef(razorHover);
  razorHoverRef.current = razorHover;

  // Calculate pixels per millisecond using shared helper
  const pixelsPerMs = zoomToPixelsPerMs(zoom);

  // Live mirror of the clipById map for event handlers (see handleTrimStartFor).
  const clipByIdRef = useRef<Map<string, Clip>>(new Map());

  // â”€â”€ Clip edge-trim (non-destructive source recovery + ripple) â”€â”€
  // Dragging a clip edge shifts only the dragged source edge; the reducer clamps
  // to the soft insertion bound (default) or, while Shift is held, to the full
  // master source. Ripple (B tool) shifts all downstream clips across tracks.
  const startClipTrimDrag = useCallback(
    (clip: Clip, edge: "left" | "right", e: React.MouseEvent) => {
      e.stopPropagation();
      e.preventDefault();
      engineStore.beginBatch();
      // Lock 1/3: per-rAF trim flushes below already flow through the facade;
      // the native batch collapses them into ONE native entry like the local one.
      // FIFO IPC preserves begin-before-flush order; a failed begin is reported
      // and batchEnd stays a safe no-op (Rust guards depth 0).
      void nativeContentRouter.batchBegin().catch((error: unknown) => {
        console.error("[timeline] native trim batch begin failed", error);
      });
      const startClientX = e.clientX;
      const origTrim = { from: clip.trim.from, to: clip.trim.to };
      let raf = 0;
      let pending: {
        clipId: string;
        edge: "left" | "right";
        newTrim: { from: number; to: number };
        recovery: "soft" | "full";
        ripple: boolean;
      } | null = null;

      const flush = () => {
        raf = 0;
        if (!pending) return;
        // Lock 1: flush through the facade — lands inside the native batch.
        dispatch(
          trimClipEdge(pending.clipId, pending.edge, pending.newTrim, {
            ripple: pending.ripple,
            recovery: pending.recovery,
          }),
        );
        pending = null;
      };

      const onMove = (me: MouseEvent) => {
        const st = engineStore.getState();
        const fps = st.sequences[st.rootSequenceId]?.fps ?? 30;
        const frameMs = 1000 / fps;
        const rawDelta = (me.clientX - startClientX) / pixelsPerMs;
        const deltaMs = Math.round(rawDelta / frameMs) * frameMs; // frame snap
        const newTrim =
          edge === "right"
            ? { from: origTrim.from, to: origTrim.to + deltaMs }
            : { from: origTrim.from + deltaMs, to: origTrim.to };
        pending = {
          clipId: clip.id,
          edge,
          newTrim,
          recovery: me.shiftKey ? "full" : "soft",
          ripple: st.ui.activeTool === "rippleEdit",
        };
        if (!raf) raf = requestAnimationFrame(flush);
      };

      const onUp = () => {
        window.removeEventListener("mousemove", onMove);
        window.removeEventListener("mouseup", onUp);
        if (raf) {
          cancelAnimationFrame(raf);
          flush();
        }
        engineStore.endBatch("Trim clip");
        void nativeContentRouter.batchEnd().catch((error: unknown) => {
          console.error("[timeline] native trim batch end failed", error);
        });
      };

      window.addEventListener("mousemove", onMove);
      window.addEventListener("mouseup", onUp);
    },
    [pixelsPerMs, dispatch],
  );

  const onRulerClick = useCallback((pixels: number) => {
    // Convert pixels to milliseconds using shared helper
    const timeMs = pxToMs(pixels, pixelsPerMs);
    dispatch(setPlayhead(timeMs));
    void driveNativeTransport({ type: "seek", timeMs, origin: "timelineRuler" });
    void driveNativeAudio({ type: "seek", timeMs });
  }, [dispatch, pixelsPerMs]);

  const toggleSnap = useCallback(() => {
    setSnapEnabled(prev => {
      const newValue = !prev;
      snapEngine.setEnabled(newValue);
      return newValue;
    });
  }, []);

  const addMarker = useCallback(() => {
    // Add marker at current playhead position - create marker object locally
    const marker = {
      id: nanoid(),
      timeMs: getPlayheadTime(),
      label: `Marker ${Date.now()}`,
      color: "color4" as const,
      type: "sequence" as const,
    };
    dispatch({ type: "ADD_MARKER", payload: { marker } });
  }, [dispatch, getPlayheadTime]);

  // Anchor scroll to playhead when zoom changes.
  // When zoom changes, pixelsPerMs changes, so the same scrollLeft (in pixels)
  // maps to a different time. We adjust scrollLeft so the playhead stays at
  // the same screen position.
  const prevZoomRef = useRef(zoom);
  useEffect(() => {
    const prevZoom = prevZoomRef.current;
    const tlRef = timelineRef.current;
    if (!tlRef || prevZoom === zoom) return;

    const prevPpm = zoomToPixelsPerMs(prevZoom > 0 ? prevZoom : 0.1);
    const newPpm = zoomToPixelsPerMs(zoom > 0 ? zoom : 0.1);
    if (prevPpm === newPpm) { prevZoomRef.current = zoom; return; }

    // Anchor = the time at the center of the visible area
    const anchorMs = (tlRef.scrollLeft + tlRef.clientWidth / 2) / prevPpm;

    // Keep the same anchor time at the same screen position (center)
    const newScrollLeft = Math.max(0, anchorMs * newPpm - tlRef.clientWidth / 2);

    tlRef.scrollLeft = newScrollLeft;
    timelineScrollSync.set(tlRef.scrollLeft);
    prevZoomRef.current = zoom;
  }, [zoom]);

  // Auto-scroll to follow playhead during playback
  useEffect(() => {
    const unsub = engineStore.subscribe((state) => {
      const tlRef = timelineRef.current;
      if (!tlRef) return;

      // Use engine store's isPlaying (works for both live and cached playback)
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
  }, []);

  // Sync the track headers' scrollTop with the timeline content's scrollTop in real time.
  // We use a passive native scroll listener (no React state) so the sync is in lock-step
  // with the browser's scroll, even at very high vertical scroll speeds.
  // We also equalize scrollable heights so both columns share the same scroll range,
  // and account for any top-offset difference (ruler/timecode row + spacer) so row 1 stays aligned.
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
    // Initial alignment after layout.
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
  }, [tracks, segmentHeights]);
  // â”€â”€ Horizontal scroll: native listener + external store, zero root renders â”€â”€
  // The native listener writes scrollLeftRef (sync reads in handlers) and the
  // external store (only the overlay leaves subscribe). Root never re-renders
  // for scrolling. Vertical header sync (below) already worked this way.
  const scrollLeftRef = useRef(0);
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
  }, []);

  // Lock wheel scroll to one axis at a time (never both simultaneously).
  // This MUST be a native non-passive listener: React attaches wheel handlers
  // passively, so preventDefault() in onWheel silently did nothing (and the
  // old `el.scrollLeft = el.scrollLeft` self-assignment locked nothing).
  useEffect(() => {
    const el = timelineRef.current;
    if (!el) return;
    const onWheelLock = (e: WheelEvent) => {
      const absX = Math.abs(e.deltaX);
      const absY = Math.abs(e.deltaY);
      if (absX > 0 && absY > 0) {
        // Both axes have meaningful delta â€” cancel and scroll only the
        // dominant axis manually.
        if (absX >= absY) {
          e.preventDefault();
          el.scrollTop += e.deltaY;
        } else {
          e.preventDefault();
          el.scrollLeft += e.deltaX;
        }
      }
    };
    el.addEventListener("wheel", onWheelLock, { passive: false });
    return () => el.removeEventListener("wheel", onWheelLock);
  }, []);

  const handleClipClick = useCallback((e: React.MouseEvent, clipId: string) => {
    e.stopPropagation();

    // Read live state from the store (render-time `selection`/`clips`/`tracks`
    // closures would be stale and would also churn this callback's identity,
    // invalidating the memoized TimelineClip children).
    const liveState = engineStore.getState();
    const isAlreadySelected = (liveState.ui?.selection ?? []).includes(clipId);

    // Right-click / contextmenu opens clip menu â€” keep original menu behavior
    if (e.button === 2 || (e as any).type === "contextmenu") {
      e.preventDefault();
      if (!isAlreadySelected) {
        const linked = engineStore.getState();
        const ids = (linked.clips[clipId] ? getLinkedClipIds(linked, clipId) : [clipId]) as string[];
        dispatch(setSelection(ids));
      }
      const clip = engineStore.getState().clips[clipId];
      const track = clip ? engineStore.getState().tracks[clip.trackId] : undefined;
      if (clip && track) {
        const menuHeight = 420;
        const menuY = e.clientY - menuHeight + 10;
        setClipContextMenu({
          x: e.clientX,
          y: Math.max(50, menuY),
          clipId: clip.id,
          clipName: clip.name || clip.type,
          clipType: clip.type,
          isEnabled: clip.details?.enabled !== false,
          isLocked: track.locked || false,
          isLinked: !!clip.linkGroupId,
        });
      }
      return;
    }
    
    e.preventDefault();
    
    // Always select the clip first
    if (activeTool === "select") {
      // Helper: get all linked clip IDs for a clip (group-based)
      const getLinkedGroup = (id: string): string[] => {
        const state = engineStore.getState();
        return getLinkedClipIds(state, id);
      };

      if (e.shiftKey || e.ctrlKey || e.metaKey) {
        const currentSelection = engineStore.getState().ui?.selection ?? [];
        if (currentSelection.includes(clipId)) {
          dispatch(setSelection(currentSelection.filter(id => id !== clipId)));
        } else {
          const linkedIds = getLinkedGroup(clipId);
          const newSel = [...new Set([...currentSelection, ...linkedIds])];
          dispatch(setSelection(newSel));
        }
      } else {
        const linkedIds = getLinkedGroup(clipId);
        dispatch(setSelection(linkedIds));
      }
    } else if (activeTool === "trackSelect") {
      const state = engineStore.getState();
      const clip = state.clips[clipId];
      if (!clip) return;

      // Forward from the clicked clip's position (not the playhead). Shift
      // extends the selection to every track. Linked audio/video come along.
      const ids = computeTrackForwardSelection(state, {
        anchorClipId: clipId,
        originTimeMs: 0,
        allTracks: e.shiftKey,
      });
      if (ids.length > 0) {
        dispatch(setSelection(ids));
      }
    } else if (activeTool === "razor") {
      // Use the frame-snapped cursor X position (razorHover) when available,
      // otherwise fall back to the playhead position for backwards compatibility.
      const clip = engineStore.getState().clips[clipId];
      if (!clip) return;
      const hover = razorHoverRef.current;
      const cutMs = hover && hover.clipId === clipId ? hover.frameMs : getPlayheadTime();
      if (cutMs > clip.display.from && cutMs < clip.display.to) {
        dispatch(splitClip(clipId, cutMs));
      }
    } else if (activeTool === "rippleEdit") {
      // Ripple editing is done by dragging a clip's edge-resize handles. A plain
      // click only selects the clip + its linked group (e.g. video + audio).
      const state = engineStore.getState();
      const linkedIds = getLinkedClipIds(state, clipId);
      dispatch(setSelection(linkedIds));
    } else if (activeTool === "pen" || activeTool === "rectangle") {
      // Pen and rectangle are drawing tools â€” they do NOT modify the timeline.
      // Drawing happens on the preview canvas (see PreviewDrawingOverlay).
    } else {
      dispatch(setSelection([clipId]));
    }
  }, [dispatch, activeTool, getPlayheadTime]);

  const handleEmptyContextMenu = useCallback((e: React.MouseEvent) => {
    const target = e.target as HTMLElement;
    // Let clip handler deal with clip clicks; this handles empty timeline space
    if (target.closest(".clip")) return;
    if (target.closest("[data-no-panel-toggle]")) return;
    // Show the same Cut/Copy/Paste menu everywhere on the timeline
    e.preventDefault();
    e.stopPropagation();
    const state = engineStore.getState();
    const sel = (state.ui?.selection ?? []) as string[];
    const firstId = sel.length > 0 ? sel[0] : Object.keys(state.clips)[0];
    const firstClip = firstId ? (state.clips[firstId] as Clip | undefined) : undefined;
    const track = firstClip ? (state.tracks[firstClip.trackId] as any) : null;
    // Use real clip if available, otherwise fallback generic so Paste etc still works
    if (firstClip && track) {
      setClipContextMenu({
        x: e.clientX,
        y: e.clientY,
        clipId: firstClip.id,
        clipName: firstClip.name || firstClip.type,
        clipType: firstClip.type,
        isEnabled: (firstClip.details?.enabled as boolean | undefined) !== false,
        isLocked: !!track.locked,
        isLinked: !!firstClip.linkGroupId,
      });
    } else {
      setClipContextMenu({
        x: e.clientX,
        y: e.clientY,
        clipId: firstClip?.id ?? "__empty__",
        clipName: firstClip?.name ?? "Timeline",
        clipType: firstClip?.type ?? "video",
        isEnabled: true,
        isLocked: false,
        isLinked: false,
      });
    }
  }, []);

  const handleClipMouseDown = useCallback((e: React.MouseEvent, clipId: string) => {
    if (activeTool === "select" || activeTool === "rippleEdit") {
      e.stopPropagation();
      const clip = engineStore.getState().clips[clipId];
      if (!clip) return;

      // The whole drag gesture (all per-mousemove MOVE_CLIP dispatches, linked
      // clip moves, and track switches) collapses into ONE history entry on
      // mouse-up — Undo jumps straight back to the initial position.
      engineStore.beginBatch();
      // Lock 1/3: per-move dispatches already flow through the facade; the
      // native batch gives them the same one-entry collapse natively.
      void nativeContentRouter.batchBegin().catch((error: unknown) => {
        console.error("[timeline] native drag batch begin failed", error);
      });
      setIsDraggingClip(true);
      setDragClipId(clipId);
      setDragStartX(e.clientX);
      setDragStartY(e.clientY);
      setDragStartTime(clip.display.from);
      setDragStartTrackId(clip.trackId);
    }
  }, [activeTool]);

  const handleClipMouseMove = useCallback(
    (e: React.MouseEvent, clipId: string) => {
      // Only the razor / rippleEdit / pen / rectangle tools use hover-to-cut.
      if (activeTool !== "razor" && activeTool !== "rippleEdit") {
        if (razorHoverRef.current) setRazorHover(null);
        return;
      }
      // Record the event (clip rect read synchronously while currentTarget is
      // valid) and coalesce the expensive DOM walk + setState to once per
      // animation frame — the raw per-event version forced layout on every
      // mousemove.
      const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
      razorEventRef.current = { clientX: e.clientX, clipId, rectLeft: rect.left };
      if (razorRafRef.current === null) {
        razorRafRef.current = requestAnimationFrame(() => razorFlushRef.current?.());
      }
    },
    [activeTool]
  );

  // Per-frame razor hover flush: all DOM reads happen together, one setState
  // per frame with an equality guard (hovering without moving costs nothing).
  const runRazorFlush = useCallback(() => {
    razorRafRef.current = null;
    const evt = razorEventRef.current;
    razorEventRef.current = null;
    if (!evt) return;
    const { clientX, clipId, rectLeft } = evt;

    const clip = engineStore.getState().clips[clipId];
    if (!clip) {
      if (razorHoverRef.current) setRazorHover(null);
      return;
    }
    // Frame-snap the cursor X to the nearest frame for precise cuts.
    const localX = clientX - rectLeft; // 0..width within the clip element
    const cursorMs = clip.display.from + localX / pixelsPerMs;
    const frame = Math.round((cursorMs / 1000) * fps);
    const frameMs = (frame / fps) * 1000;
    if (frameMs < clip.display.from || frameMs >= clip.display.to) {
      if (razorHoverRef.current) setRazorHover(null);
      return;
    }
    // Find this clip's top/height in the timeline content area.
    const track = engineStore.getState().tracks[clip.trackId];
    if (!track) {
      if (razorHoverRef.current) setRazorHover(null);
      return;
    }
    const trackGroup = getTrackGroup(track);
    const trackHeight = getTrackHeight(trackGroup);
    const trackEl = document.querySelector(`[data-track-id="${clip.trackId}"]`) as HTMLElement | null;
    const contentEl = trackEl?.parentElement?.parentElement?.parentElement; // best-effort: walk up to the timeline content container
    let top = 0;
    let height = trackHeight;
    if (trackEl) {
      const tRect = trackEl.getBoundingClientRect();
      if (contentEl) {
        const cRect = contentEl.getBoundingClientRect();
        top = tRect.top - cRect.top;
      } else {
        top = tRect.top;
      }
      height = tRect.height;
    }
    const x = frameMs * pixelsPerMs;
    const prev = razorHoverRef.current;
    if (
      prev &&
      prev.clipId === clipId &&
      prev.frame === frame &&
      prev.x === x &&
      prev.top === top &&
      prev.height === height
    ) {
      return; // unchanged — skip the re-render
    }
    setRazorHover({
      clipId,
      trackId: clip.trackId,
      frame,
      frameMs,
      x,
      top,
      height,
      visible: true,
    });
  }, [pixelsPerMs, fps]);
  const razorFlushRef = useRef<() => void>(() => {});
  razorFlushRef.current = runRazorFlush;
  const razorEventRef = useRef<{ clientX: number; clipId: string; rectLeft: number } | null>(null);
  const razorRafRef = useRef<number | null>(null);

  const handleClipMouseLeave = useCallback(() => {
    if (razorRafRef.current !== null) {
      cancelAnimationFrame(razorRafRef.current);
      razorRafRef.current = null;
    }
    razorEventRef.current = null;
    if (razorHoverRef.current) setRazorHover(null);
  }, []);

  // â”€â”€ Stable handler adapters for memoized TimelineClip â”€â”€
  // The memoized clip child invokes these with its own clipId, so they can be
  // module-stable singletons (identity changes only when a real dependency
  // changes). Per-clip closures in the render loop would invalidate memo on
  // every parent render and defeat the whole optimization.
  const handleClipClickFor = useCallback(
    (e: React.MouseEvent, clipId: string) => handleClipClick(e, clipId),
    [handleClipClick],
  );
  const handleClipMouseDownFor = useCallback(
    (e: React.MouseEvent, clipId: string) => handleClipMouseDown(e, clipId),
    [handleClipMouseDown],
  );
  const handleClipMouseMoveFor = useCallback(
    (e: React.MouseEvent, clipId: string) => handleClipMouseMove(e, clipId),
    [handleClipMouseMove],
  );
  const handleClipMouseLeaveStable = handleClipMouseLeave;
  const handleTrimStartFor = useCallback(
    (clipId: string, edge: "left" | "right", e: React.MouseEvent) => {
      const clip = clipByIdRef.current.get(clipId);
      if (!clip) return;
      startClipTrimDrag(clip, edge, e);
    },
    [startClipTrimDrag],
  );

  const handleMouseMove = useCallback((e: React.MouseEvent) => {
    if (isDraggingClip && dragClipId) {
      // â”€â”€ Coalesced drag: record the pointer, schedule ONE flush per frame â”€â”€
      // A raw mousemove here used to run querySelectorAll + getBoundingClientRect
      // per EVENT (layout thrash) and dispatch moveClip per EVENT (store cascade
      // at input polling rate, 2-8x per frame with high-polling mice). Now the
      // event only records coordinates; runDragFlush does all reads + writes
      // once per animation frame â€” the same pattern startClipTrimDrag uses.
      dragPointerRef.current = { x: e.clientX, y: e.clientY };
      if (dragFlushRafRef.current === null) {
        dragFlushRafRef.current = requestAnimationFrame(() => dragFlushRef.current?.());
      }
      return;
    }

    if (activeTool === "hand" && e.buttons === 1) {
      // Hand-tool pan: also coalesced. movementX is per-event, so accumulate
      // the unprocessed delta in a ref and pan by the total once per frame.
      if (panLastXRef.current === null) panLastXRef.current = e.clientX;
      panPendingDeltaRef.current += e.clientX - panLastXRef.current;
      panLastXRef.current = e.clientX;
      if (panFlushRafRef.current === null) {
        panFlushRafRef.current = requestAnimationFrame(() => panFlushRef.current?.());
      }
    }
  }, [isDraggingClip, dragClipId, activeTool]);

  // â”€â”€ Per-frame drag flush: READ PHASE then WRITE PHASE â”€â”€
  // All DOM geometry reads happen before any dispatch (dispatch â†’ React render
  // â†’ DOM write), so the browser never interleaves read/write/read within a frame.
  const runDragFlush = useCallback(() => {
    dragFlushRafRef.current = null;
    const pointer = dragPointerRef.current;
    dragPointerRef.current = null;
    if (!pointer || !dragClipId) return;

    // â”€â”€ READ PHASE â”€â”€
    const state = engineStore.getState();
    const clip = state.clips[dragClipId];
    if (!clip) return;

    const deltaX = pointer.x - dragStartX;
    const deltaTime = deltaX / pixelsPerMs;
    let newStart = Math.max(0, dragStartTime + deltaTime);

    // Lane hit-test: one query + rects per FRAME (was per event).
    let detectedTrackId: string | null = null;
    const trackElements = document.querySelectorAll('[data-track-id]');
    for (const el of trackElements) {
      const rect = el.getBoundingClientRect();
      if (pointer.y >= rect.top && pointer.y <= rect.bottom) {
        detectedTrackId = (el as HTMLElement).dataset.trackId ?? null;
        break;
      }
    }

    // New-track preview zone for internal drags (video-group clips only, presentation-only)
    const clipGroup = deriveFileTypeGroup(clip.type);
    const topVideoTopY = getTopVideoLaneTopY(tracks, segmentHeights);
    const relativeY = timelineRef.current ? getPointerRelativeY(pointer.y, timelineRef.current) : null;
    const shouldPreviewInternal = shouldActivateNewTrackPreview({
      fileOrClipGroup: clipGroup,
      hitTrackId: detectedTrackId,
      relativeY,
      topVideoTopY,
      hasVideoTracks: hasVideoTracks(tracks),
    });
    const isOverVirtualLane = detectedTrackId === PREVIEW_TRACK_ID;

    // â”€â”€ WRITE PHASE â”€â”€
    if (shouldPreviewInternal && !isOverVirtualLane) {
      const identity = computeNewVideoTrackIdentity(tracks);
      if (!previewState.active) trackPreviewManager.show(identity, "internal");
    } else if (previewState.active && !isOverVirtualLane && !shouldPreviewInternal && detectedTrackId !== null) {
      trackPreviewManager.collapse();
    }

    const previewActiveNow = previewState.active || shouldPreviewInternal || isOverVirtualLane;

    if (previewActiveNow) {
      // Preview is visual-only: do NOT switch the clip's track yet. Just follow horizontal position
      // and keep the lane in the display geometry. Linked clips still follow in time only,
      // mirroring the existing track-switch semantics (only the dragged clip changes track on commit).
      trackPreviewManager.updatePayload({
        name: clip.name || clip.type,
        type: clip.type,
        durationMs: clip.display.to - clip.display.from,
        timeMs: newStart,
        widthPx: (clip.display.to - clip.display.from) * pixelsPerMs,
        x: msToPx(newStart, pixelsPerMs),
      });
      if (dropErrorRef.current !== null) {
        dropErrorRef.current = null;
        setDropError(null);
      }
    }

    // ── Destination-lane single pass (parity with Rust commit_move_full) ──
    // Resolve the lane FIRST, then snap against the DESTINATION lane and
    // commit (position, lane) in ONE moveClip below. The old code dispatched
    // (current from, new lane) here and moved horizontally on the next flush,
    // snapping the switch flush against the ORIGIN lane — snap jitter plus a
    // wasted dispatch per lane change.
    let moveLane: string | undefined;
    if (previewActiveNow) {
      // Virtual lane: visual only, real track materializes on mouse-up commit.
      moveLane = undefined;
    } else if (detectedTrackId && detectedTrackId !== clip.trackId && detectedTrackId !== PREVIEW_TRACK_ID) {
      const targetTrack = state.tracks[detectedTrackId];
      if (targetTrack) {
        const targetGroup = getTrackGroup(targetTrack);
        const isValid = validateClipMoveToTrack(clip.type, targetGroup);
        if (isValid) {
          moveLane = detectedTrackId;
          if (dropErrorRef.current !== null) {
            dropErrorRef.current = null;
            setDropError(null);
          }
        } else {
          const message = `${clip.type.charAt(0).toUpperCase() + clip.type.slice(1)} clips cannot be moved to ${targetGroup.charAt(0).toUpperCase() + targetGroup.slice(1)} tracks`;
          if (dropErrorRef.current !== message) {
            dropErrorRef.current = message;
            setDropError(message);
          }
        }
      }
    } else if (!detectedTrackId || detectedTrackId === clip.trackId) {
      if (dropErrorRef.current !== null) {
        dropErrorRef.current = null;
        setDropError(null);
      }
    }

    // ── Premiere-style magnetic snap (destination lane when switching) ──
    if (snapEnabled) {
      const clipDuration = clip.display.to - clip.display.from;
      const snapLane = moveLane ?? clip.trackId;
      const snapResult = snapEngine.magneticSnap(
        newStart, clipDuration, pixelsPerMs, dragClipId, snapLane
      );
      newStart = snapResult.position;

      // Update guideline visual state â€” guarded so hovering (no snap) costs
      // zero re-renders instead of two setStates per event.
      if (snapResult.snapEdge !== null && snapResult.snapEdgeType !== null) {
        const guidelineX = Math.round(msToPx(snapResult.snapEdge, pixelsPerMs) * 100) / 100;
        if (snapGuidelineRef.current.x !== guidelineX || !snapGuidelineRef.current.visible) {
          snapGuidelineRef.current = { x: guidelineX, visible: true };
          setSnapGuideline({ x: guidelineX, visible: true });
        }
        if (snapBoundaryRef.current !== snapResult.boundaryClipId) {
          snapBoundaryRef.current = snapResult.boundaryClipId;
          setSnapBoundaryClipId(snapResult.boundaryClipId);
        }
      } else if (snapGuidelineRef.current.visible) {
        snapGuidelineRef.current = { x: 0, visible: false };
        snapBoundaryRef.current = null;
        setSnapGuideline({ x: 0, visible: false });
        setSnapBoundaryClipId(null);
      }
    }

    // Single commit: snapped position + destination lane together. Linked
    // siblings keep their lanes (Rust commit_move_full fan-out parity).
    dispatch(moveClip(dragClipId, newStart, moveLane));

    // Move all linked clips in the same group by the same delta
    if (clip.linkGroupId) {
      const linkedIds = getLinkedClipIds(state, dragClipId);
      const delta = newStart - clip.display.from;
      for (const linkedId of linkedIds) {
        if (linkedId === dragClipId) continue;
        const linkedClip = state.clips[linkedId];
        if (linkedClip) {
          const linkedNewStart = Math.max(0, linkedClip.display.from + delta);
          dispatch(moveClip(linkedId, linkedNewStart));
        }
      }
    }
  }, [isDraggingClip, dragClipId, dragStartX, dragStartTime, pixelsPerMs, snapEnabled, dispatch, tracks, segmentHeights, previewState.active, getPointerRelativeY]);

  // Latest-flush refs so a scheduled rAF never runs a stale closure.
  const dragFlushRef = useRef<() => void>(() => {});
  dragFlushRef.current = runDragFlush;
  const dragPointerRef = useRef<{ x: number; y: number } | null>(null);
  const dragFlushRafRef = useRef<number | null>(null);
  const snapGuidelineRef = useRef<{ x: number; visible: boolean }>({ x: 0, visible: false });
  const snapBoundaryRef = useRef<string | null>(null);
  const dropErrorRef = useRef<string | null>(null);
  const panLastXRef = useRef<number | null>(null);
  const panPendingDeltaRef = useRef(0);

  const runPanFlush = useCallback(() => {
    panFlushRafRef.current = null;
    const delta = panPendingDeltaRef.current;
    panPendingDeltaRef.current = 0;
    panLastXRef.current = null;
    if (delta === 0) return;
    // Pan the REAL viewport: the timeline's horizontal scroll lives on the
    // scroll container's `scrollLeft`, mirrored into the external
    // scroll-sync store (the same path the zoom anchor and the playhead
    // auto-follow use).
    //
    // The retired implementation wrote `ui.scrollX` through the engine
    // store. That field has no render consumer, so the hand tool moved
    // nothing: a write-only value that looked like it worked.
    const el = timelineRef.current;
    if (!el) return;
    // Dragging right moves the content right, i.e. the viewport scrolls left.
    const next = Math.max(0, el.scrollLeft - delta);
    el.scrollLeft = next;
    scrollLeftRef.current = el.scrollLeft;
    timelineScrollSync.set(el.scrollLeft);
  }, []);
  const panFlushRef = useRef<() => void>(() => {});
  panFlushRef.current = runPanFlush;
  const panFlushRafRef = useRef<number | null>(null);

  const handleMouseUp = useCallback(() => {
    // Flush any coalesced drag movement SYNCHRONOUSLY so the final position
    // (and linked-clip moves) are committed to the store before the preview
    // commit and endBatch below read fresh state.
    if (isDraggingClip) {
      if (dragFlushRafRef.current !== null) {
        cancelAnimationFrame(dragFlushRafRef.current);
        dragFlushRafRef.current = null;
      }
      dragFlushRef.current();
    }
    if (panFlushRafRef.current !== null) {
      cancelAnimationFrame(panFlushRafRef.current);
      panFlushRafRef.current = null;
    }
    panFlushRef.current();
    panLastXRef.current = null;
    panPendingDeltaRef.current = 0;

    // Commit new-track preview for internal drags BEFORE ending the batch so
    // create + move collapse into one undo entry, matching the existing move semantics
    // (only the dragged clip changes track; linked clips already moved in time).
    if (isDraggingClip && dragClipId && previewState.active && previewState.identity) {
      const s = engineStore.getState();
      const dragged = s.clips[dragClipId] as Clip | undefined;
      if (dragged && isVideoGroupFileType(dragged.type) && hasVideoTracks(tracks)) {
        const identity = previewState.identity;
        const newTrack = createTrack("video", identity);
        // Lock 1: commits through the facade — land inside the native batch.
        dispatch(addTrack(newTrack));
        // Use the clip's current display.from (already updated by the horizontal move dispatches)
        const cur = (engineStore.getState().clips[dragClipId] as Clip | undefined) ?? dragged;
        dispatch(moveClip(dragClipId, cur.display.from, newTrack.id));
        trackPreviewManager.commit();
      } else {
        trackPreviewManager.collapse();
      }
    } else if (previewState.active && !isDraggingClip) {
      trackPreviewManager.collapse();
    }

    if (isDraggingClip) {
      engineStore.endBatch("Move clip");
      void nativeContentRouter.batchEnd().catch((error: unknown) => {
        console.error("[timeline] native drag batch end failed", error);
      });
    }
    setIsDraggingClip(false);
    setDragClipId(null);
    dragPointerRef.current = null;
    if (snapGuidelineRef.current.visible) {
      snapGuidelineRef.current = { x: 0, visible: false };
      snapBoundaryRef.current = null;
      setSnapGuideline({ x: 0, visible: false });
      setSnapBoundaryClipId(null);
    } else {
      setSnapGuideline({ x: 0, visible: false });
      setSnapBoundaryClipId(null);
    }
    snapEngine.clearLock();
    if (!isDraggingClip && (previewState.active || previewState.collapsing)) {
      trackPreviewManager.collapse();
    }
  }, [isDraggingClip, dragClipId, previewState.active, previewState.collapsing, previewState.identity, tracks]);

  const handleTimelineClick = useCallback(async (e: React.MouseEvent) => {
    const target = e.target as HTMLElement;
    if (target.closest('.track-header') || target.closest('.clip')) return;
    
    const timelineArea = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const clickX = e.clientX - timelineArea.left - TRACK_LABEL_WIDTH;
    // Read live scroll from the sync store â€” render-time state is stale mid-scroll.
    const clickTime = Math.max(0, (clickX + timelineScrollSync.get()) / pixelsPerMs);
    
    if (clickTime >= 0) {
      // Seek-while-playing contract: preserve the pre-click transport state.
      // Paused clicks stay paused; playing clicks land then resume from the
      // NEW position without a second Play press. The native seek rebases
      // the clock and resyncs audio; the generation bump discards any
      // pre-seek in-flight render so old-position frames cannot win.
      const wasPlaying = Boolean(engineStore.getState().ui?.isPlaying);
      dispatch(setPlayhead(clickTime));
      await driveNativeTransport({ type: "seek", timeMs: clickTime, origin: "timelineClick" });
      await driveNativeAudio({ type: "seek", timeMs: clickTime });
      if (wasPlaying) {
        dispatch(setPlaying(true));
        await driveNativeTransport({ type: "play" });
        await driveNativeAudio({ type: "play" });
      }
    }
    
    if (activeTool === "select") {
      dispatch(setSelection([]));
    } else if (activeTool === "trackSelect") {
      // Empty-area click selects forward from the click point across all tracks
      // (Premiere behaviour), including linked audio/video.
      const ids = computeTrackForwardSelection(engineStore.getState(), {
        originTimeMs: clickTime,
        allTracks: true,
      });
      if (ids.length > 0) {
        dispatch(setSelection(ids));
      }
    }
  }, [dispatch, activeTool, clips, pixelsPerMs]);

  const getTypeColor = (type: string) => {
    switch (type) {
      case "video": return "bg-[#8B6FE8]/85 border-[#A48BF0]";
      case "audio": return "bg-[#54B989]/70 border-[#6FD3A4]";
      case "text": return "bg-[#7c5cff]/70 border-[#a18cff]";
      case "caption": return "bg-[#a3a3a3]/80 border-[#d4d4d4]";
      case "image": return "bg-[#7c5cff]/65 border-[#cabeff]";
      default: return "bg-[#353437]/80 border-[#4f4538]";
    }
  };

  // Drag and drop state
  const [isDragOver, setIsDragOver] = useState(false);
  const [dragOverTime, setDragOverTime] = useState<number | null>(null);
  const [dragGhost, setDragGhost] = useState<{
    x: number; y: number; width: number; height: number; trackId: string | null; visible: boolean;
  }>({ x: 0, y: 0, width: 0, height: 0, trackId: null, visible: false });

  // Helper to detect which track the mouse is over during drag
  const detectTrackFromMousePosition = useCallback((clientY: number, timelineElement: HTMLElement): { trackId: string; trackGroup: string } | null => {
    // Find the inner container that holds the track lanes
    const innerContainer = timelineElement.querySelector("[data-timeline-content]") as HTMLElement;
    
    let trackAreaTop: number;
    let scrollTop = 0;
    
    if (innerContainer) {
      const innerRect = innerContainer.getBoundingClientRect();
      trackAreaTop = innerRect.top;
      // Get scroll position from the timeline area parent
      // `data-timeline` marks the real overflow-auto wrapper (the old
      // `.timeline-area` selector matched nothing, so scrollTop was always 0).
      const scrollContainer = timelineElement.closest("[data-timeline]") as HTMLElement;
      if (scrollContainer) {
        scrollTop = scrollContainer.scrollTop;
      }
    } else {
      // Fallback: use timeline element rect minus header
      const rect = timelineElement.getBoundingClientRect();
      trackAreaTop = rect.top + 50;
    }
    
    const relativeY = clientY - trackAreaTop + scrollTop;
    
    let cumulativeY = 0;
    const trackGroupsList = getTrackGroups(displayTracks);
    
    for (let gi = 0; gi < trackGroupsList.length; gi++) {
      const { group, tracks: groupTracks } = trackGroupsList[gi];
      if (gi > 0) cumulativeY += GROUP_SEPARATOR_HEIGHT;
      const trackHeight = segmentHeights[group] ?? 36;
      
      for (const track of groupTracks) {
        if (relativeY >= cumulativeY && relativeY < cumulativeY + trackHeight) {
          return { trackId: track.id, trackGroup: group };
        }
        cumulativeY += trackHeight;
      }
    }
    
    return null;
  }, [displayTracks, segmentHeights]);

  const resolveLiveTrackInfo = useCallback((clientY: number, target: EventTarget | null, timelineElement: HTMLElement): { trackId: string; trackGroup: string } | null => {
    const lane = (target as HTMLElement | null)?.closest?.("[data-track-id]") as HTMLElement | null;
    const laneTrackId = lane?.dataset?.trackId ?? null;
    if (laneTrackId && laneTrackId !== PREVIEW_TRACK_ID) {
      const laneTrack = (engineStore.getState().tracks as Record<string, any>)[laneTrackId];
      if (laneTrack) {
        return { trackId: laneTrackId, trackGroup: getTrackGroup(laneTrack) };
      }
    }
    return detectTrackFromMousePosition(clientY, timelineElement);
  }, [detectTrackFromMousePosition]);

  const resolveTimelineContent = useCallback((timelineElement: HTMLElement): HTMLElement => {
    return timelineContentRef.current ?? timelineElement.querySelector("[data-timeline-content]") as HTMLElement ?? timelineElement;
  }, []);

  const handleDragOver = useCallback((e: React.DragEvent) => {
    e.preventDefault();

    const dragData = getDragPayload(e);
    const fileType = getFileTypeFromDrag(dragData);

    // â”€â”€ Transitions: always allow drop, no track validation needed â”€â”€
    if (fileType === "transition") {
      e.dataTransfer.dropEffect = "copy";
      setIsDragOver(true);
      setDropError(null);
      setHoveredTrackId(null);
      if (previewState.active) trackPreviewManager.collapse();

      const el = e.currentTarget as HTMLElement;
      const rect = el.getBoundingClientRect();
      const x = e.clientX - rect.left + timelineScrollSync.get();
      setDragOverTime(Math.max(0, pxToMs(x, pixelsPerMs)));
      return;
    }

    const timelineElement = e.currentTarget as HTMLElement;
    const trackInfo = resolveLiveTrackInfo(e.clientY, e.target, timelineElement);

    // â”€â”€ New-track preview zone (video-group drags only, preview never hijacks real lanes) â”€â”€
    const fileGroup = deriveFileTypeGroup(fileType);
    const topVideoTopY = getTopVideoLaneTopY(tracks, segmentHeights);
    const relativeY = getPointerRelativeY(e.clientY, timelineElement);
    const shouldPreview = shouldActivateNewTrackPreview({
      fileOrClipGroup: fileGroup,
      hitTrackId: trackInfo?.trackId ?? null,
      relativeY,
      topVideoTopY,
      hasVideoTracks: hasVideoTracks(tracks),
    });

    if (shouldPreview) {
      e.dataTransfer.dropEffect = "copy";
      setHoveredTrackId(PREVIEW_TRACK_ID);
      setHoveredTrackGroup("video");
      setDropError(null);
      const identity = computeNewVideoTrackIdentity(tracks);
      if (!previewState.active) trackPreviewManager.show(identity, "external");
    } else if (previewState.active && trackInfo?.trackId !== PREVIEW_TRACK_ID) {
      trackPreviewManager.collapse();
    }

    // If preview is active the virtual lane itself is the target â€” keep hover highlight on it
    // and skip the normal real-track hover validation for this frame.
    if (previewState.active || shouldPreview) {
      // still need dragOverTime + preview payload below, but suppress hoveredTrack resets
    } else if (trackInfo) {
      if (trackInfo.trackId === PREVIEW_TRACK_ID) {
        // pointer inside the virtual lane while preview active â€” keep preview
        setHoveredTrackId(PREVIEW_TRACK_ID);
        setHoveredTrackGroup("video");
        setDropError(null);
        e.dataTransfer.dropEffect = "copy";
      } else {
        setHoveredTrackId(trackInfo.trackId);
        setHoveredTrackGroup(trackInfo.trackGroup);
        const validation = validateFileTypeForTrack(fileType, trackInfo.trackGroup);
        setDropError(validation.error);
        e.dataTransfer.dropEffect = validation.error ? "none" : "copy";
      }
    } else {
      setHoveredTrackId(null);
      setHoveredTrackGroup(getTrackGroupForFileType(fileType));
      setDropError(null);
      e.dataTransfer.dropEffect = "copy";
    }

    if (dragData && (dragData.type || dragData.mediaType)) {
      setIsDragOver(true);

      const contentRect = resolveTimelineContent(timelineElement).getBoundingClientRect();
      const x = e.clientX - contentRect.left;
      const timeMs = Math.max(0, pxToMs(x, pixelsPerMs));
      setDragOverTime(timeMs);

      const { placedDurationMs: durationMs } = getDragTiming(dragData);
      const ghostWidth = durationMs * pixelsPerMs;

      // When preview is active, ghost is hidden â€” the lane itself shows the clip preview
      const isPreviewTarget = previewState.active || shouldPreview || trackInfo?.trackId === PREVIEW_TRACK_ID;
      if (isPreviewTarget) {
        setDragGhost((prev) => ({ ...prev, visible: false }));
        trackPreviewManager.updatePayload({
          name: dragData.name || dragData.display?.name || "Media",
          type: fileType,
          durationMs,
          timeMs,
          widthPx: ghostWidth,
          x: msToPx(timeMs, pixelsPerMs),
        });
        return;
      }

      // Find track Y position from the track layout
      const tid = trackInfo?.trackId || null;
      let ghostY = 0;
      let ghostHeight = 36;
      if (tid) {
        let y = 0;
        let found = false;
        const trackGroups = getTrackGroups(displayTracks);
        for (let gi = 0; gi < trackGroups.length; gi++) {
          const { group, tracks: groupTracks } = trackGroups[gi];
          if (gi > 0) y += GROUP_SEPARATOR_HEIGHT;
          const th = segmentHeights[group] ?? 36;
          for (const track of groupTracks) {
            if (track.id === tid) {
              ghostY = y;
              ghostHeight = th;
              found = true;
              break;
            }
            y += th;
          }
          if (found) break;
        }
      }

      setDragGhost({
        x: msToPx(timeMs, pixelsPerMs),
        y: ghostY,
        width: ghostWidth,
        height: ghostHeight,
        trackId: tid,
        visible: true,
      });
    }
  }, [pixelsPerMs, resolveLiveTrackInfo, resolveTimelineContent, tracks, displayTracks, segmentHeights, getPointerRelativeY, previewState.active]);

  const handleDragLeave = useCallback((e: React.DragEvent) => {
    e.preventDefault();
    const next = e.relatedTarget as unknown as Node | null;
    if (next && e.currentTarget.contains(next)) {
      return;
    }
    setIsDragOver(false);
    setDragOverTime(null);
    setHoveredTrackId(null);
    setDropError(null);
    setDragGhost(prev => ({ ...prev, visible: false }));
    if (previewState.active) trackPreviewManager.collapse();
  }, [previewState.active]);

  const handleDrop = useCallback(async (e: React.DragEvent) => {
    e.preventDefault();
    setIsDragOver(false);
    setHoveredTrackId(null);
    setDropError(null);
    setDragGhost(prev => ({ ...prev, visible: false }));
    
    const dragData = getDragPayload(e);
    if (!dragData || (!dragData.type && !dragData.mediaType)) {
      setDragOverTime(null);
      if (previewState.active || previewState.collapsing) trackPreviewManager.collapse();
      clearDragData();
      return;
    }

    const timing = getDragTiming(dragData);
    const durationSec = timing.sourceDurationMs / 1000;
    const fileType = getFileTypeFromDrag(dragData);
    const sourceRange = {
      sourceInMs: timing.sourceInMs,
      sourceOutMs: timing.sourceOutMs,
    };

    // â”€â”€ Transition drop: find clips at drop point, apply transition â”€â”€
    if (fileType === "transition") {
      if (previewState.active || previewState.collapsing) trackPreviewManager.collapse();
      const allClips = Object.values(engineStore.getState().clips) as Clip[];
      const videoClips = allClips
        .filter((c: Clip) => c.type !== "audio" && c.type !== "transition")
        .sort((a: Clip, b: Clip) => a.display.from - b.display.from);

      // Find drop time from mouse position
      const rect = e.currentTarget.getBoundingClientRect();
      const x = e.clientX - rect.left + timelineScrollSync.get();  // rect.left already accounts for sidebar
      const dropTimeMs = x > 0 ? pxToMs(x, pixelsPerMs) : 0;

      const kind = dragData.kind || dragData.id || "cross-dissolve";
      const transDurationMs = (dragData.duration || 1) * 1000;

      if (isTransitionDisabled(kind)) {
        setDragOverTime(null);
        clearDragData();
        return;
      }

      // --- Strategy 1: Find two adjacent clips at their junction ---
      let outgoingClip: Clip | null = null;
      let incomingClip: Clip | null = null;
      let bestJunctionDist = Infinity;

      for (let i = 0; i < videoClips.length - 1; i++) {
        const current = videoClips[i] as Clip;
        const next = videoClips[i + 1] as Clip;
        const junction = current.display.to;
        const dist = Math.abs(dropTimeMs - junction);

        if (dist < bestJunctionDist && dist < 3000) {
          bestJunctionDist = dist;
          outgoingClip = current;
          incomingClip = next;
        }
      }

      if (outgoingClip && incomingClip) {
        const command = applyTransition(outgoingClip.id, incomingClip.id, kind, transDurationMs);
        // Lock 1: facade routes to both stores — no second mirror.
        dispatch(command);
        setDragOverTime(null);
        clearDragData();
        return;
      }

      // --- Strategy 2: Edge transition â€” drop near clip start or end ---
      let edgeClip: Clip | null = null;
      let isStartEdge = false;
      let bestEdgeDist = Infinity;

      for (const clip of videoClips) {
        const distToStart = Math.abs(dropTimeMs - clip.display.from);
        const distToEnd = Math.abs(dropTimeMs - clip.display.to);

        if (distToStart < bestEdgeDist && distToStart < 3000) {
          bestEdgeDist = distToStart;
          edgeClip = clip;
          isStartEdge = true;
        }
        if (distToEnd < bestEdgeDist && distToEnd < 3000) {
          bestEdgeDist = distToEnd;
          edgeClip = clip;
          isStartEdge = false;
        }
      }

      if (edgeClip) {
        // Both edge branches build the SAME command: `applyTransition` with a
        // null incoming clip, and no `placement`, so the reducer derives it
        // (`placement ?? (incomingClipId ? "BETWEEN" : "OUT")`) — exactly as it
        // did before this change. Fix 4-D1 is a WIRING fix, not a semantics fix:
        // `isStartEdge` picks which clip is the subject above and has no bearing
        // on the command, so it is deliberately not consulted here.
        //
        // (This is also why the edge branches are not merged into one: they are
        // documented separately as Fade In / Fade Out, and collapsing them would
        // be a behaviour change hiding inside a wiring commit.)
        const command = applyTransition(edgeClip.id, null, kind, transDurationMs);
        // Lock 1: facade routes to both stores — no second mirror.
        dispatch(command);
        setDragOverTime(null);
        clearDragData();
        return;
      }

      console.warn("Transition drop: no clips found near drop point", dropTimeMs);
      setDragOverTime(null);
      clearDragData();
      return;
    }

    // â”€â”€ Effect drop (audio-effect | video-effect): apply onto the clip under the cursor â”€â”€
    if (fileType === "audio-effect" || fileType === "video-effect") {
      if (previewState.active || previewState.collapsing) trackPreviewManager.collapse();
      const rect = e.currentTarget.getBoundingClientRect();
      const x = e.clientX - rect.left + timelineScrollSync.get();
      const dropTimeMs = x > 0 ? pxToMs(x, pixelsPerMs) : 0;

      const kind = dragData.kind as string;
      const state = engineStore.getState();
      const allClips = Object.values(state.clips) as Clip[];

      // Prefer a clip on the hovered track, else any clip spanning the drop time.
      const clipAtTime = (trackId?: string | null) =>
        allClips.find(
          (c) =>
            c.type !== "transition" &&
            (trackId == null || c.trackId === trackId) &&
            dropTimeMs >= c.display.from &&
            dropTimeMs < c.display.to
        ) ?? null;

      const target =
        clipAtTime(hoveredTrackId) ?? clipAtTime(null);

      if (!target) {
        setDropError("Drop the effect onto a clip");
        setDragOverTime(null);
        clearDragData();
        return;
      }

      let params: Record<string, number | string | boolean> = {};
      let ok = false;
      if (fileType === "audio-effect") {
        const def = getAudioEffectDef(kind);
        if (def && def.status !== "stub" && def.status !== "analysis") {
          params = defaultAudioParams(def);
          ok = true;
        }
      } else {
        const def = getEffectDef(kind);
        if (def) {
          def.controls.forEach((c) => (params[c.key] = c.default));
          ok = true;
        }
      }

      if (!ok) {
        setDropError(`Cannot apply "${kind}" to this clip`);
        setDragOverTime(null);
        clearDragData();
        return;
      }

      // Route the effect to the clip type it is designed for, using the drop
      // point as the interaction clip. This prevents e.g. dragging EQ onto an
      // audio clip from landing on an overlapping video clip.
      const selectionIds: string[] = (state.ui?.selection as string[]) ?? [];
      const clipId = pickApplyTargetClip({
        selectionIds,
        allClips: state.clips,
        interactionClip: target,
        preferredType: fileType === "audio-effect" ? "audio" : "video",
      }) ?? target.id;

      // Lock 1/8: effect STATE travels via the facade (kernels stay parked).
      dispatch({
        type: "APPLY_EFFECT",
        payload: {
          clipId,
          effect: {
            id: newEffectId(kind),
            kind,
            params,
            enabled: true,
          },
        },
      });
      // Select the real target so the Effect Control Panel reflects it.
      dispatch({ type: "SET_SELECTION", payload: { clipIds: [clipId] } });
      setDragOverTime(null);
      clearDragData();
      return;
    }

    const timelineElement = e.currentTarget as HTMLElement;
    const liveTrackInfo = resolveLiveTrackInfo(e.clientY, e.target, timelineElement);
    let effectiveTargetTrackId: string | null = liveTrackInfo?.trackId ?? null;
    let effectiveTargetTrackGroup = liveTrackInfo?.trackGroup ?? getTrackGroupForFileType(fileType);
    const isPreviewDrop = effectiveTargetTrackId === PREVIEW_TRACK_ID;
    let createdPreviewTrackId: string | null = null;
    if (!isPreviewDrop && previewState.active) trackPreviewManager.collapse();
    if (isPreviewDrop) {
      // Only materialize for video-group media (preview only ever activates for those)
      if (isVideoGroupFileType(fileType) && hasVideoTracks(tracks)) {
        const identity = computeNewVideoTrackIdentity(tracks);
        const newTrack = createTrack("video", identity);
        // Lock 1: drop-commit track creation through the facade.
        dispatch(addTrack(newTrack));
        createdPreviewTrackId = newTrack.id;
        trackPreviewManager.commit();
        effectiveTargetTrackId = newTrack.id;
        effectiveTargetTrackGroup = "video";
        setHoveredTrackId(null);
      } else {
        trackPreviewManager.collapse();
        effectiveTargetTrackId = null;
      }
    }

    // Validate file type against target track (uses fresh store read when preview commited)
    let targetTrackGroup = effectiveTargetTrackGroup;
    if (effectiveTargetTrackId && effectiveTargetTrackId !== PREVIEW_TRACK_ID) {
      const freshTrack = (engineStore.getState().tracks as Record<string, any>)[effectiveTargetTrackId];
      if (freshTrack) targetTrackGroup = getTrackGroup(freshTrack);
    }

    const validation = validateFileTypeForTrack(fileType, targetTrackGroup);
    if (!validation.valid) {
      if (createdPreviewTrackId) {
        dispatch(removeTrack(createdPreviewTrackId));
      }
      if (previewState.active || previewState.collapsing) trackPreviewManager.collapse();
      setDropError(validation.error);
      e.dataTransfer.dropEffect = "none";
      return;
    }
    
    // Create a mock upload object from drag data to use addFileToTimeline.
    // Native-preview fixation: forward the drag payload's native reference
    // and resolve `src` through the single `preferredMediaSrc` decision
    // point, so the Rust `octavius_drop_media` intent carries an
    // asset-protocol URL Rust can resolve — never a bare `blob:` URL that
    // would make the native renderer skip the clip (black monitor).
    const nativeSrc = preferredMediaSrc({
      nativePath: dragData.nativePath ?? dragData.details?.nativePath ?? null,
      objectUrl: dragData.src || dragData.details?.src || "",
    }) || dragData.src || "";
    const mockUpload: UploadedFile = {
      id: dragData.id || dragData.name || nanoid(),
      fileName: dragData.name || "Media",
      filePath: (dragData.nativePath ?? dragData.src) || "",
      fileSize: 0,
      contentType: fileType,
      objectUrl: nativeSrc,
      nativePath: dragData.nativePath ?? dragData.details?.nativePath ?? undefined,
      status: "completed",
      progress: 100,
      createdAt: Date.now(),
      duration: durationSec,
      width: dragData.width || 1920,
      height: dragData.height || 1080,
      fps: dragData.fps || 30,
      type: fileType as "video" | "image" | "audio" | "adjustment" | "colormatte",
    };

    // Calculate drop time from mouse position for precise placement
    const dropRect = resolveTimelineContent(e.currentTarget as HTMLElement).getBoundingClientRect();
    const dropX = e.clientX - dropRect.left;
    const dropTimeMs = dropX > 0 ? pxToMs(dropX, pixelsPerMs) : undefined;

    const result = await placeMediaDrop({
      upload: mockUpload,
      targetTrackId: effectiveTargetTrackId || undefined,
      dropTimeMs,
      range: sourceRange,
    });

    if (previewState.active || previewState.collapsing) trackPreviewManager.commit();

    if (!result.success) {
      if (createdPreviewTrackId) {
        dispatch(removeTrack(createdPreviewTrackId));
      }
      if (previewState.active || previewState.collapsing) trackPreviewManager.collapse();
      setDropError(result.error);
      setDragOverTime(null);
      clearDragData();
      return;
    }

    clearDragData();
    setDragOverTime(null);
  }, [hoveredTrackId, hoveredTrackGroup, tracks, pixelsPerMs, previewState.active, previewState.collapsing, resolveLiveTrackInfo, resolveTimelineContent]);

  const dispatchPointerMediaEvent = useCallback((kind: "over" | "drop", hit: MediaPointerDropHit, payload: MediaDragPayload) => {
    const timelineElement = timelineRef.current;
    if (!timelineElement) {
      return;
    }
    const serialized = JSON.stringify(payload);
    const synthetic = {
      preventDefault: () => undefined,
      clientX: hit.x,
      clientY: hit.y,
      target: typeof document === "undefined" ? null : document.elementFromPoint(hit.x, hit.y),
      currentTarget: timelineElement,
      dataTransfer: {
        getData: (format: string) =>
          format === "application/x-octavius-media" || format === "text/plain" ? serialized : "",
        dropEffect: "copy",
        files: [] as unknown as FileList,
      },
    } as unknown as React.DragEvent;
    if (kind === "over") {
      handleDragOver(synthetic);
    } else {
      void handleDrop(synthetic);
    }
  }, [handleDragOver, handleDrop]);

  useEffect(() => pointerMediaDragSession.registerTarget({
    id: "timeline-pointer-media",
    kind: "timeline",
    canAccept: () => true,
    onHover: (hit, payload) => {
      dispatchPointerMediaEvent("over", hit, payload);
    },
    onLeave: () => {
      setIsDragOver(false);
      setDragOverTime(null);
      setHoveredTrackId(null);
      setDropError(null);
      setDragGhost((previous) => ({ ...previous, visible: false }));
      if (previewState.active) {
        trackPreviewManager.collapse();
      }
    },
    onDrop: (hit, payload) => {
      dispatchPointerMediaEvent("drop", hit, payload);
    },
  }), [dispatchPointerMediaEvent, previewState.active]);

  // UI geometry uses displayTracks so the virtual lane shifts every dependent.
  const trackIndexMap = useMemo(() => {
    const map = new Map<string, number>();
    const trackGroups = getTrackGroups(displayTracks);
    let offset = 0;
    for (let gi = 0; gi < trackGroups.length; gi++) {
      const { group, tracks: groupTracks } = trackGroups[gi];
      if (gi > 0) offset += GROUP_SEPARATOR_HEIGHT;
      for (const track of groupTracks) {
        map.set(track.id, offset);
        offset += getTrackHeight(group);
      }
    }
    return map;
  }, [displayTracks, segmentHeights]);

  // Exact track positions calculated from heights
  const trackPositions = useMemo(() => {    const positions = new Map<string, number>();
    let y = 0;
    const trackGroups = getTrackGroups(displayTracks);
    for (let gi = 0; gi < trackGroups.length; gi++) {
      const { group, tracks: groupTracks } = trackGroups[gi];
      if (gi > 0) y += GROUP_SEPARATOR_HEIGHT;
      for (const track of groupTracks) {
        positions.set(track.id, y);
        y += getTrackHeight(group);
      }
    }
    return positions;
  }, [displayTracks, segmentHeights]);

  // â”€â”€ O(1) lookup maps (replace per-render tracks.find / clips.find scans) â”€â”€
  const trackInfoById = useMemo(() => {
    const map = new Map<string, { group: string; height: number; locked: boolean }>();
    for (const track of tracks) {
      const group = getTrackGroup(track);
      map.set(track.id, { group, height: getTrackHeight(group), locked: track.locked || false });
    }
    return map;
  }, [tracks]);

  const clipById = useMemo(() => {
    const map = new Map<string, Clip>();
    for (const clip of clips) map.set(clip.id, clip);
    return map;
  }, [clips]);
  clipByIdRef.current = clipById;

  // Set for O(1) selection membership inside the clip render loop.
  const selectedIdSet = useMemo(() => new Set(selection), [selection]);

  // Use calculated timeline duration (from clips) instead of sequence duration.
  // When timeline is empty, keep playhead free â€” extend canvas with the playhead + 5s buffer
  // so you can drag/scrub anywhere and always see the playhead.
  //
  // The root must NOT subscribe to the live playhead unconditionally: a raw
  // useEnginePlayhead() here re-rendered this whole component (~every clip)
  // on every store playhead tick during playback (~30Hz, the native clock's
  // rate). This selector only goes reactive
  // when the canvas width actually depends on the playhead (empty timeline);
  // with clips present it returns a constant, so shallowEqual swallows all
  // playhead notifications and the root stays asleep.
  const playheadTimeForWidth = useEngineSelector(
    (s) => (naturalEndMs > 0 ? 0 : (s.ui?.playheadTime ?? 0)),
    { skipPlayhead: false },
  );
  const maxTime = useMemo(() => {
    const base = naturalEndMs > 0 ? naturalEndMs : (sequenceDuration > 0 ? sequenceDuration : 10000);
    if (naturalEndMs === 0) {
      return Math.max(base, (playheadTimeForWidth ?? 0) + 5000, 10000);
    }
    return base;
  }, [naturalEndMs, sequenceDuration, playheadTimeForWidth]);

  const timelineWidth = Math.max(maxTime * pixelsPerMs, 1000);

  // Get cursor style based on active tool. We use the same data-URL cursors the
  // toolbar applies to <body> so the cursor stays consistent across the editor.
  const getCursorStyle = () => {
    return "cursor-" + (activeTool === "trackSelect" ? "cell" : activeTool === "select" ? "default" : activeTool === "text" ? "text" : activeTool === "hand" ? "grab" : activeTool === "rippleEdit" ? "ew-resize" : "default");
  };
  // The full cursor (data-URL + fallback) is applied inline on the timeline
  // container so the razor/pen/rectangle icon shows up there too.
  const getCursorValue = () => getToolCursor(activeTool);

  const handleContainerClick = useCallback((e: React.MouseEvent) => {
    // Skip if a context menu item was just clicked (flag set by clip-context-menu pointerdown)
    if ((window as any).__menuActionJustFired) {
      (window as any).__menuActionJustFired = false;
      return;
    }

    const target = e.target as HTMLElement;
    if (target.closest('button')) return;
    if (target.closest('#playhead')) return;
    
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const clickX = e.clientX - rect.left - TRACK_LABEL_WIDTH;
    // Read live scroll from the sync store â€” render-time state is stale mid-scroll.
    const clickTime = Math.max(0, (clickX + timelineScrollSync.get()) / pixelsPerMs);
    
    if (clickTime >= 0) {
      // Pen / rectangle tools do not interact with the timeline.
      // (They draw on the preview canvas.)
      if (activeTool === "pen" || activeTool === "rectangle") {
        dispatch(setPlayhead(clickTime));
        return;
      }
      // Same seek-while-playing contract as handleTimelineClick: the native
      // seek auto-resumes when pre-seek state was playing; mirror it here so
      // the Play/Pause indicator agrees without waiting for the tick.
      const wasPlaying = Boolean(engineStore.getState().ui?.isPlaying);
      dispatch(setPlayhead(clickTime));
      void (async () => {
        await driveNativeTransport({ type: "seek", timeMs: clickTime, origin: "timelineClick" });
        await driveNativeAudio({ type: "seek", timeMs: clickTime });
        if (wasPlaying) {
          dispatch(setPlaying(true));
          await driveNativeTransport({ type: "play" });
          await driveNativeAudio({ type: "play" });
        }
      })();
    }
  }, [dispatch, pixelsPerMs, activeTool]);

  return (
    <div 
      className={`flex flex-col h-full w-full bg-[#0b0c0c] ${getCursorStyle()}`}
      style={{ minWidth: 0, maxWidth: '100%', cursor: getCursorValue() }}
      onMouseMove={handleMouseMove}
      onMouseUp={handleMouseUp}
      onMouseLeave={handleMouseUp}
      onClick={handleContainerClick}
    >
      {/* Header */}
      <div className="shrink-0 border-b border-[rgba(255,255,255,0.05)] bg-[#0B0B0E]" style={{ minWidth: 0, overflow: 'hidden', width: '100%' }}>
        <Header />
      </div>
      
      {/* Ruler space - tools can be added here */}
      <div className="shrink-0 border-b border-[rgba(255,255,255,0.05)] flex items-center gap-1 bg-[#0E0E12]" style={{ minWidth: 0, overflow: 'hidden', width: '100%', height: 24 }}>
        <button
          onClick={toggleSnap}
          className={`p-1 rounded transition-colors ${snapEnabled ? 'text-gray-400' : 'text-muted-foreground/50'}`}
          title={snapEnabled ? "Snap Enabled" : "Snap Disabled"}
        >
          <Magnet className="w-3.5 h-3.5 -rotate-45" />
        </button>
        <button
          onClick={addMarker}
          className="p-1 rounded text-muted-foreground/50 hover:text-muted-foreground transition-colors"
          title="Add Marker"
        >
          <Bookmark className="w-3.5 h-3.5" />
        </button>
      </div>

      {/* Main timeline area */}
      <div className="flex flex-1 min-h-0 overflow-hidden">
        {/* Fixed left column - track labels (never scrolls horizontally) */}
        <div
          className="shrink-0 flex flex-col bg-[#101014] border-r border-[rgba(255,255,255,0.05)]"
          style={{ width: TRACK_LABEL_WIDTH }}
        >
          {/* Timecode — isolated component, doesn't rerender Timeline on playhead ticks */}
          {showRulers && <TimecodeDisplay />}
          <div
            ref={trackHeadersRef}
            className="flex-1 min-h-0 overflow-hidden"
          >
            <TrackHeaders
              tracks={displayTracks}
              segmentHeights={segmentHeights}
              onSegmentResize={handleSegmentResize}
              onSegmentResizeStart={handleSegmentResizeStart}
              contentMinHeight={timelineInnerHeight}
              previewTrackId={PREVIEW_TRACK_ID}
              previewCollapsing={previewState.collapsing}
            />
          </div>
        </div>

        {/* Right side - ruler fixed on top, content scrolls below */}
        <div className="flex-1 min-w-0 flex flex-col min-w-0 relative">
          {/* Continuous playhead â€” single head on the time scale + line through the entire track canvas */}
          <div className="absolute inset-0 pointer-events-none z-30" aria-hidden="true" style={{ overflow: "hidden" }}>
            <ScrollAwareOverlay child={(scrollLeft) => (
              <Playhead scrollLeft={scrollLeft} pixelsPerMs={pixelsPerMs} overlayMode />
            )} />
          </div>
          {/* Ruler outside scroll - rAF-synced to actual scrollLeft for pixel-locked ticks.
              The ruler self-syncs to real scrollLeft via its own listener, so it does not
              need the prop for drawing; the markers layer inside uses the live value. */}
          <ScrollAwareOverlay child={(scrollLeft) => (
            <Ruler scrollLeft={scrollLeft} trackLabelWidth={0} visible={showRulers} scrollContainerRef={timelineRef}>
              <TimelineMarkersLayer scrollLeft={scrollLeft} />
            </Ruler>
          )} />

          {/* Preview-render pipeline strip — the green bar contract
              (self-subscribing: status stream, colors, control popover). */}
          <PreviewRenderBar scrollContainerRef={timelineRef} pixelsPerMs={pixelsPerMs} fps={fps} durationMs={sequenceDuration} />

          {/* Scrollable content area */}
          <div
            ref={timelineRef}
            className="flex-1 min-w-0 overflow-auto relative"
            data-timeline
            onDragOver={handleDragOver}
            onDragLeave={handleDragLeave}
            onDrop={handleDrop}
          >
          {/* Timeline content â€” min-h-full ensures playhead spans expanded viewport when tracks are short */}
          <div
            className={`flex-1 relative bg-[#0B0B0E] min-h-full h-full ${isDragOver ? 'bg-primary/5 ring-2 ring-primary/30' : ''}`}
            onClick={() => dispatch(setSelection([]))}
            onContextMenu={handleEmptyContextMenu}
          >
             <div
               ref={timelineContentRef}
               data-timeline-content
               className="relative"
               style={{
                width: timelineWidth,
                minWidth: "100%",
                minHeight: timelineInnerHeight,
                position: "relative"
              }}
            >
            {/* Track lanes with group separators â€” displayTracks so the virtual lane participates in geometry */}
            {(() => {
              const trackGroups = getTrackGroups(displayTracks);
              let cumulativeHeight = 0;
              return trackGroups.map(({ group, tracks: groupTracks }, groupIndex) => {
                const trackHeight = getTrackHeight(group);
                return (
                  <div key={group}>
                    {groupIndex > 0 && (
                      <div
                        className="border-b-2 border-primary/40"
                        style={{ height: 4 }}
                      />
                    )}
                    {groupTracks.map((track) => {
                      const trackTop = cumulativeHeight;
                      cumulativeHeight += trackHeight;

                      const isPreview = track.id === PREVIEW_TRACK_ID;
                      if (isPreview) {
                        return (
                          <NewTrackPreviewLane
                            key={`lane-${track.id}`}
                            label={track.name ?? previewState.identity?.name ?? "V?"}
                            payload={
                              previewState.payload
                                ? {
                                    name: previewState.payload.name,
                                    type: previewState.payload.type,
                                    durationMs: previewState.payload.durationMs,
                                    x: previewState.payload.x,
                                    widthPx: previewState.payload.widthPx,
                                  }
                                : null
                            }
                            trackHeight={trackHeight}
                            collapsing={previewState.collapsing}
                          />
                        );
                      }

                      const isThisTrackHovered = hoveredTrackId === track.id;
                      const trackGroup = getTrackGroup(track);
                      const fileType = getFileTypeFromDrag(getDragData());
                      const isValidDrop = isTrackValidForFileType(trackGroup, fileType) && !dropError;

                      let trackHoverStyle: React.CSSProperties = {};
                      let trackHoverClass = "";
                      if (isThisTrackHovered) {
                        if (dropError || !isValidDrop) {
                          trackHoverClass = "bg-red-500/15";
                        } else {
                          const hoverColor = TRACK_GROUP_HOVER_COLOR[trackGroup];
                          if (hoverColor) trackHoverStyle = { backgroundColor: hoverColor };
                          else trackHoverClass = "bg-primary/20";
                        }
                      }

                      return (
                        <div
                          key={`lane-${track.id}`}
                          className={`border-b border-border/35 transition-colors ${trackHoverClass}`}
                          style={{ height: trackHeight, overflow: "hidden", ...trackHoverStyle }}
                          data-track-id={track.id}
                          data-track-top={trackTop}
                          data-track-group={trackGroup}
                        />
                      );
                    })}
                  </div>
                );
              });
            })()}
            
            {/* Render transition bridges between clips */}
            {transitions.map((t) => {
              const outgoingClip = clipById.get(t.outgoingClipId);
              const incomingClip = t.incomingClipId ? clipById.get(t.incomingClipId) : null;
              if (!outgoingClip) return null;

              const trackTop = trackPositions.get(outgoingClip.trackId);
              if (trackTop === undefined) return null;

              const trackInfo = trackInfoById.get(outgoingClip.trackId);
              const clipHeight = trackInfo?.height ?? getTrackHeight("video");

              // Compute transition position based on alignment
              // Visual width is floored at 8px so the bridge stays clickable at low zoom / short durations.
              // Derive left from the *visual* width so the anchor stays correct when floored:
              //   center: centered on cut, start: starts at cut, end: ends at cut.
              const durationPx = t.durationMs * pixelsPerMs;
              const visualWidthPx = Math.max(durationPx, 8);
              const cutPx = outgoingClip.display.to * pixelsPerMs;
              let transLeft: number;

              // Clips are NOT modified by transitions â€” outgoing.display.to is the original cut point.
              if (t.alignment === "center") {
                transLeft = cutPx - visualWidthPx / 2;
              } else if (t.alignment === "start") {
                transLeft = cutPx;
              } else {
                transLeft = cutPx - visualWidthPx;
              }

              const isTransitionSelected = selection.includes(t.id);

              return (
                <div
                  key={`transition-${t.id}`}
                  className={`absolute z-10 cursor-pointer select-none`}
                  style={{
                    left: `${transLeft}px`,
                    width: `${visualWidthPx}px`,
                    top: `${trackTop + clipHeight * 0.2}px`,
                    height: `${clipHeight * 0.6}px`,
                    borderWidth: isTransitionSelected ? "2px" : "1px",
                    borderStyle: "solid",
                    borderColor: isTransitionSelected ? "rgba(255,255,255,0.9)" : "rgba(245,158,11,0.6)",
                    boxShadow: isTransitionSelected ? "0 0 10px rgba(255,255,255,0.4)" : undefined,
                    transition: "border-color 0.15s ease, box-shadow 0.15s ease",
                  }}
                  onClick={(e) => {
                    e.stopPropagation();
                    dispatch(setSelection([t.id]));
                  }}
                  title={`${t.kind} (${t.durationMs}ms)${t.handles?.warning ? ' â€” âš ï¸ Handle warning' : ''}`}
                >
                  <div className={`w-full h-full rounded-sm flex flex-col items-center justify-center text-[8px] font-medium truncate px-1 gap-px ${
                    t.handles?.warning ? 'bg-gray-500/80 text-gray-950' : 'bg-white/60 text-gray-900'
                  }`}>
                    <span className="leading-none">{t.kind.split('-').slice(0, 2).join(' ')}</span>
                    <span className="leading-none opacity-60">{(t.durationMs / 1000).toFixed(1)}s</span>
                  </div>
                  {/* Resize handles */}
                  <div
                    className="absolute left-0 top-0 w-1 h-full cursor-ew-resize hover:bg-amber-400/50 rounded-l-sm"
                    onMouseDown={(e) => {
                      e.stopPropagation();
                      const startClientX = e.clientX;
                      const startDuration = t.durationMs;
                      // One drag = ONE undo entry on both stacks. Without the
                      // batch every mousemove pushed its own history entry
                      // (locally and natively), so undoing a resize took as
                      // many presses as the drag had frames.
                      engineStore.beginBatch();
                      void nativeContentRouter.batchBegin().catch((error: unknown) => {
                        console.error("[timeline] native transition-resize batch begin failed", error);
                      });
                      const onMouseMove = (me: MouseEvent) => {
                        const deltaMs = (me.clientX - startClientX) / pixelsPerMs;
                        const newDuration = Math.max(100, startDuration + deltaMs);
                        const resizeCommand = updateTransition(t.id, { durationMs: newDuration });
                        // Lock 1: dispatch IS the facade (useEngineDispatch) — native included.
                        dispatch(resizeCommand);
                      };
                      const onMouseUp = () => {
                        window.removeEventListener('mousemove', onMouseMove);
                        window.removeEventListener('mouseup', onMouseUp);
                        engineStore.endBatch("Resize transition");
                        void nativeContentRouter.batchEnd().catch((error: unknown) => {
                          console.error("[timeline] native transition-resize batch end failed", error);
                        });
                      };
                      window.addEventListener('mousemove', onMouseMove);
                      window.addEventListener('mouseup', onMouseUp);
                    }}
                  />
                  <div
                    className="absolute right-0 top-0 w-1 h-full cursor-ew-resize hover:bg-amber-400/50 rounded-r-sm"
                    onMouseDown={(e) => {
                      e.stopPropagation();
                      const startClientX = e.clientX;
                      const startDuration = t.durationMs;
                      engineStore.beginBatch();
                      void nativeContentRouter.batchBegin().catch((error: unknown) => {
                        console.error("[timeline] native transition-resize batch begin failed", error);
                      });
                      const onMouseMove = (me: MouseEvent) => {
                        const deltaMs = -(me.clientX - startClientX) / pixelsPerMs;
                        const newDuration = Math.max(100, startDuration + deltaMs);
                        const resizeCommand = updateTransition(t.id, { durationMs: newDuration });
                        // Lock 1: dispatch IS the facade (useEngineDispatch) — native included.
                        dispatch(resizeCommand);
                      };
                      const onMouseUp = () => {
                        window.removeEventListener('mousemove', onMouseMove);
                        window.removeEventListener('mouseup', onMouseUp);
                        engineStore.endBatch("Resize transition");
                        void nativeContentRouter.batchEnd().catch((error: unknown) => {
                          console.error("[timeline] native transition-resize batch end failed", error);
                        });
                      };
                      window.addEventListener('mousemove', onMouseMove);
                      window.addEventListener('mouseup', onMouseUp);
                    }}
                  />
                </div>
              );
            })}

            {/* Show message if no tracks */}
            {tracks.length === 0 && (
              <div className="absolute inset-0 flex items-center justify-center text-muted-foreground text-sm">
                No tracks yet. Add media to create tracks.
              </div>
            )}
            
            {/* Render clips — memoized leaves; only clips whose geometry or
                selection state changed reconcile (see items/timeline-clip.tsx) */}
            {clips.map((clip) => {
              const trackInfo = trackInfoById.get(clip.trackId);
              const clipHeight = trackInfo?.height ?? getTrackHeight("video");

              // Fallback if track not found
              const displayY = trackPositions.get(clip.trackId) ?? 0;

              // Round to 2 decimal places to prevent sub-pixel misalignment at extreme zoom levels
              const left = Math.round(clip.display.from * pixelsPerMs * 100) / 100;
              const width = Math.round((clip.display.to - clip.display.from) * pixelsPerMs * 100) / 100;

              const isClipEnabled = clip.details?.enabled !== false;
              const clipLabelColor = clip.label ? LABEL_COLORS[clip.label] : undefined;
              const isAudio = clip.type === "audio";
              // Quantize the waveform width to 4px buckets: the memoized
              // AudioWaveform rebuilds its SVG path per width change, and an
              // unquantized width changed on every drag frame.
              const waveformWidth = isAudio ? Math.round(Math.max(width, 2) / 4) * 4 : 0;

              return (
                <TimelineClip
                  key={`clip-${clip.id}`}
                  clipId={clip.id}
                  left={left}
                  width={width}
                  top={displayY}
                  height={clipHeight - 1}
                  typeColorClass={getTypeColor(clip.type)}
                  labelColor={clipLabelColor}
                  isAudio={isAudio}
                  isSelected={selectedIdSet.has(clip.id)}
                  isDragging={isDraggingClip && dragClipId === clip.id}
                  isSnapBoundary={snapBoundaryClipId === clip.id}
                  showTrimHandles={width >= 8 && (activeTool === "select" || activeTool === "rippleEdit")}
                  cursorClass={
                    isDraggingClip && dragClipId === clip.id
                      ? "cursor-grabbing"
                      : (activeTool === "select" || activeTool === "rippleEdit")
                        ? "cursor-grab"
                        : "cursor-pointer"
                  }
                  label={clip.name || clip.type}
                  enabled={isClipEnabled}
                  waveformWidth={waveformWidth}
                  onClick={handleClipClickFor}
                  onMouseDown={handleClipMouseDownFor}
                  onMouseMove={handleClipMouseMoveFor}
                  onMouseLeave={handleClipMouseLeaveStable}
                  onTrimStart={handleTrimStartFor}
                />
              );
            })}

            {/* Razor / ripple / pen / rectangle hover cut-line â€” frame-snapped white line */}
            {razorHover && razorHover.visible && (
              <>
                {/* Vertical white hairline at the frame position */}
                <div
                  className="absolute z-40 pointer-events-none"
                  style={{
                    left: `${razorHover.x}px`,
                    top: `${razorHover.top}px`,
                    width: 1,
                    height: `${razorHover.height}px`,
                    backgroundColor: "rgba(255,255,255,0.95)",
                    boxShadow:
                      "0 0 0 1px rgba(0,0,0,0.65), 0 0 6px rgba(255,255,255,0.45)",
                  }}
                />
                {/* Frame badge â€” small label above the cut showing the frame number */}
                <div
                  className="absolute z-40 pointer-events-none px-1 py-px rounded-sm text-[9px] font-mono"
                  style={{
                    left: `${razorHover.x + 4}px`,
                    top: `${Math.max(0, razorHover.top - 14)}px`,
                    backgroundColor: "rgba(255,255,255,0.92)",
                    color: "rgba(0,0,0,0.85)",
                    boxShadow: "0 0 0 1px rgba(0,0,0,0.5)",
                    whiteSpace: "nowrap",
                  }}
                >
                  F{razorHover.frame}
                </div>
              </>
            )}

                        {/* Mark In/Out range overlay */}
            {markIn != null && markOut != null && markIn < markOut && (
              <div
                className="absolute top-0 pointer-events-none"
                style={{
                  left: `${markIn * pixelsPerMs}px`,
                  width: `${(markOut - markIn) * pixelsPerMs}px`,
                  height: '100%',
                  backgroundColor: 'rgba(59, 130, 246, 0.08)',
                  borderTop: '1px solid rgba(59, 130, 246, 0.4)',
                  borderBottom: '1px solid rgba(59, 130, 246, 0.4)',
                  zIndex: 2,
                }}
              />
            )}
            {/* Mark In indicator line */}
            {markIn != null && (
              <div
                className="absolute top-0 pointer-events-none"
                style={{
                  left: `${markIn * pixelsPerMs}px`,
                  width: '2px',
                  height: '100%',
                  backgroundColor: 'rgba(255, 255, 255, 0.9)',
                  boxShadow: '0 0 8px rgba(255, 255, 255, 0.6), 0 0 16px rgba(255, 255, 255, 0.3)',
                  zIndex: 45,
                }}
              />
            )}
            {/* Mark Out indicator line */}
            {markOut != null && (
              <div
                className="absolute top-0 pointer-events-none"
                style={{
                  left: `${markOut * pixelsPerMs}px`,
                  width: '2px',
                  height: '100%',
                  backgroundColor: 'rgba(255, 255, 255, 0.9)',
                  boxShadow: '0 0 8px rgba(255, 255, 255, 0.6), 0 0 16px rgba(255, 255, 255, 0.3)',
                  zIndex: 45,
                }}
              />
            )}

            {/* Drop ghost preview â€” shows where clip will land */}
            {dragGhost.visible && (
              <div
                className="absolute z-30 pointer-events-none rounded-sm border-2 border-dashed border-blue-400/70 bg-blue-400/10"
                style={{
                  left: `${dragGhost.x}px`,
                  top: `${dragGhost.y}px`,
                  width: `${Math.max(dragGhost.width, 20)}px`,
                  height: dragGhost.height,
                }}
              >
                <div className="px-1.5 py-0.5 text-[8px] text-blue-300 font-medium truncate">
                  Drop here
                </div>
              </div>
            )}

            {/* Ripple Delete Preview — deletion region overlay (same RipplePlan as panel) */}
            {ripplePreview && (
              <>
                {ripplePreview.regions.map((r, idx) => {
                  const left = r.from * pixelsPerMs;
                  const width = Math.max(2, (r.to - r.from) * pixelsPerMs);
                  const secs = ((r.to - r.from) / 1000).toFixed(1);
                  return (
                    <div
                      key={`ripple-${idx}`}
                      className="absolute top-0 bottom-0 pointer-events-none z-[25] bg-[rgba(255,70,80,0.15)] border-x border-[rgba(255,70,80,0.55)]"
                      style={{ left, width }}
                    >
                      <div className="absolute -top-[1px] left-1/2 -translate-x-1/2 whitespace-nowrap rounded-b bg-[#FF4D5D] px-1.5 py-0.5 text-[9px] font-semibold leading-none text-white shadow">
                        ← {secs}s will be removed →
                      </div>
                    </div>
                  );
                })}
                {/* Ghost downstream shift hint */}
                <div className="absolute top-1 right-2 z-[26] pointer-events-none hidden sm:flex items-center gap-1 rounded bg-[#111116] border border-[#272731] px-1.5 py-1 text-[9px] font-medium text-[#B7C7D8] shadow-lg">
                  <span className="h-1.5 w-1.5 rounded-full bg-[#FF4D5D] animate-pulse" />
                  Preview — no changes yet
                </div>
              </>
            )}
          </div>
          
          {/* Clip Context Menu */}
          {clipContextMenu && (
            <ClipContextMenu
              x={clipContextMenu.x}
              y={clipContextMenu.y}
              clipId={clipContextMenu.clipId}
              clipName={clipContextMenu.clipName}
              clipType={clipContextMenu.clipType}
              isEnabled={clipContextMenu.isEnabled}
              isLocked={clipContextMenu.isLocked}
              isLinked={clipContextMenu.isLinked}
              onClose={() => setClipContextMenu(null)}
              onCut={handleCut}
              onCopy={handleCopy}
              onPaste={handlePaste}
              onClear={() => {
                const id = clipContextMenu?.clipId;
                if (id) {
                  dispatch({ type: "DELETE_CLIP", payload: { clipIds: [id] } });
                }
                setClipContextMenu(null);
              }}
              onRippleDelete={() => {
                const state = engineStore.getState();
                const clipId = clipContextMenu.clipId;
                const clip = state.clips[clipId];
                let regions: { from: number; to: number }[] = [];
                const markIn = state.ui.markIn;
                const markOut = state.ui.markOut;
                if (markIn != null && markOut != null && markIn !== markOut) {
                  regions = [{ from: Math.min(markIn, markOut), to: Math.max(markIn, markOut) }];
                } else if (selection && selection.length > 1) {
                  regions = selection
                    .map((id) => state.clips[id])
                    .filter(Boolean)
                    .map((c) => ({ from: (c as Clip).display.from, to: (c as Clip).display.to }));
                } else if (clip) {
                  regions = [{ from: clip.display.from, to: clip.display.to }];
                } else {
                  setClipContextMenu(null);
                  return;
                }
                const captured = [...regions];
                setClipContextMenu(null);
                // Use canonical helper for confirm/toast
                requestAnimationFrame(() => doRipple(captured));
              }}
              onToggleEnable={() => {
                const state = engineStore.getState();
                const clip = state.clips[clipContextMenu.clipId];
                if (!clip) return;
                const currentlyEnabled = clip.details?.enabled !== false;
                const newEnabled = !currentlyEnabled;
                // Toggle enabled on this clip and all linked clips
                const idsToToggle = clip.linkGroupId
                  ? getLinkedClipIds(state, clip.id)
                  : [clip.id];
                for (const cid of idsToToggle) {
                  dispatch({ type: "UPDATE_CLIP", payload: { clipId: cid, details: { enabled: newEnabled } } });
                }
                setClipContextMenu(null);
              }}
              onToggleLink={() => {
                const state = engineStore.getState();
                const clip = state.clips[clipContextMenu.clipId];
                if (!clip) return;
                const isCurrentlyLinked = !!clip.linkGroupId;
                // Use the full multi-selection for link/unlink
                const selClips = (selection ?? [])
                  .map(id => state.clips[id])
                  .filter(Boolean) as Clip[];
                if (selClips.length < 2) {
                  // Need at least 2 clips to link
                  setClipContextMenu(null);
                  return;
                }
                if (isCurrentlyLinked) {
                  // Unlink all selected clips
                  dispatch(unlinkClips(selection!));
                } else {
                  // Link all selected clips into a group
                  dispatch(linkClips(selection!));
                }
                setClipContextMenu(null);
              }}
              onRename={openRename}
              onSpeedDuration={openSpeedDialog}
              onNest={() => { setClipContextMenu(null); console.log("Nest"); }}
              onLabel={(color: string) => {
                if (selection) {
                  for (const clipId of selection) {
                    dispatch(setClipLabel(clipId, color || undefined));
                  }
                }
                setClipContextMenu(null);
              }}
              onScaleToFrame={() => applyScale("cover")}
              onFitToFrame={() => applyScale("contain")}
              onAutoCutSilence={() => {
                setAutoCutClipId(clipContextMenu.clipId);
                setClipContextMenu(null);
              }}
              onSelectTrackClips={() => {
                const clip = clipById.get(clipContextMenu.clipId);
                if (!clip) return;
                const track = engineStore.getState().tracks[clip.trackId];
                if (!track) return;
                dispatch(setSelection(track.clipIds));
                setClipContextMenu(null);
              }}
              onAddTrack={() => {
                setClipContextMenu(null);
                window.dispatchEvent(new CustomEvent("opentrackmodal"));
              }}
              onRotoscope={() => {
                const clipId = clipContextMenu.clipId;
                setClipContextMenu(null);
                if (clipId) {
                  // Select the source video so the panel can pick it up.
                  dispatch({ type: "SET_SELECTION", payload: { clipIds: [clipId] } });
                }
                dispatch(setRotoscopePanelOpen(true));
                try { (window as any).__panelToggleAnimated?.("rotoscopePanel"); } catch {}
              }}
              onGroup={handleGroup}
              onUngroup={handleUngroup}
              isGrouped={(() => {
                const ids = (selection ?? []) as string[];
                if (ids.length < 2) return false;
                const st = engineStore.getState();
                const first = st.clips[ids[0]];
                if (!first?.linkGroupId) return false;
                return ids.every(id => st.clips[id]?.linkGroupId === first.linkGroupId);
              })()}
              onMerge={() => {
                const state = engineStore.getState();
                const sel = state.ui.selection;
                if (sel && sel.length === 2) {
                  dispatch(mergeClips(sel));
                }
                setClipContextMenu(null);
              }}
              onUnmerge={() => {
                dispatch(unmergeClip(clipContextMenu.clipId));
                setClipContextMenu(null);
              }}
              isMergeable={(() => {
                const state = engineStore.getState();
                const sel = state.ui.selection;
                if (!sel || sel.length !== 2) return false;
                const clipA = state.clips[sel[0]];
                const clipB = state.clips[sel[1]];
                if (!clipA || !clipB) return false;
                if (clipA.trackId !== clipB.trackId || clipA.type !== clipB.type) return false;
                // Must be adjacent
                const [first, second] = clipA.display.from <= clipB.display.from ? [clipA, clipB] : [clipB, clipA];
                if (first.display.to !== second.display.from) return false;
                // For video/audio: no effects allowed
                if ((clipA.type === "video" || clipA.type === "audio") &&
                    (clipA.appliedEffects.length > 0 || clipB.appliedEffects.length > 0)) return false;
                return true;
              })()}
              isUnmergeable={(() => {
                const state = engineStore.getState();
                const clip = state.clips[clipContextMenu.clipId];
                return !!clip?.isMerged && clip.appliedEffects.length === 0;
              })()}
            />
          )}

          {/* Auto Cut Silence Panel */}
          {autoCutClipId && (
            <AutoCutSilencePanel
              clipId={autoCutClipId}
              onClose={() => setAutoCutClipId(null)}
            />
          )}
          {/* Rename Dialog */}
          {renameTarget && (
            <div className="fixed inset-0 z-[10050] flex items-center justify-center bg-black/60" onClick={() => setRenameTarget(null)}>
              <div className="bg-card border border-border rounded-md shadow-xl w-[360px] p-4 flex flex-col gap-3" onClick={e => e.stopPropagation()}>
                <div className="text-sm font-medium">Rename Clip</div>
                <input
                  autoFocus
                  value={renameValue}
                  onChange={e => setRenameValue(e.target.value)}
                  onKeyDown={e => { if (e.key === "Enter") confirmRename(); if (e.key === "Escape") setRenameTarget(null); }}
                  className="w-full h-8 px-3 rounded-md border border-input bg-background text-sm focus:outline-none focus:ring-1 focus:ring-ring"
                  placeholder="Clip name"
                />
                <div className="flex justify-end gap-2">
                  <button onClick={() => setRenameTarget(null)} className="h-8 px-3 rounded-md border border-border text-xs hover:bg-muted">Cancel</button>
                  <button onClick={confirmRename} className="h-8 px-4 rounded-md bg-primary text-primary-foreground text-xs hover:bg-primary/90">Rename</button>
                </div>
              </div>
            </div>
          )}
          {/* Speed / Duration Dialog */}
          {ripplePreview && rippleProject && (
            <RippleDeletePreviewPanel plan={ripplePreview} project={rippleProject} onClose={handleRippleCancel} onConfirm={handleRippleConfirm} />
          )}
          {speedTarget && (
            <div className="fixed inset-0 z-[10050] flex items-center justify-center bg-black/60" onClick={() => setSpeedTarget(null)}>
              <div className="bg-card border border-border rounded-md shadow-xl w-[360px] p-4 flex flex-col gap-3" onClick={e => e.stopPropagation()}>
                <div className="text-sm font-medium">Speed / Duration</div>
                <div className="text-[11px] text-muted-foreground">Adjust playback speed. Duration updates automatically (0.1Ã— â€“ 4Ã—).</div>
                <div className="flex items-center gap-3">
                  <span className="text-xs w-16 shrink-0">Speed</span>
                  <input
                    type="range"
                    min={0.1}
                    max={4}
                    step={0.1}
                    value={speedValue}
                    onChange={e => setSpeedValue(parseFloat(e.target.value))}
                    className="flex-1 accent-primary"
                  />
                  <span className="text-xs font-mono w-12 text-right tabular-nums">{speedValue.toFixed(1)}Ã—</span>
                </div>
                <div className="text-[11px] text-muted-foreground">
                  Original: {(speedTarget.durationMs / 1000).toFixed(2)}s â€¢ New: {(speedTarget.durationMs / speedValue).toFixed(2)}s
                </div>
                <div className="flex justify-end gap-2">
                  <button onClick={() => setSpeedTarget(null)} className="h-8 px-3 rounded-md border border-border text-xs hover:bg-muted">Cancel</button>
                  <button onClick={confirmSpeed} className="h-8 px-4 rounded-md bg-primary text-primary-foreground text-xs hover:bg-primary/90">Apply</button>
                </div>
              </div>
            </div>
          )}
        </div>
      </div>
      </div>
      </div>
    </div>
  );
};

export default Timeline;



