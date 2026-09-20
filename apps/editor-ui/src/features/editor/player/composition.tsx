/**
 * composition.tsx — ENGINE-FIRST
 *
 * Reads all clips and tracks from the engine store only.
 * No legacy trackItemsMap / trackItemIds / useStore usage.
 *
 * Engine Clip is structurally compatible with ITrackItem:
 *   - display: { from, to }
 *   - trim: { from, to }
 *   - details: Record<string, unknown>
 * so we can cast directly.
 */

import { SequenceItem, SequenceItemRenderer, type SequenceItemRendererProps } from "./sequence-item";
import React, { useState, useEffect, useCallback, useMemo, useRef, Profiler } from "react";
import { CSS_BLEND_MAP } from "../panels/color-workspace/blend-modes";
import { calculateTextHeight } from "../utils/text";
import { useCurrentFrame } from "remotion";
import {
  useEngineSelector,
  useEngineDispatch,
  useEngineSelection,
} from "../engine/engine-provider";
import {
  selectAllClips,
  selectOrderedTracks,
  selectCanvasSize,
  selectFps,
  selectTransitions,
  selectBackground,
} from "../engine/selectors";
import { updateDetails } from "../engine/commands";
import { computeTransitionOverlap } from "../engine/transition-overlap";
import { buildAdjustedIncoming, buildAdjustedOutgoing, frameMs, sourceTimesWithinOneFrame } from "../engine/transition-context";
import useStore from "../store/use-store";
import { engineStore, EDIT_MUTATION_COMMANDS } from "../engine/engine-core";
import {
  preloadIncomingVideo,
  releaseIncomingPreload,
  releaseAllIncomingPreloads,
  preloadAdjacentVideos,
  reconcilePreloads,
} from "./incoming-preload";
import { MaskOverlay } from "./mask-overlay";
import { AdjustmentLayerContext } from "./adjustment-layer-context";
import { TransformOverrideProvider } from "./transform-override-context";
import { EffectParamOverrideProvider } from "./effect-param-override-context";
import { useKeyframePlayback } from "../hooks/use-keyframe-playback";

/**
 * Keyframe animation driver.
 *
 * MUST render INSIDE TransformOverrideProvider/EffectParamOverrideProvider:
 * it consumes their context refs to write per-frame evaluated values. It was
 * previously mounted in EditorShell — ABOVE these providers — where both
 * refs read as null and the RAF loop exited immediately, so keyframe
 * animation never ran in the live preview.
 */
function KeyframePlaybackDriver(): null {
  useKeyframePlayback();
  return null;
}
import type { AppliedEffect } from "../data/video-effects";
import { WebGLTransitionCompositor } from "./webgl-transition-compositor";
import { HSLEyedropperOverlay } from "./components/hsl-eyedropper-overlay";
import type { Clip, ClipMasks, Mask, Transition, TransitionPlacement, TransitionSource } from "../engine/engine-core";
import { transitionIntervalMs } from "../engine/engine-core";
import { REGISTERED_TRANSITION_KINDS } from "../render/transition-shaders";
import { createClipFilter, filterActiveClipsWithState } from "./filter-active-clips";
import { getClipSourceElement, probeClipSourceDom, getClipSourceCounters, canPaintFrame, probeAudioClipDom } from "./get-clip-source";
import { mergedInternalBoundaryIds, setMergedInternalBoundaryIds } from "./merge-boundaries";
import { useMaskDrawing } from "../panels/mask-drawing-context";
import { useLivePlayheadMs, LivePlayheadProvider } from "./playhead-context";
import { dbg, dbgThrottled } from "../utils/debug-logger";
import { transitionDebug, isTransitionDebugEnabled } from "../render/transition-debug";
import { getDiagContext } from "../render/diagnostics";
import { getVisibleNativePreviewImage } from "./native-preview";
import { getClipTransitionVisibility } from "./clip-transition-visibility";
import { HandoffTelemetryHUD } from "./handoff-telemetry-hud";
import { handoffTelemetry } from "./handoff-telemetry";
import { useKeyframeStore } from "../store/use-keyframe-store";

// Time-based throttle for the RENDERED LAYER GAP detail log so a brief
// (single-frame) black frame is never suppressed by the call-count throttle.
let lastGapLogTs = 0;
let lastPlayheadFrame = 0;

// ── Cut-window performance timing (playback-stall investigation) ──
// Last measured per-frame cost (ms) of each suspect operation. Read by the
// CUT TIMING log inside the ±200ms cut window.
let _perfFilterMs = 0;        // filterActiveClipsWithState (activeClips useMemo)
let _perfBoundaryHoldMs = 0;  // boundaryHoldClipIds useMemo
let _perfRenderMs = 0;        // React Profiler actualDuration (prior commit)
let _cutTraceStart = 0;       // composition function-body clock (set each render)
let _lastRenderTimingTs = 0;  // throttle for mid-clip RENDER TIMING (~250ms)

// Live-path boundary hold (Bug B): at a plain cut with no WebGL transition,
// keep the OUTGOING clip mounted/visible a few frames past its end so its
// last frame covers the incoming clip's <video> seek/load gap. The outgoing
// Remotion <Sequence> ends exclusively at the cut, so without this the
// incoming (still seeking) shows through for 1-2 frames → black.
const BOUNDARY_HOLD_FRAMES = 6;
const BOUNDARY_HOLD_Z = 50;
const CONTIGUOUS_EPSILON_MS = 0.6;

const CompositionInner = () => {
  _cutTraceStart = performance.now();
  const EMPTY_STYLE: React.CSSProperties = {};

  const [editableTextId, setEditableTextId] = useState<string | null>(null);
  
  // All engine data
  const clips     = useEngineSelector(selectAllClips);
  const tracks    = useEngineSelector(selectOrderedTracks);
  const canvasSize = useEngineSelector(selectCanvasSize);
  const fps       = useEngineSelector(selectFps);
  const bg        = useEngineSelector(selectBackground);
const isPlaying  = useEngineSelector((s) => s.ui?.isPlaying ?? false);
  const dispatch  = useEngineDispatch();
  // Read the playhead through the ref-based context.  This avoids
  // re-running the engine selector 60x/sec, which previously caused
  // CompositionInner (and every active SequenceItem) to re-render at
  // the dispatch rate.  useLivePlayheadMs returns the latest value
  // and forces exactly one re-render per animation frame.
  const enginePlayheadMs = useLivePlayheadMs();
  const { isDrawingMode, drawingTarget, activeMaskTarget, exitDrawingMode, setMaskDragging } = useMaskDrawing();
  const selection = useEngineSelection();
  const { sceneMoveableRef } = useStore();

  // Log on every render so you can see the composition is alive
  dbgThrottled("comp", `CompositionInner RENDER`, {
    clipCount: clips.length,
    trackCount: tracks.length,
    timeMs: enginePlayheadMs.toFixed(1),
    fps,
    canvasSize: canvasSize ? `${canvasSize.width}x${canvasSize.height}` : "none",
  });
  
  // Use Remotion's internal frame for filtering — this ensures the filter
  // and Sequence rendering use the same frame reference, preventing 1-frame
  // black gaps from engine playhead desync.
  const remotionFrame = useCurrentFrame();
  const displayFrame = remotionFrame;
  // Derive timeMs from Remotion's frame (not engine playhead) to avoid
  // the 1-frame pipeline delay that causes black frames at clip boundaries.
  const timeMs = (remotionFrame / fps) * 1000;

  // Build muted-track set from engine tracks
  const mutedTrackIds = new Set<string>(
    tracks.filter((t) => t.muted).map((t) => t.id)
  );
  
  // Get selected clip for masking
  const selectedClip = selection[0] ? clips.find(c => c.id === selection[0]) : null;
  const selectedClipMasks = selectedClip?.details?.masks as ClipMasks | undefined;
  
  // Get ASC CDL masks from the selected clip's applied effects.
  // `effectMasks` is canonical; `cdlMasks` is a legacy fallback for
  // pre-migration projects (new writes always go to `effectMasks`).
  const asccdlEffect = selectedClip?.appliedEffects?.find(e => e.kind === "asc-cdl");
  const asccdlParams = (asccdlEffect?.params ?? {}) as Record<string, unknown>;
  const asccdlMasks: ClipMasks = (asccdlParams.effectMasks as ClipMasks)
    ?? (asccdlParams.cdlMasks as ClipMasks)
    ?? { masks: [], activeMaskId: null };

  // Write canonical effectMasks, dropping the legacy cdlMasks key.
  const withEffectMasks = (bag: ClipMasks): Record<string, unknown> => {
    const { cdlMasks: _legacy, ...rest } = asccdlParams;
    return { ...rest, effectMasks: bag };
  };

  // ─── ASC CDL mask handlers (dispatch to effect params) ───
  const handleMaskChange = (maskId: string, updates: Partial<Mask>) => {
    if (!selectedClip || !asccdlEffect) return;
    const updatedMasks = asccdlMasks.masks.map(m =>
      m.id === maskId ? { ...m, ...updates } : m
    );
    dispatch({
      type: "UPDATE_EFFECT",
      payload: {
        clipId: selectedClip.id,
        effectId: asccdlEffect.id,
        params: withEffectMasks({ ...asccdlMasks, masks: updatedMasks }),
      },
    });
  };

  const handleMaskDelete = (maskId: string) => {
    if (!selectedClip || !asccdlEffect) return;
    const newMasks = asccdlMasks.masks.filter(m => m.id !== maskId);
    dispatch({
      type: "UPDATE_EFFECT",
      payload: {
        clipId: selectedClip.id,
        effectId: asccdlEffect.id,
        params: withEffectMasks({ masks: newMasks, activeMaskId: newMasks.length > 0 ? newMasks[0].id : null }),
      },
    });
  };

  const handleMaskCreate = (newMask: Partial<Mask>) => {
    if (!selectedClip || !asccdlEffect) return;

    const maskId = `asccdl-mask-${Date.now()}`;
    const mask: Mask = {
      id: maskId,
      name: newMask.name || "ASC CDL Mask",
      enabled: true,
      type: newMask.type || "rectangle",
      shape: newMask.shape || "rect",
      centerX: newMask.centerX ?? 50,
      centerY: newMask.centerY ?? 50,
      radiusX: newMask.radiusX ?? 25,
      radiusY: newMask.radiusY ?? 25,
      x: newMask.x ?? 0,
      y: newMask.y ?? 0,
      width: newMask.width ?? 50,
      height: newMask.height ?? 50,
      cornerRadius: 0,
      points: newMask.points || [],
      closed: newMask.closed ?? false,
      feather: newMask.feather ?? 0,
      opacity: newMask.opacity ?? 100,
      expansion: newMask.expansion ?? 0,
      inverted: newMask.inverted ?? false,
    };
    dispatch({
      type: "UPDATE_EFFECT",
      payload: {
        clipId: selectedClip.id,
        effectId: asccdlEffect.id,
        params: withEffectMasks({ masks: [...asccdlMasks.masks, mask], activeMaskId: maskId }),
      },
    });
  };

  // ─── Opacity mask handlers (dispatch to clip details) ───
  const opacityMasks: ClipMasks = (selectedClipMasks as ClipMasks) ?? { masks: [], activeMaskId: null };

  const handleOpacityMaskChange = useCallback((maskId: string, updates: Partial<Mask>) => {
    if (!selectedClip) return;
    const updatedMasks = opacityMasks.masks.map(m =>
      m.id === maskId ? { ...m, ...updates } : m
    );
    dispatch(updateDetails(selectedClip.id, { masks: { ...opacityMasks, masks: updatedMasks } }));
  }, [selectedClip, opacityMasks, dispatch]);

  const handleOpacityMaskCreate = useCallback((newMask: Partial<Mask>) => {
    if (!selectedClip) return;
    const maskId = `opacity-mask-${Date.now()}`;
    const mask: Mask = {
      id: maskId,
      name: newMask.name || `Mask (${String(opacityMasks.masks.length + 1).padStart(2, "0")})`,
      enabled: true,
      type: newMask.type || "oval",
      shape: newMask.shape || "ellipse",
      centerX: newMask.centerX ?? canvasSize!.width / 2,
      centerY: newMask.centerY ?? canvasSize!.height / 2,
      radiusX: newMask.radiusX ?? canvasSize!.width * 0.3,
      radiusY: newMask.radiusY ?? canvasSize!.height * 0.3,
      x: newMask.x ?? canvasSize!.width * 0.2,
      y: newMask.y ?? canvasSize!.height * 0.2,
      width: newMask.width ?? canvasSize!.width * 0.6,
      height: newMask.height ?? canvasSize!.height * 0.6,
      cornerRadius: 0,
      points: newMask.points || [],
      closed: newMask.closed ?? false,
      feather: newMask.feather ?? 0,
      opacity: newMask.opacity ?? 100,
      expansion: newMask.expansion ?? 0,
      inverted: newMask.inverted ?? false,
    };
    dispatch(updateDetails(selectedClip.id, {
      masks: { masks: [...opacityMasks.masks, mask], activeMaskId: maskId },
    }));
    exitDrawingMode();
  }, [selectedClip, opacityMasks, canvasSize, dispatch, exitDrawingMode]);

  const handleOpacityMaskDelete = useCallback((maskId: string) => {
    if (!selectedClip) return;
    const newMasks = opacityMasks.masks.filter(m => m.id !== maskId);
    dispatch(updateDetails(selectedClip.id, {
      masks: { masks: newMasks, activeMaskId: newMasks.length > 0 ? newMasks[0].id : null },
    }));
  }, [selectedClip, opacityMasks, dispatch]);

  const handleOpacityMaskSelect = useCallback((maskId: string) => {
    if (!selectedClip) return;
    dispatch(updateDetails(selectedClip.id, {
      masks: { ...opacityMasks, activeMaskId: maskId },
    }));
  }, [selectedClip, opacityMasks, dispatch]);

  // ─── Effect mask handlers (canonical mask system, target = applied effect).
  // Same ClipMasks schema + MaskOverlay as opacity masks; commits to
  // effect.params.effectMasks instead of clip.details.masks. ───
  const maskTargetClipId = drawingTarget?.clipId ?? activeMaskTarget?.clipId ?? null;
  const maskTargetEffectId = drawingTarget?.effectId ?? activeMaskTarget?.effectId ?? null;
  const maskTargetEffect = (maskTargetClipId && maskTargetEffectId)
    ? clips.find((c: any) => c.id === maskTargetClipId)?.appliedEffects?.find((e: any) => e.id === maskTargetEffectId) ?? null
    : null;
  const effectMasksBag: ClipMasks = ((maskTargetEffect?.params as any)?.effectMasks as ClipMasks) ?? { masks: [], activeMaskId: null };
  // Drawing mode belongs to exactly one target: an effect when the context
  // carries an effectId, otherwise clip-level (opacity) masks.
  const isEffectDrawMode = isDrawingMode && !!drawingTarget?.effectId;
  const isClipDrawMode = isDrawingMode && !drawingTarget?.effectId;

  const handleEffectMaskChange = useCallback((maskId: string, updates: Partial<Mask>) => {
    if (!maskTargetClipId || !maskTargetEffect) return;
    const updatedMasks = effectMasksBag.masks.map(m =>
      m.id === maskId ? { ...m, ...updates } : m
    );
    dispatch({
      type: "UPDATE_EFFECT",
      payload: {
        clipId: maskTargetClipId,
        effectId: maskTargetEffect.id,
        params: { ...(maskTargetEffect.params ?? {}), effectMasks: { ...effectMasksBag, masks: updatedMasks } },
      },
    });
  }, [maskTargetClipId, maskTargetEffect, effectMasksBag, dispatch]);

  const handleEffectMaskCreate = useCallback((newMask: Partial<Mask>) => {
    if (!maskTargetClipId || !maskTargetEffect || !canvasSize) return;
    const maskId = `effect-mask-${Date.now()}`;
    const mask: Mask = {
      id: maskId,
      name: newMask.name || `Mask (${String(effectMasksBag.masks.length + 1).padStart(2, "0")})`,
      enabled: true,
      type: newMask.type || "oval",
      shape: newMask.shape || "ellipse",
      centerX: newMask.centerX ?? canvasSize.width / 2,
      centerY: newMask.centerY ?? canvasSize.height / 2,
      radiusX: newMask.radiusX ?? canvasSize.width * 0.3,
      radiusY: newMask.radiusY ?? canvasSize.height * 0.3,
      x: newMask.x ?? canvasSize.width * 0.2,
      y: newMask.y ?? canvasSize.height * 0.2,
      width: newMask.width ?? canvasSize.width * 0.6,
      height: newMask.height ?? canvasSize.height * 0.6,
      cornerRadius: 0,
      points: newMask.points || [],
      closed: newMask.closed ?? false,
      feather: newMask.feather ?? 0,
      opacity: newMask.opacity ?? 100,
      expansion: newMask.expansion ?? 0,
      inverted: newMask.inverted ?? false,
    };
    dispatch({
      type: "UPDATE_EFFECT",
      payload: {
        clipId: maskTargetClipId,
        effectId: maskTargetEffect.id,
        params: { ...(maskTargetEffect.params ?? {}), effectMasks: { masks: [...effectMasksBag.masks, mask], activeMaskId: maskId } },
      },
    });
    exitDrawingMode();
  }, [maskTargetClipId, maskTargetEffect, effectMasksBag, canvasSize, dispatch, exitDrawingMode]);

  const handleEffectMaskDelete = useCallback((maskId: string) => {
    if (!maskTargetClipId || !maskTargetEffect) return;
    const newMasks = effectMasksBag.masks.filter(m => m.id !== maskId);
    dispatch({
      type: "UPDATE_EFFECT",
      payload: {
        clipId: maskTargetClipId,
        effectId: maskTargetEffect.id,
        params: { ...(maskTargetEffect.params ?? {}), effectMasks: { masks: newMasks, activeMaskId: newMasks.length > 0 ? newMasks[0].id : null } },
      },
    });
  }, [maskTargetClipId, maskTargetEffect, effectMasksBag, dispatch]);

  const handleEffectMaskSelect = useCallback((maskId: string) => {
    if (!maskTargetClipId || !maskTargetEffect) return;
    dispatch({
      type: "UPDATE_EFFECT",
      payload: {
        clipId: maskTargetClipId,
        effectId: maskTargetEffect.id,
        params: { ...(maskTargetEffect.params ?? {}), effectMasks: { ...effectMasksBag, activeMaskId: maskId } },
      },
    });
  }, [maskTargetClipId, maskTargetEffect, effectMasksBag, dispatch]);

  const handleTextChange = (id: string, _: string) => {
    const elRef = document.querySelector(`.id-${id}`) as HTMLDivElement;
    const containerDiv = elRef?.firstElementChild?.firstElementChild as HTMLDivElement;
    const textDiv = elRef?.firstElementChild?.firstElementChild?.firstElementChild?.firstElementChild?.firstElementChild as HTMLDivElement;

    if (!elRef || !textDiv) return;

    const {
      fontFamily, fontSize, fontWeight, letterSpacing,
      lineHeight, textShadow, webkitTextStroke, textTransform,
    } = textDiv.style;
    if (!elRef.innerText) return;

    const words = elRef.innerText.split(/\s+/);
    const longestWord = words.reduce(
      (longest, word) => (word.length > longest.length ? word : longest), ""
    );

    const tempDiv = document.createElement("div");
    tempDiv.style.cssText = `visibility:hidden;position:absolute;top:-1000px;font-size:${fontSize};font-family:${fontFamily};font-weight:${fontWeight};letter-spacing:${letterSpacing}`;
    tempDiv.textContent = longestWord;
    document.body.appendChild(tempDiv);
    const wordWidth = tempDiv.offsetWidth;
    document.body.removeChild(tempDiv);

    const currentWidth = elRef.clientWidth;
    if (wordWidth > currentWidth) {
      elRef.style.width = `${wordWidth}px`;
      textDiv.style.width = `${wordWidth}px`;
      if (containerDiv) containerDiv.style.width = `${wordWidth}px`;
    }

    const newHeight = calculateTextHeight({
      family: fontFamily, fontSize, fontWeight, letterSpacing, lineHeight,
      text: elRef.innerText || "", textShadow, webkitTextStroke,
      width: elRef.style.width, id, textTransform,
    });
    const currentHeight = elRef.clientHeight;
    if (newHeight > currentHeight) {
      elRef.style.height = `${newHeight}px`;
      textDiv.style.height = `${newHeight}px`;
    }
    sceneMoveableRef?.current?.moveable.updateRect();
    sceneMoveableRef?.current?.moveable.forceUpdate();
  };

  const onTextBlur = (id: string, _: string) => {
    const elRef = document.querySelector(`.id-${id}`) as HTMLDivElement;
    const textDiv = elRef?.firstElementChild?.firstElementChild?.firstElementChild as HTMLDivElement;

    if (!elRef || !textDiv) return;

    const {
      fontFamily, fontSize, fontWeight, letterSpacing,
      lineHeight, textShadow, webkitTextStroke, textTransform,
    } = textDiv.style;
    const { width } = elRef.style;
    if (!elRef.innerText) return;

    const newHeight = calculateTextHeight({
      family: fontFamily, fontSize, fontWeight, letterSpacing, lineHeight,
      text: elRef.innerText || "", textShadow, webkitTextStroke, width, id, textTransform,
    });

    // Dispatch engine command — no Zustand write
    dispatch(updateDetails(id, { height: newHeight, text: elRef.innerText }));

    sceneMoveableRef?.current?.moveable.updateRect();
    sceneMoveableRef?.current?.moveable.forceUpdate();
  };

  const transitions = useEngineSelector(selectTransitions);

  // Expand merged clips to their children for rendering
  const expandedClips = useMemo(() => {
    const result: typeof clips = [];
    for (const clip of clips) {
      if (clip.isMerged && clip.mergedClipData) {
        // Recursively expand children (in case of chained merges)
        const expandChild = (child: typeof clips[number]) => {
          if (child.isMerged && child.mergedClipData) {
            for (const grandchild of child.mergedClipData) {
              expandChild(grandchild);
            }
          } else {
            result.push(child);
          }
        };
        for (const child of clip.mergedClipData) {
          expandChild(child);
        }
      } else {
        result.push(clip);
      }
    }
    return result;
  }, [clips]);

  // Filter clips - show if current time is within clip duration, OR if within a transition overlap.
  // Uses a dedicated filter instance (via createClipFilter) so the
  // "ACTIVE CLIPS CHANGED" detection does not leak to other callers
  // (e.g. the bake engine).
  const clipFilterState = useMemo(() => createClipFilter(), []);

  // ── Bug B: live-path boundary hold ──
  // Identify clips that are the OUTGOING end of a same-track plain cut (no
  // WebGL transition between them and the next clip). These clips get their
  // active window extended by BOUNDARY_HOLD_MS so they stay mounted past
  // their logical end, covering the incoming clip's <video> seek gap.
  const webglTransitionClipIds = useMemo(() => {
    const ids = new Set<string>();
    for (const t of transitions) {
      if (!REGISTERED_TRANSITION_KINDS.includes(t.kind)) continue;
      if (t.outgoingClipId) ids.add(t.outgoingClipId);
      if (t.incomingClipId) ids.add(t.incomingClipId);
    }
    return ids;
  }, [transitions]);

  const boundaryHoldClipIds = useMemo(() => {
    const t0 = performance.now();
    const ids = new Set<string>();
    for (const a of expandedClips) {
      if (a.type !== "video" && a.type !== "image") continue;
      if (webglTransitionClipIds.has(a.id)) continue;
      const hasFollower = expandedClips.some(
        (b) =>
          b.id !== a.id &&
          (b.type === "video" || b.type === "image") &&
          (b as any).trackId === (a as any).trackId &&
          Math.abs((b.display?.from ?? 0) - (a.display?.to ?? 0)) <
            (1000 / fps) * 1.5,
      );
      if (hasFollower) ids.add(a.id);
    }
    _perfBoundaryHoldMs = performance.now() - t0;
    return ids;
  }, [expandedClips, webglTransitionClipIds]);

  const BOUNDARY_HOLD_MS = (BOUNDARY_HOLD_FRAMES / fps) * 1000;

  const activeClips = useMemo(
    () => {
      const t0 = performance.now();
      const r = filterActiveClipsWithState(expandedClips, transitions, timeMs, clipFilterState, {
        boundaryHoldMs: BOUNDARY_HOLD_MS,
        boundaryHoldClipIds,
      });
      _perfFilterMs = performance.now() - t0;
      return r;
    },
    [expandedClips, transitions, timeMs, clipFilterState, BOUNDARY_HOLD_MS, boundaryHoldClipIds],
  );

  // Native Preview owns the pixels: the covered web composition skips its
  // per-render DOM census, cut diagnostics and clock traces. The layers keep
  // mounting and playing underneath (toggle-back stays instant), but their
  // readiness is meaningless while covered — probing it every render only
  // buys forced layouts on an already saturated main thread.
  const nativeCovered = getVisibleNativePreviewImage() !== null;

  // Phase-B: rendered-layer census — how many active clips actually have a
  // paint-ready media element right now (active but not yet rendered).
  // Enriched with per-clip media-element diagnostics so a black frame can be
  // attributed to the exact failing readiness check. Skipped while covered
  // (see above): every probe below is a DOM read.
  const _csBefore = getClipSourceCounters();
  const _censusStart = performance.now();
  const renderedLayerInfo = nativeCovered ? [] as never[] : activeClips.map((c) => {
    const t = c.type;
    const info: {
      id: string;
      type: string;
      renderable: boolean;
      elementKind: string;
      elementExists: boolean | null;
      containerExists: boolean | null;
      readyState: number | null;
      seeking: boolean | null;
      paused: boolean | null;
      currentTime: number | null;
      videoWidth: number | null;
      videoHeight: number | null;
      naturalWidth: number | null;
      naturalHeight: number | null;
      complete: boolean | null;
      currentSrc: string | null;
      networkState: number | null;
      ended: boolean | null;
      duration: number | null;
      paintRectWidth: number | null;
      paintRectHeight: number | null;
      computedOpacity: string | null;
      computedVisibility: string | null;
      whyNotRenderable: string[];
    } = {
      id: c.id,
      type: t,
      renderable: false,
      elementKind: "none",
      elementExists: null,
      containerExists: null,
      readyState: null,
      seeking: null,
      paused: null,
      currentTime: null,
      videoWidth: null,
      videoHeight: null,
      naturalWidth: null,
      naturalHeight: null,
      complete: null,
      currentSrc: null,
      networkState: null,
      ended: null,
      duration: null,
      paintRectWidth: null,
      paintRectHeight: null,
      computedOpacity: null,
      computedVisibility: null,
      whyNotRenderable: [],
    };
    if (t === "text" || t === "caption" || t === "shape" || t === "adjustment") {
      info.renderable = true; // visual layers always paint
    } else {
      const el = getClipSourceElement(c.id, t);
      if (!el) {
        info.elementKind = "none";
        info.whyNotRenderable.push("no-element");
      } else if (el instanceof HTMLVideoElement) {
        info.elementKind = "video";
        info.readyState = el.readyState;
        info.seeking = el.seeking;
        info.paused = el.paused;
        info.currentTime = el.currentTime;
        info.videoWidth = el.videoWidth;
        info.videoHeight = el.videoHeight;
        if (el.readyState < 2) info.whyNotRenderable.push("readyState<2");
        if (el.seeking) info.whyNotRenderable.push("seeking");
        if (el.videoWidth === 0) info.whyNotRenderable.push("videoWidth=0");
        info.renderable = info.whyNotRenderable.length === 0;
      } else if (el instanceof HTMLImageElement) {
        info.elementKind = "image";
        info.complete = el.complete;
        info.naturalWidth = el.naturalWidth;
        if (!el.complete) info.whyNotRenderable.push("incomplete");
        if (el.naturalWidth === 0) info.whyNotRenderable.push("naturalWidth=0");
        info.renderable = info.whyNotRenderable.length === 0;
      } else if (el instanceof HTMLCanvasElement) {
        info.elementKind = "canvas";
        info.renderable = true;
      } else {
        info.elementKind = "unknown";
        info.whyNotRenderable.push("unknown-element");
      }
    }
    // Raw DOM probe (bypasses getClipSourceElement's readyState>=2 filter) so
    // a present-but-not-ready element is distinguishable from an unmounted one.
    const probe = probeClipSourceDom(c.id, t);
    info.elementExists = probe.elementExists;
    info.containerExists = probe.containerExists;
    info.currentSrc = probe.currentSrc;
    info.networkState = probe.networkState;
    info.ended = probe.ended;
    info.duration = probe.duration;
    info.naturalHeight = probe.naturalHeight;
    info.computedOpacity = probe.computedOpacity;
    info.computedVisibility = probe.computedVisibility;
    info.paintRectWidth = probe.paintRectWidth;
    info.paintRectHeight = probe.paintRectHeight;
    return info;
  });
  const _censusMs = performance.now() - _censusStart;
  const _csAfter = getClipSourceCounters();
  const _censusGscMs = _csAfter.ms - _csBefore.ms;
  const _censusProbeMs = _csAfter.probeMs - _csBefore.probeMs;
  const renderedLayerCount = renderedLayerInfo.filter((r) => r.renderable).length;

  // Publish active-clip census to the HUD (visible at the exact black frame).
  // Skipped while the native raster covers the monitor: the census was not
  // computed, and a covered web layer must not report an "empty window".
  if (!nativeCovered) {
    handoffTelemetry.activeClipCount = activeClips.length;
    handoffTelemetry.renderedLayerCount = renderedLayerCount;
    handoffTelemetry.boundaryHoldCount = boundaryHoldClipIds.size;
    // Authoritative "is anything painting" signal: when there are active clips
    // but zero renderable layers, the frame is black.
    handoffTelemetry.emptyWindow = activeClips.length > 0 && renderedLayerCount === 0;
  }

  // Log active clips per frame (throttled to avoid flooding)
  dbgThrottled("comp", `Active clips per frame`, {
    timeMs: timeMs.toFixed(1),
    activeClipCount: activeClips.length,
    renderedLayerCount,
    activeClipIds: activeClips.map(c => c.id),
    activeClipTypes: activeClips.map(c => `${c.id}(${c.type})`),
    activeClipRanges: activeClips.map(c => ({
      id: c.id,
      from: c.display.from,
      to: c.display.to,
    })),
    totalClips: clips.length,
    totalTransitions: transitions.length,
    displayFrame,
  });

  // Plain-cut handoff capture: run on EVERY cut (not only when a render-layer
  // gap already exists), so the common "incoming briefly unready then fine" case
  // is captured. Trigger while a boundary hold is active OR the playhead is
  // within 200ms of any clip's start (the cut window). Suspended while the
  // native raster covers the monitor — the DOM probes below are meaningless
  // for covered layers and cost a querySelectorAll plus two element probes.
  const cutInProgress =
    !nativeCovered &&
    (boundaryHoldClipIds.size > 0 ||
      activeClips.some((c) => {
        const from = c.display?.from ?? 0;
        return Math.abs(timeMs - from) < 200;
      }));
  if (cutInProgress) {
    const now = performance.now();
    if (now - lastGapLogTs > 100) {
      lastGapLogTs = now;
      // Decisive cut diagnostic: label outgoing/incoming by start time and
      // report the RAW DOM state (bypassing readyState>=2) so we can tell
      // "A's <video> was unmounted" (Case A) from "A exists but draws black"
      // (Case B). This is the one capture that resolves the plain-cut blackout.
      // Label outgoing/incoming by start time, but prefer VIDEO clips so the
      // cut identity matches the player detector (which only tracks video
      // clips). At a plain cut an audio clip can share the display.from; without
      // this filter cutVidIdentity.incomingClipId would point at the audio clip
      // and detectorMatchesComposition would be falsely false.
      const videoClips = activeClips.filter((c) => c.type === "video");
      const byStart = [...(videoClips.length ? videoClips : activeClips)].sort(
        (a, b) => (a.display?.from ?? 0) - (b.display?.from ?? 0),
      );
      const outgoing = byStart[0];
      const incoming = byStart[byStart.length - 1];
      const outgoingProbe = probeClipSourceDom(outgoing.id, outgoing.type);
      const incomingProbe = probeClipSourceDom(incoming.id, incoming.type);
      // Model/DOM mismatch audit: what the timeline model says is active, vs
      // what is actually mounted in the DOM right now.
      const activeClipIds = activeClips.map((c) => c.id);
      const renderedClipIds = Array.from(
        document.querySelectorAll<HTMLElement>("[data-clip-id]"),
      ).map((el) => el.getAttribute("data-clip-id") ?? "");
      const missingFromDom = activeClipIds.filter(
        (id) => !renderedClipIds.includes(id),
      );
      dbg("comp", `CUT DIAGNOSTIC`, {
        timeMs: timeMs.toFixed(1),
        displayFrame,
        activeClipCount: activeClips.length,
        renderedLayerCount,
        boundaryHoldClipIds: [...boundaryHoldClipIds],
        activeClipIds,
        renderedClipIds,
        missingFromDom,
        outgoing: {
          id: outgoing.id,
          type: outgoing.type,
          from: outgoing.display?.from,
          to: outgoing.display?.to,
          isHold: boundaryHoldClipIds.has(outgoing.id),
          probe: outgoingProbe,
        },
        incoming: {
          id: incoming.id,
          type: incoming.type,
          from: incoming.display?.from,
          to: incoming.display?.to,
          probe: incomingProbe,
        },
      });
      handoffTelemetry.cutDiagnostic = {
        timeMs: timeMs.toFixed(1),
        frame: displayFrame,
        boundaryHoldClipIds: [...boundaryHoldClipIds],
        activeClipIds,
        renderedClipIds,
        outgoing: outgoingProbe,
        incoming: incomingProbe,
      };

      // ── Cut-handoff media-sync capture (the decisive remount/readyState
      // probe at the first bad frame after a cut) ──
      const sameElement =
        outgoingProbe.elementId != null &&
        incomingProbe.elementId != null &&
        outgoingProbe.elementId === incomingProbe.elementId;
      handoffTelemetry.cutVidIdentity = {
        outgoingClipId: outgoing.id,
        outgoingVidId: outgoingProbe.elementId,
        outgoingAgeMs: outgoingProbe.elementAgeMs,
        incomingClipId: incoming.id,
        incomingVidId: incomingProbe.elementId,
        incomingAgeMs: incomingProbe.elementAgeMs,
        sameElement,
      };
      handoffTelemetry.cutIncomingReadyState = incomingProbe.readyState ?? -1;
      handoffTelemetry.cutIncomingSeeking = incomingProbe.seeking ?? false;
      handoffTelemetry.cutIncomingCurrentTimeMs =
        incomingProbe.currentTime != null ? incomingProbe.currentTime * 1000 : null;
      handoffTelemetry.cutIncomingVideoWidth = incomingProbe.videoWidth ?? 0;
      handoffTelemetry.cutIncomingPaused = incomingProbe.paused ?? true;
      // Audio witness: live producer = incoming clip's <video>; cached producer
      // = the separate <audio> element (published from player.tsx).
      handoffTelemetry.audioLivePaused = incomingProbe.paused;
      const incomingReady = (incomingProbe.readyState ?? 0) >= 2;
      const audioDrop =
        handoffTelemetry.audioCachedPaused === true &&
        handoffTelemetry.audioLivePaused === true;
      handoffTelemetry.audioDropWindow = audioDrop;

      // Sparse, high-signal marker — fires only when the cut shows the
      // black-frame preconditions (new element not ready, or silent audio).
      const blackRisk =
        (sameElement === false && (!incomingReady || incomingProbe.seeking === true)) ||
        audioDrop;
      if (blackRisk) {
        dbg("comp", "[Cut:MEDIA-HANDOFF] BLACK/GLITCH RISK", {
          timeMs: timeMs.toFixed(1),
          frame: displayFrame,
          outgoingClipId: outgoing.id,
          outgoingVidId: outgoingProbe.elementId,
          incomingClipId: incoming.id,
          incomingVidId: incomingProbe.elementId,
          sameElement,
          incomingAgeMs: incomingProbe.elementAgeMs,
          incomingReadyState: incomingProbe.readyState,
          incomingSeeking: incomingProbe.seeking,
          incomingCurrentTimeMs: incomingProbe.currentTime,
          audioCachedPaused: handoffTelemetry.audioCachedPaused,
          audioLivePaused: handoffTelemetry.audioLivePaused,
          audioDropWindow: audioDrop,
          boundaryHoldClipIds: [...boundaryHoldClipIds],
        });
      }

      dbg("comp", `RENDERED LAYER GAP`, {
        timeMs: timeMs.toFixed(1),
        displayFrame,
        playheadMs: timeMs,
        activeClipCount: activeClips.length,
        renderedLayerCount,
        perClip: renderedLayerInfo,
      });
    }
  }

  // ── 5-FRAME CUT-WINDOW TRACE (plain-cut visibility/z-order diagnosis) ──
  // Captures the exact per-frame state for frames -2..+2 around each cut so a
  // single-tick presentation error (jump / flash / overlap / ghost) is visible.
  // Phase-2 focus: prove WHICH clip owns the top pixel during the (by-design)
  // 2-layer overlap window. The decisive test:
  //   - renderedLayerCount==2 AND topPixelClipId !== outgoing  => z-order flip (#1)
  //   - topPixelClipId==outgoing but canPaintFrameOut false at hold entry  => clamp-seek transparency (#2)
  //   - topPixelClipId==incoming while canPaintFrameIn==false  => incoming revealed unpaintable (#3)
  // Fires once per (cut, frameOffset); cleared when outside the window.
  const frameWindowLogRef = useRef<Set<string>>(new Set());
  {
    const cutVidClips = activeClips.filter((c) => c.type === "video");
    const byStart = [...(cutVidClips.length ? cutVidClips : activeClips)].sort(
      (a, b) => (a.display?.from ?? 0) - (b.display?.from ?? 0),
    );
    const inc = byStart[byStart.length - 1];
    const out = byStart[0];
    if (inc && out) {
      const cFrom = inc.display?.from ?? 0;
      const fMs = 1000 / (fps || 30);
      const offset = Math.round((timeMs - cFrom) / fMs);
      if (offset >= -2 && offset <= 2) {
        const key = `${cFrom}:${offset}`;
        if (!frameWindowLogRef.current.has(key)) {
          frameWindowLogRef.current.add(key);
          const pOut = probeClipSourceDom(out.id, out.type);
          const pIn = probeClipSourceDom(inc.id, inc.type);
          // Audio handoff: a split clip creates a paired AUDIO boundary at the
          // same timestamp, so the remaining cut artifact may be an audio seam
          // gap (Audio A ends, Audio B starts late) rather than visual. Find the
          // audio clips sharing the same display.from as the video out/in, and
          // probe their native <audio> elements.
          const audioOut = activeClips.find(
            (c) =>
              c.type === "audio" &&
              Math.abs((c.display?.from ?? 0) - (out.display?.from ?? 0)) < 1,
          );
          const audioInc = activeClips.find(
            (c) =>
              c.type === "audio" &&
              Math.abs((c.display?.from ?? 0) - (inc.display?.from ?? 0)) < 1,
          );
          const aOut = audioOut ? probeAudioClipDom(audioOut.id) : null;
          const aIn = audioInc ? probeAudioClipDom(audioInc.id) : null;
          const cv = handoffTelemetry.cutVidIdentity;
          // Recompute the exact z-index each clip receives in the render map
          // (same formula as the render loop at ~1571-1572) so we can determine
          // who actually owns the top pixel, independent of CSS stacking quirks.
          const zIndexOf = (clip: { trackId?: string; type?: string; id: string }) => {
            const trackOrder = Math.max(0, tracks.findIndex((t) => t.id === (clip.trackId ?? "")));
            const typeOffset =
              clip.type === "text" || clip.type === "caption" ? 20
                : clip.type === "colormatte" || clip.type === "adjustment" ? 10
                : 1;
            const isOutgoingCut = boundaryHoldClipIds.has(clip.id);
            return trackOrder * 100 + typeOffset + (isOutgoingCut ? BOUNDARY_HOLD_Z : 0);
          };
          // Top pixel must be computed from VISUAL layers only — an audio clip
          // (typeOffset 1, track N => z = N*100+1) can otherwise win the max-z
          // contest and report "the audio companion owns the top pixel", which is
          // impossible and invalidates the diagnostic. Restrict to paint-bearing
          // clip types.
          const VISUAL_TYPES = new Set([
            "video", "image", "colormatte", "adjustment", "text", "caption", "shape",
          ]);
          const visualClips = activeClips.filter((c) => VISUAL_TYPES.has(c.type));
          const top = visualClips.reduce<{ id: string; z: number; type?: string } | null>(
            (best, c) => {
              const z = zIndexOf(c);
              return !best || z > best.z ? { id: c.id, z, type: c.type } : best;
            },
            null,
          );
          console.warn("[Cut:FRAME-WINDOW]", {
            frameOffset: offset,
            playheadMs: +timeMs.toFixed(1),
            cutFrom: +cFrom.toFixed(1),
            // Outgoing (held, should be on top) identity + geometry
            outgoingClipId: out.id,
            outgoingFrom: out.display?.from ?? null,
            outgoingTo: out.display?.to ?? null,
            outgoingZIndex: zIndexOf(out),
            outgoingHeld: boundaryHoldClipIds.has(out.id),
            canPaintFrameOut: canPaintFrame(out.id),
            outgoingSeeking: (() => {
              const p = probeClipSourceDom(out.id, out.type);
              return p.seeking === true;
            })(),
            outgoingClampSeekCount: handoffTelemetry.clampSeekCount,
            outgoingClampSeekingNow: handoffTelemetry.clampSeekingNow,
            mergedInternalBoundaryOut: mergedInternalBoundaryIds.has(out.id),
            // Incoming (decoding underneath) identity + geometry
            incomingClipId: inc.id,
            incomingFrom: inc.display?.from ?? null,
            incomingTo: inc.display?.to ?? null,
            incomingZIndex: zIndexOf(inc),
            incomingUnderHold: boundaryHoldClipIds.has(out.id),
            canPaintFrameIn: canPaintFrame(inc.id),
            mergedInternalBoundaryIn: mergedInternalBoundaryIds.has(inc.id),
            // The decisive field: which VISUAL clip actually owns the top pixel
            topPixelClipId: top?.id ?? null,
            topPixelZIndex: top?.z ?? null,
            topPixelType: top?.type ?? null,
            topPixelIsOutgoingOrIncoming:
              top?.id === out.id || top?.id === inc.id,
            sameTrack: out.trackId === inc.trackId,
            // Existing media-sync fields
            outgoingCurrentTimeMs:
              pOut.currentTime != null ? +(pOut.currentTime * 1000).toFixed(1) : null,
            incomingCurrentTimeMs:
              pIn.currentTime != null ? +(pIn.currentTime * 1000).toFixed(1) : null,
            sameElement:
              cv && cv.outgoingClipId === out.id && cv.incomingClipId === inc.id
                ? cv.sameElement
                : null,
            holdCachedFrame: handoffTelemetry.holdCachedFrame,
            cachedPainting: handoffTelemetry.cachedPainting,
            livePainting: handoffTelemetry.livePainting,
            outSourceType: handoffTelemetry.outSourceType,
            inSourceType: handoffTelemetry.inSourceType,
            renderedLayerCount: handoffTelemetry.renderedLayerCount,
            // Audio handoff (a split creates a paired AUDIO boundary at the same
            // cut timestamp): attribute an audio seam gap vs a hold-paused-audio
            // artifact. seamHolding = the seam hold has engaged (playback paused).
            seamHolding: handoffTelemetry.cutMediaPacing.holding,
            audioOutExists: aOut?.elementExists ?? false,
            audioOutCurrentTimeMs:
              aOut?.currentTime != null ? +(aOut.currentTime * 1000).toFixed(1) : null,
            audioOutPaused: aOut?.paused ?? null,
            audioOutReadyState: aOut?.readyState ?? null,
            audioOutEnded: aOut?.ended ?? null,
            audioOutRemainingMs:
              aOut && aOut.currentTime != null && aOut.duration != null && isFinite(aOut.duration)
                ? +((aOut.duration - aOut.currentTime) * 1000).toFixed(1)
                : null,
            audioInExists: aIn?.elementExists ?? false,
            audioInCurrentTimeMs:
              aIn?.currentTime != null ? +(aIn.currentTime * 1000).toFixed(1) : null,
            audioInPaused: aIn?.paused ?? null,
            audioInReadyState: aIn?.readyState ?? null,
            audioInEnded: aIn?.ended ?? null,
            audioInElapsedMs:
              aIn?.currentTime != null ? +(aIn.currentTime * 1000).toFixed(1) : null,
            audioBothPausedDuringHold:
              !!handoffTelemetry.cutMediaPacing.holding &&
              aOut?.paused === true &&
              aIn?.paused === true,
          });
        }
      } else {
        frameWindowLogRef.current.clear();
      }
    }
  }

  // Post-commit DOM audit (runs AFTER React commits, so it reflects the real
  // mounted tree — no one-frame render-lag). Directly answers the user's
  // central contradiction: "activeClips=2 but both wrappers missing". Lists
  // every clip actually in the DOM and diffs against the model's active set.
  useEffect(() => {
    if (!handoffTelemetry.emptyWindow) return;
    const rendered = Array.from(
      document.querySelectorAll<HTMLElement>("[data-clip-id]"),
    ).map((el) => el.getAttribute("data-clip-id") ?? "");
    const active = activeClips.map((c) => c.id);
    dbg("comp", `POST-COMMIT DOM AUDIT`, {
      timeMs: timeMs.toFixed(1),
      displayFrame,
      activeClipIds: active,
      renderedClipIds: rendered,
      missingFromDom: active.filter((id) => !rendered.includes(id)),
      extraInDom: rendered.filter((id) => !active.includes(id)),
    });
  }, [activeClips, renderedLayerCount, timeMs, displayFrame]);

  // ── Playback-time media-synchronization diagnostic (Bug B follow-up) ──
  // Static frame-stepping is now clean, but continuous playback still flickers.
  // Hypothesis: a real-time preview-sync issue (seek lag / desync / RAF
  // starvation at the cut), not a clip-boundary bug. This samples, during
  // playback and near a cut, whether each media element tracks the playhead
  // (its currentTime ≈ expected source time) and whether a seek/frame-skip
  // occurs. Routed through the user's five playback questions.
  const frameDelta = displayFrame - lastPlayheadFrame;
  lastPlayheadFrame = displayFrame;
  if (isPlaying && Math.abs(frameDelta) > 1.5) {
    dbgThrottled("raf", `FRAME SKIP`, {
      from: displayFrame - frameDelta,
      to: displayFrame,
      delta: frameDelta,
      timeMs,
    });
    handoffTelemetry.playbackFrameSkip = frameDelta;
  } else if (isPlaying) {
    // Fix C diagnostic: FRAME DOUBLE / BLINK. A presented (Remotion render)
    // frame that did NOT advance while the engine/timeline playhead DID move
    // means the composition showed a repeated frame as time progressed — the
    // visible "doubling". Triggered when the render clock (displayFrame) lags
    // the timeline clock (playheadFrame) by more than a frame while the render
    // frame itself is stuck.
    const playheadFrame = (enginePlayheadMs / 1000) * fps;
    const renderLag = playheadFrame - displayFrame;
    if (Math.abs(frameDelta) < 0.4 && renderLag > 1) {
      dbgThrottled("raf", `FRAME DOUBLE`, {
        renderedFrame: displayFrame,
        playheadFrame: +playheadFrame.toFixed(2),
        renderLag: +renderLag.toFixed(2),
        timeMs: +timeMs.toFixed(1),
      });
      handoffTelemetry.playbackFrameDouble =
        (handoffTelemetry.playbackFrameDouble ?? 0) + 1;
    }
  } else if (!isPlaying) {
    handoffTelemetry.playbackFrameSkip = null;
    handoffTelemetry.playbackFrameDouble = 0;
  }
  if (isPlaying) {
    // Suspended while covered: per-clip DOM probes every render through the
    // cut window for layers nobody can see.
    const cutNear =
      !nativeCovered &&
      activeClips.some((c) => {
        const to = c.display?.to ?? 0;
        const from = c.display?.from ?? 0;
        return Math.abs(timeMs - to) < 200 || Math.abs(timeMs - from) < 200;
      });
    if (cutNear) {
      // Three clocks, sampled every render frame through the cut (gated to a
      // cut window so it's a focused trace, not a flood):
      //   1. playheadFrame      — engine playhead (ui.isPlaying timeline clock)
      //   2. renderFrame        — Remotion render frame (displayFrame) that
      //                           actually drives clip filtering/rendering
      //   3. actualMs (per clip)— each <video>.currentTime (the media clock)
      // playheadRenderDelta tells us if the timeline clock leads/lags the
      // render clock; mediaDelta tells us if the media clock lags the render.
      const playheadFrame = (enginePlayheadMs / 1000) * fps;
      const renderFrame = displayFrame;
      const playheadRenderDelta = renderFrame - playheadFrame;
      const clocks = activeClips
        .filter((c) => c.type === "video" || c.type === "image")
        .map((c) => {
          const p = probeClipSourceDom(c.id, c.type);
          // expected media time (ms) derived from the RENDER clock (timeMs)
          const expectedMs = (c.trim?.from ?? 0) + (timeMs - (c.display?.from ?? 0));
          const actualMs = p.currentTime != null ? p.currentTime * 1000 : null;
          const mediaDelta = actualMs != null ? actualMs - expectedMs : null;
          return {
            id: c.id,
            hold: boundaryHoldClipIds.has(c.id),
            expectedMs: +expectedMs.toFixed(1),
            actualMs: actualMs != null ? +actualMs.toFixed(1) : null,
            mediaDelta: mediaDelta != null ? +mediaDelta.toFixed(1) : null,
            rs: p.readyState,
            seeking: p.seeking,
            ended: p.ended,
            el: p.elementExists,
          };
        });
      // The outgoing (held) clip is past its media end by design; the incoming
      // clips are the authority for "is the media tracking the render clock?"
      const monitored = clocks.filter((s) => !s.hold);
      const maxMediaDelta = monitored.reduce(
        (m, s) => Math.max(m, Math.abs(s.mediaDelta ?? 0)),
        0,
      );
      handoffTelemetry.playbackSyncMax = +maxMediaDelta.toFixed(3);
      dbg("comp", `CLOCK TRACE`, {
        timeMs: +timeMs.toFixed(1),
        playheadFrame: +playheadFrame.toFixed(2),
        renderFrame,
        playheadRenderDelta: +playheadRenderDelta.toFixed(2),
        maxMediaDelta: +maxMediaDelta.toFixed(1),
        clocks,
        // Per-frame cost of each suspect operation (playback-stall hunt):
        //   filterMs      — filterActiveClipsWithState
        //   boundaryHoldMs— boundaryHoldClipIds useMemo
        //   censusMs      — whole rendered-layer census (.map)
        //   gscMs         — getClipSourceElement cost *inside* the census
        //   probeMs       — probeClipSourceDom cost *inside* the census
        //   renderMs      — React Profiler actualDuration (PRIOR commit)
        //   bodyJsMs      — composition function-body JS to this log
        // If these are all tiny (<5ms) but FRAME SKIP is 54-86ms, the stall is
        // NOT in our JS — it's media decode/seek/layout outside React render.
        cutTiming: {
          filterMs: +_perfFilterMs.toFixed(2),
          boundaryHoldMs: +_perfBoundaryHoldMs.toFixed(2),
          censusMs: +_censusMs.toFixed(2),
          gscMs: +_censusGscMs.toFixed(2),
          probeMs: +_censusProbeMs.toFixed(2),
          renderMs: +_perfRenderMs.toFixed(2),
          bodyJsMs: +(performance.now() - _cutTraceStart).toFixed(2),
        },
      });
    } else {
      handoffTelemetry.playbackSyncMax = 0;
      // MID-CLIP RENDER TIMING (Test 1/3 support): the CLOCK TRACE above only
      // fires within ±200ms of a cut, so mid-clip playback yields no renderMs
      // sample. Log JUST the React/app-side cost (Profiler renderMs + JS body
      // time + filter/census) on a ~250ms throttle — crucially NO DOM probes,
      // because probing is the ambient cost we're trying to measure and would
      // distort the number. If mid-clip renderMs is tiny but FRAME SKIP is
      // 50-80ms, the cost is outside React render (media decode / SET_PLAYHEAD
      // store-subscriber wakeups / WebGL), not the composition render.
      const nowTs = performance.now();
      if (nowTs - _lastRenderTimingTs > 250) {
        _lastRenderTimingTs = nowTs;
        const playheadFrame = (enginePlayheadMs / 1000) * fps;
        dbg("comp", `RENDER TIMING (mid-clip)`, {
          timeMs: +timeMs.toFixed(1),
          playheadRenderDelta: +(displayFrame - playheadFrame).toFixed(2),
          activeClips: activeClips.length,
          renderMs: +_perfRenderMs.toFixed(2),
          bodyJsMs: +(nowTs - _cutTraceStart).toFixed(2),
          filterMs: +_perfFilterMs.toFixed(2),
          censusMs: +_censusMs.toFixed(2),
        });
      }
    }
  }

  // ── Media-clock stall monitor (playback-stall hunt, bucket: media decode) ─
  // Independent of the render path. A ~50ms interval samples each active
  // video/image element's currentTime and compares it to the expected source
  // time mapped from the engine playhead (same mapping the CLOCK TRACE uses).
  // Aggregates 1s windows of max media-clock lag and "frozen" samples
  // (playhead advanced >= 1 frame while the media advanced < half a frame =
  // decode/seek stalled). Logs ONLY when a real stall is present, so a clean
  // window stays silent. probeClipSourceDom is layout-free below VERBOSE, so
  // this adds no forced-reflow cost. Because the incoming clip's element may
  // not be mounted during the stall, it counts observed videos (vidCount).
  const activeProbeRef = useRef(activeClips);
  activeProbeRef.current = activeClips;
  useEffect(() => {
    if (!isPlaying) return;
    dbg("comp", "MEDIA MONITOR START");
    const prevMap = new Map<string, { ph: number; actual: number }>();
    const win = { t0: performance.now(), maxLag: 0, frozen: 0, samples: 0, vidCount: 0, prevPh: undefined as number | undefined };
    const iv = setInterval(() => {
      const now = performance.now();
      // Covered layers need no media-clock audit: skip the DOM probes while
      // the native raster owns the monitor. The window bridges keep their
      // last values until Native OFF resumes sampling.
      if (getVisibleNativePreviewImage() !== null) return;
      const phMs = engineStore.getState().ui?.playheadTime ?? 0;
      // Reset the media-lag window on a playhead wrap (loop restart / cut that
      // remounts the video) so a freshly-mounted element at currentTime 0 isn't
      // measured against a mid-clip playhead — that reads as enormous but
      // spurious lag (e.g. 6709ms). Only clears the diagnostic window; no
      // playback behavior changes.
      if (win.prevPh != null && phMs < win.prevPh - 1000) {
        win.maxLag = 0;
        prevMap.clear();
      }
      win.prevPh = phMs;
      let vidCount = 0;
      for (const c of activeProbeRef.current) {
        if (c.type !== "video" && c.type !== "image") continue;
        if (c.type === "video") vidCount++;
        const p = probeClipSourceDom(c.id, c.type);
        if (p.elementKind !== "video" || p.currentTime == null) continue;
        const actualMs = p.currentTime * 1000;
        const expectedMs = (c.trim?.from ?? 0) + (phMs - (c.display?.from ?? 0));
        const lag = Math.abs(actualMs - expectedMs);
        if (lag > win.maxLag) win.maxLag = lag;
        const pr = prevMap.get(c.id);
        if (pr) {
          const phAdv = phMs - pr.ph;
          const vidAdv = actualMs - pr.actual;
          if (phAdv >= 33 && vidAdv < 16) win.frozen++;
        }
        prevMap.set(c.id, { ph: phMs, actual: actualMs });
        win.samples++;
      }
      win.vidCount = vidCount;
      // Window bridge for the FRAME SKIP console lines (debug-logger reads this)
      if (typeof window !== "undefined") {
        (window as any).__mediaPerf = {
          maxLag: win.maxLag,
          frozen: win.frozen,
          samples: win.samples,
          vidCount,
        };
      }
      // Loop-degradation accounting (Issue 2): latest 1s media-lag max.
      handoffTelemetry.mediaMaxLag = win.maxLag;
      if (now - win.t0 >= 1000) {
        if (win.samples > 0 && (win.maxLag > 100 || win.frozen > 0)) {
          dbg("comp", "MEDIA WINDOW SUMMARY", {
            maxLagMs: +win.maxLag.toFixed(1),
            frozenSamples: win.frozen,
            samples: win.samples,
            vidCount: win.vidCount,
          });
        }
        win.t0 = now;
        win.maxLag = 0;
        win.frozen = 0;
        win.samples = 0;
      }
    }, 50);
    return () => clearInterval(iv);
  }, [isPlaying]);

  // ── Incoming-clip media pre-roll (Change C) ───────────────────────────────
  // Warm the incoming clip's media pipeline ahead of a cut so the boundary
  // storm (fetch/seek/decode of the newly-mounted <video>) doesn't land on
  // the main thread synchronously at the seam. Fires once per incoming video
  // clip within ~1s of its start while playing; releases once the clip is on
  // screen and on pause/end. Off-DOM, so it does not perturb the renderMs /
  // FRAME SKIP / MEDIA WINDOW measurements.
  const preloadFired = useRef(new Set<string>());
  const PRELOAD_WINDOW_MS = 1000;
  // Keep the warm-up alive well past the seam. Releasing at +250ms tore the
  // warm <video> down right at the cut; the pacing gate (useMediaPacing) needs
  // it as the incoming-readiness signal through the hold. Bounded so the
  // off-DOM element is reclaimed shortly after the handoff resolves.
  const PRELOAD_RELEASE_MS = 1500;
  useEffect(() => {
    if (!isPlaying) {
      if (preloadFired.current.size > 0) {
        preloadFired.current.clear();
        releaseAllIncomingPreloads();
      }
      return;
    }
    for (const c of clips) {
      if (c.type !== "video") continue;
      const details = (c as any)?.details as { src?: string } | undefined;
      const src = details?.src;
      if (!src) continue;
      const startMs = c.display?.from ?? 0;
      const remaining = startMs - timeMs;
      if (remaining > 0 && remaining < PRELOAD_WINDOW_MS) {
        if (!preloadFired.current.has(c.id)) {
          preloadFired.current.add(c.id);
          preloadIncomingVideo(c.id, src, (c.trim?.from ?? 0) / 1000);
        }
      }
      // Release once the clip is actually on screen (and mounted)
      if (timeMs >= startMs + PRELOAD_RELEASE_MS && preloadFired.current.delete(c.id)) {
        releaseIncomingPreload(c.id);
      }
    }
  }, [timeMs, isPlaying, clips]);

  // Edit-driven warm-up (media lifecycle fix #2): an edit (split/trim/move/
  // clone/delete/link/add/ripple + undo/redo/load) mints NEW nanoid() clip ids
  // for the touched clips, so each is a brand-new <video> the next playback.
  // Warm the current + upcoming clips immediately after the edit (NOT at
  // Play-time) and drop any preloads whose clip was deleted by the edit.
  useEffect(() => {
    const unsub = engineStore.subscribe(
      (state, command) => {
        if (!command || !EDIT_MUTATION_COMMANDS.has(command.type)) return;
        const playheadMs = state.ui?.playheadTime ?? 0;
        preloadAdjacentVideos(state.clips, playheadMs);
        reconcilePreloads(new Set(Object.keys(state.clips)));
      },
      { skipPlayhead: true },
    );
    return unsub;
  }, []);

  // Build a lookup map of clips by id to avoid O(N*M) .find() per frame
  // for the transition-blend step.
  const clipsById = useMemo(() => {
    const m = new Map<string, typeof clips[number]>();
    for (const c of clips) m.set(c.id, c);
    return m;
  }, [clips]);

﻿  // Index transitions by clip id once.  The previous implementation
  // did a linear 	ransitions.find per active clip per frame, which
  // is O(N*M) per render.  For 200 clips x 30 transitions that is
  // 6000 comparisons per frame.  An index makes it 2 lookups per clip.
  const transitionsByClip = useMemo(() => {
    const m = new Map<string, Transition>();
    for (const t of transitions) {
      m.set(t.outgoingClipId, t);
      if (t.incomingClipId) m.set(t.incomingClipId, t);
    }
    return m;
  }, [transitions]);

  // Pre-compute transition blending map per frame so we don't redo the
  // style-string build for every active clip on every render.
  const transitionBlendMap = useMemo(() => {
    const map = new Map<string, React.CSSProperties>();
    for (const clip of activeClips) {
      const transition = transitionsByClip.get(clip.id);
      if (!transition) continue;
      // Skip CSS blending for transitions that have a WebGL shader - the compositor renders them.
      if (REGISTERED_TRANSITION_KINDS.includes(transition.kind)) continue;
      const outgoing = clipsById.get(transition.outgoingClipId);
      if (!outgoing) continue;
      const incoming = transition.incomingClipId ? clipsById.get(transition.incomingClipId) : null;
      if (!incoming) continue;
      const overlap = computeTransitionOverlap(
        transition.alignment as "start" | "center" | "end",
        transition.durationMs,
        outgoing.display.to,
        { display: outgoing.display, trim: outgoing.trim, details: outgoing.details },
        { display: incoming.display, trim: incoming.trim, details: incoming.details },
      );
      // CSS transitions are renderers — use renderWindow for blending
      if (overlap.renderWindow.status === "unrenderable") continue;
      if (timeMs < overlap.renderWindow.start || timeMs > overlap.renderWindow.end) continue;
      const raw = (timeMs - overlap.renderWindow.start) / overlap.renderWindow.duration;
      const p = Math.max(0, Math.min(1, raw));
      const isOutgoing = clip.id === transition.outgoingClipId;
      if (transition.kind === "cross-dissolve" || transition.kind === "fade" || transition.kind === "dip-to-black" || transition.kind === "dip-to-white" || transition.kind === "non-additive-dissolve" || transition.kind === "film-dissolve") {
        map.set(clip.id, { opacity: isOutgoing ? 1 - p : p });
      } else if (transition.kind === "wipe" || transition.kind === "random-wipe") {
        map.set(clip.id, isOutgoing ? { clipPath: "inset(0 " + ((1 - p) * 100) + "% 0 0)" } : { clipPath: "inset(0 0 0 " + (p * 100) + "%)" });
      } else if (transition.kind === "slide" || transition.kind === "push" || transition.kind === "band-slide") {
        if (!isOutgoing) {
          const offset = (1 - p) * 100;
          map.set(clip.id, { transform: "translateX(" + offset + "%)" });
        }
      } else if (transition.kind === "clockWipe" || transition.kind === "clock-wipe") {
        if (isOutgoing) {
          const angle = p * 360;
          const tip = angle > 90 ? "100% 0%" : (50 + 50 * Math.tan(angle * Math.PI / 180)) + "% 0%";
          map.set(clip.id, { clipPath: "polygon(50% 50%, 50% 0%, " + tip + ")" });
        }
      } else {
        map.set(clip.id, { opacity: isOutgoing ? 1 - p : p });
      }
    }
    return map;
  }, [activeClips, transitionsByClip, clipsById, timeMs]);  // Build a track-order map: trackId -> position index (higher = renders on top)
  const trackOrderMap = useMemo(() => {
    const map = new Map<string, number>();
    tracks.forEach((t, i) => map.set(t.id, i));
    return map;
  }, [tracks]);

  // Sort clips by track order so higher tracks render last (on top in DOM).
  // Within the same track, sort by display.from for correct layering.
  const sortedActiveClips = useMemo(() => {
    return [...activeClips].sort((a, b) => {
      const orderA = trackOrderMap.get(a.trackId) ?? 0;
      const orderB = trackOrderMap.get(b.trackId) ?? 0;
      if (orderA !== orderB) return orderA - orderB;
      return a.display.from - b.display.from;
    });
  }, [activeClips, trackOrderMap]);

  // Split-seam fix: fold two adjacent same-source video clips (A1+A2, a plain
  // split) into ONE render segment keyed by A1's id, so the fake cut between the
  // halves does not exist in the render graph. No element unmount/remount, no
  // audio gap. Engine data is never mutated; the merge collapses back to two
  // separate renders as soon as the halves stop being mergeable (trim, effects,
  // transform, opacity, keyframes diverge, a WebGL transition is involved, or
  // either half is selected).
  const { keyframesByClip } = useKeyframeStore();
  const renderClips = useMemo(() => {
    const selectedIds = new Set(selection ?? []);
    const transitionClipIds = new Set<string>();
    for (const t of transitions) {
      if (!REGISTERED_TRANSITION_KINDS.includes(t.kind)) continue;
      if (t.outgoingClipId) transitionClipIds.add(t.outgoingClipId);
      if (t.incomingClipId) transitionClipIds.add(t.incomingClipId);
    }
    return buildMergedRenderClips(sortedActiveClips, {
      selectedIds,
      transitionClipIds,
      hasKeyframes(clipId) {
        const clipKf = (keyframesByClip as any)[clipId];
        if (!clipKf) return false;
        return (Object.values(clipKf as Record<string, { keyframes?: unknown[] }>)).some((t) => (t?.keyframes?.length ?? 0) > 0);
      },
    });
  }, [sortedActiveClips, selection, transitions, keyframesByClip]);

  // Publish which clip ids are the SECOND half of a same-source merge (internal
  // boundary) so the seam-hold (use-media-pacing.ts) can skip those phantom
  // seams. The seam-hold and the cut-window trace read the exported singleton
  // (mergedInternalBoundaryIds), which is updated here after commit.
  useEffect(() => {
    const selectedIds = new Set(selection ?? []);
    const transitionClipIds = new Set<string>();
    for (const t of transitions) {
      if (!REGISTERED_TRANSITION_KINDS.includes(t.kind)) continue;
      if (t.outgoingClipId) transitionClipIds.add(t.outgoingClipId);
      if (t.incomingClipId) transitionClipIds.add(t.incomingClipId);
    }
    const s = new Set<string>();
    buildMergedRenderClips(sortedActiveClips, {
      selectedIds,
      transitionClipIds,
      hasKeyframes(clipId) {
        const clipKf = (keyframesByClip as any)[clipId];
        if (!clipKf) return false;
        return (Object.values(clipKf as Record<string, { keyframes?: unknown[] }>)).some((t) => (t?.keyframes?.length ?? 0) > 0);
      },
    }, s);
    setMergedInternalBoundaryIds(s);
  }, [sortedActiveClips, selection, transitions, keyframesByClip]);

  // Build adjustment layer effects map:
  // For each non-adjustment clip on a video track, collect all enabled effects
  // from adjustment layers that are on video tracks below it and overlap in time.
  const adjustmentEffectsMap = useMemo(() => {
    const map = new Map<string, AppliedEffect[]>();
    const adjustmentLayers = sortedActiveClips.filter(c => c.type === "adjustment");
    if (adjustmentLayers.length === 0) return map;

    for (const clip of sortedActiveClips) {
      if (clip.type === "adjustment") continue;
      const clipTrack = tracks.find(t => t.id === clip.trackId);
      if (!clipTrack || clipTrack.group !== "video") continue;

      const effects: AppliedEffect[] = [];
      for (const adj of adjustmentLayers) {
        const adjTrack = tracks.find(t => t.id === adj.trackId);
        if (!adjTrack || adjTrack.group !== "video") continue;
        // Adjustment effects flow in BOTH directions (matches Premiere/FCPX):
        // the adjustment layer affects every overlapping video clip on any
        // video track, regardless of whether that track is above, below, or
        // the same as the adjustment layer. Only the time window matters.
        // Time overlap check
        if (adj.display.from < clip.display.to && adj.display.to > clip.display.from) {
          const adjEffects = ((adj as any).details?.appliedEffects ?? adj.appliedEffects ?? []).filter((e: any) => e.enabled !== false);
          effects.push(...adjEffects);
        }
      }
      if (effects.length > 0) map.set(clip.id, effects);
    }
    return map;
  }, [sortedActiveClips, tracks]);

  // Track when compositor has successfully rendered its first frame.
  // Defined here (before activeWebGLTransitions) so the memo can read them.
  const [compositorReady, setCompositorReady] = useState(false);

  // Track when the boundary frame check has confirmed DOM B matches the
  // authoritative boundary source time.  compositorReady stays true until
  // boundaryFrameReady is set (the reveal gate).
  const [boundaryFrameReady, setBoundaryFrameReady] = useState(false);
  const boundaryFrameReadyRef = React.useRef(boundaryFrameReady);
  boundaryFrameReadyRef.current = boundaryFrameReady;

  // Resolve ALL WebGL-compatible transitions that are active at the current
  // time. Each entry carries its resolved clips plus explicit sources.
  // Multiple transitions on different clips/tracks may be active at once.
  const activeWebGLTransitions = useMemo(() => {
    const active: Array<{
      transition: Transition;
      outgoing: Clip;
      outgoingSource: TransitionSource;
      incomingSource: TransitionSource;
      interval: { start: number; end: number };
    }> = [];
    for (const transition of transitions) {
      if (!REGISTERED_TRANSITION_KINDS.includes(transition.kind)) continue;
      const outgoing = clips.find(c => c.id === transition.outgoingClipId);
      if (!outgoing) continue;
      const incoming = transition.incomingClipId ? clips.find(c => c.id === transition.incomingClipId) : null;
      if (transition.incomingClipId && !incoming) continue;

      const placement: TransitionPlacement =
        transition.placement ?? (transition.incomingClipId ? "BETWEEN" : "OUT");

      // For BETWEEN we need the actual incoming clip; for IN/OUT the second
      // source is black — never pretend a missing clip is a video source.
      if (placement === "BETWEEN" && !incoming) continue;

      const interval = transitionIntervalMs(
        placement,
        transition.alignment,
        transition.durationMs,
        outgoing as any,
        incoming as any,
      );

      // Active when the playhead is inside the transition interval.
      // Keep the transition active past interval.end during the boundary
      // hold (compositorReady && !boundaryFrameReady) so the compositor
      // stays mounted and can hold its full-B frame.
      const isActive = timeMs >= interval.start && timeMs <= interval.end;
      const isInBoundaryHold = compositorReady
        && !boundaryFrameReadyRef.current
        && timeMs > interval.end
        && timeMs <= interval.end + 4000; // hard safety cap
      if (!isActive && !isInBoundaryHold) continue;

      const outgoingSource: TransitionSource = { type: "clip", clip: outgoing as any };
      const incomingSource: TransitionSource = incoming
        ? { type: "clip", clip: incoming as any }
        : { type: "black" };

      active.push({ transition, outgoing, outgoingSource, incomingSource, interval });
    }
    return active;
  }, [transitions, clips, timeMs, compositorReady]);

  // Is the playhead currently inside a transition overlap?
  const inWebGLOverlap = activeWebGLTransitions.length > 0;

  // ── Handoff Telemetry HUD (screenshot-friendly, console-free) ──
  // Publish player/overlap state to the shared object the HUD polls.
  {
    const at0 = activeWebGLTransitions[0];
    handoffTelemetry.active = inWebGLOverlap;
    handoffTelemetry.playheadMs = Number(timeMs);
    handoffTelemetry.inWebGLOverlap = inWebGLOverlap;
    handoffTelemetry.compositorReady = compositorReady;
    handoffTelemetry.boundaryFired = boundaryFrameReady;
    if (at0) {
      handoffTelemetry.overlapStart = at0.interval.start;
      handoffTelemetry.overlapEnd = at0.interval.end;
    }
  }

  // Track compositor activation/deactivation lifecycle
  const prevOverlapRef = React.useRef(inWebGLOverlap);
  useEffect(() => {
    const wasInOverlap = prevOverlapRef.current;
    const isInOverlap = inWebGLOverlap;
    prevOverlapRef.current = isInOverlap;

    if (isInOverlap && !wasInOverlap) {
      const t = activeWebGLTransitions[0];
      if (t) {
        // UNGATED lifecycle marker — always prints so a missing handoff can be
        // traced to exactly where the chain stops (regardless of debug flags).
        console.log("[Transition:DEBUG] ACTIVATE", {
          transitionId: t.transition.id,
          kind: t.transition.kind,
          placement: t.transition.placement ?? (t.incomingSource.type === "clip" ? "BETWEEN" : "OUT"),
          outgoing: t.outgoing.id,
          incoming: t.incomingSource.type === "clip" ? t.incomingSource.clip.id : "black",
          timeMs: Number(timeMs.toFixed(1)),
        });
        if (isTransitionDebugEnabled()) {
          dbg("comp", `[TRACE] TRANSITION ACTIVATE`, {
            transitionId: t.transition.id,
            kind: t.transition.kind,
            outgoing: t.outgoing.id,
            incoming: t.incomingSource.type === "clip" ? t.incomingSource.clip.id : "black",
            timeMs: timeMs.toFixed(1),
          });
        }
      }
    } else if (isTransitionDebugEnabled() && !isInOverlap && wasInOverlap) {
      dbg("comp", `[TRACE] TRANSITION DEACTIVATE`, {
        timeMs: timeMs.toFixed(1),
      });
    }
  }, [inWebGLOverlap, activeWebGLTransitions, timeMs]);

  useEffect(() => {
    if (!inWebGLOverlap) {
      // Transition has exited — reset both flags.  If the compositor was
      // ready and boundary was NOT confirmed, this is a recovery path
      // (playhead left the transition before the boundary gate fired).
      if (compositorReady) {
        dbg("comp", `Compositor EXITING overlap — clips will become visible again`, {
          timeMs: timeMs.toFixed(1),
          boundaryFrameReady,
        });
        // Delay one frame so the live clips appear on the NEXT paint,
        // not simultaneously with the compositor clearing its canvas.
        const raf = requestAnimationFrame(() => {
          setCompositorReady(false);
          setBoundaryFrameReady(false);
        });
        return () => cancelAnimationFrame(raf);
      }
      setCompositorReady(false);
      setBoundaryFrameReady(false);
    }
  }, [activeWebGLTransitions.length, inWebGLOverlap]);

  // Diagnostic: warn if compositor has been active for > 2s without rendering a first frame.
  // Keyed on inWebGLOverlap only — not timeMs — so the timeout isn't restarted every frame.
  useEffect(() => {
    if (!inWebGLOverlap || compositorReady) return;
    const timeout = setTimeout(() => {
      dbg("comp", `Compositor: TIMEOUT — no first frame after 2s`, {
        activeTransitions: activeWebGLTransitions.map(t => ({
          id: t.transition.id,
          kind: t.transition.kind,
          interval: t.interval,
        })),
      });
    }, 2000);
    return () => clearTimeout(timeout);
  }, [inWebGLOverlap, compositorReady, activeWebGLTransitions]);

  // ── END boundary probe: DOM handoff capture ──
  // When the compositor unmounts (inWebGLOverlap → false after being true),
  // capture a downsampled frame of the incoming DOM clip B at that instant.
  // This lets us compare: compositor's last canvas frame vs DOM B's first frame.
  const prevInOverlapRef = React.useRef(inWebGLOverlap);
  // Store the incoming clip id from the LAST active transition so the handoff
  // probe can fire AFTER the overlap has cleared (when activeWebGLTransitions
  // is already empty).
  const lastActiveTransitionRef = React.useRef<{ transitionId: string; incomingClipId: string | null } | null>(null);
  useEffect(() => {
    if (inWebGLOverlap && activeWebGLTransitions.length > 0) {
      const t = activeWebGLTransitions[0];
      lastActiveTransitionRef.current = {
        transitionId: t.transition.id,
        incomingClipId: t.incomingSource.type === "clip" ? t.incomingSource.clip.id : null,
      };
    }
  }, [inWebGLOverlap, activeWebGLTransitions]);

  useEffect(() => {
    const wasInOverlap = prevInOverlapRef.current;
    const isInOverlap = inWebGLOverlap;
    prevInOverlapRef.current = isInOverlap;

    if (wasInOverlap && !isInOverlap && lastActiveTransitionRef.current) {
      // Compositor just unmounted — capture DOM B's frame after one paint
      const { transitionId, incomingClipId } = lastActiveTransitionRef.current;
      if (!incomingClipId) return;

      const captureDomB = () => {
        const domB = document.querySelector(`[data-clip-id="${incomingClipId}"] video`) as HTMLVideoElement | null;
        if (!domB || domB.readyState < 2) return;

        try {
          const probeCanvas = document.createElement("canvas");
          probeCanvas.width = 160;
          probeCanvas.height = 90;
          const probeCtx = probeCanvas.getContext("2d");
          if (!probeCtx) return;
          probeCtx.drawImage(domB, 0, 0, 160, 90);
          const imgData = probeCtx.getImageData(0, 0, 160, 90);
          // djb2 hash — matches compositor's hashImageData
          let h = 5381;
          const d = imgData.data;
          for (let i = 0; i < d.length; i += 16) {
            h = ((h << 5) + h + d[i]) | 0;
          }
          dbg("comp", `[Transition:DOMHandoff] ${transitionId}`, {
            incomingClipId,
            currentTime: domB.currentTime.toFixed(3),
            readyState: domB.readyState,
            seeking: domB.seeking,
            pixelHash: h,
            timeMs: timeMs.toFixed(1),
          });
        } catch {
          // Canvas tainted — skip
        }
      };
      // Capture on next paint so DOM has updated
      requestAnimationFrame(captureDomB);
    }
  }, [inWebGLOverlap, timeMs]);

  // No key-based re-mount needed — transform changes trigger normal React re-renders
  // via calculateContainerStyles reading from clip.transform. Using key={effectVersion}
  // destroyed and re-created all DOM elements on every scale/rotate change, which broke
  // moveable target tracking and caused a "draggable object" to appear at wrong positions.

  return (
    <Profiler
      id="composition"
      onRender={(_id, _phase, actualDuration) => {
        _perfRenderMs = actualDuration;
        // Bridge to debug-logger's tickFrame() FRAME SKIP warnings so every
        // capture (which is filtered on FRAME SKIP) also carries the React
        // render cost of the PRIOR composition commit — renderMs vs the RAF
        // gap tells us if the stall is React rendering or outside it.
        (window as any).__compositionRenderMs = actualDuration;
      }}
    >
    <TransformOverrideProvider>
    <EffectParamOverrideProvider>
    <KeyframePlaybackDriver />
    <AdjustmentLayerContext.Provider value={adjustmentEffectsMap}>
    <div style={{ position: "relative", width: "100%", height: "100%", backgroundColor: (bg as any)?.value && (bg as any).value !== "transparent" && (bg as any).value !== "rgba(0, 0, 0, 0)" ? (bg as any).value : "#000000" }}>
      {/* Handoff telemetry overlay — DISABLED temporarily (hidden from preview, code kept) */}
      {false && <HandoffTelemetryHUD />}
      {/* WebGL transition compositors — one per active transition, mounted early for engine pre-warming */}
      {canvasSize && activeWebGLTransitions.map(({ transition, outgoingSource, incomingSource }) => (
        <WebGLTransitionCompositor
          key={transition.id}
          transitionId={transition.id}
          placement={transition.placement ?? (transition.incomingClipId ? "BETWEEN" : "OUT")}
          timeMs={timeMs}
          rendererPath={(getDiagContext().rendererPath ?? "live") as "live" | "cached"}
          outgoingSource={outgoingSource}
          incomingSource={incomingSource}
          onFirstFrame={() => {
            dbg("comp", `Compositor: FIRST FRAME rendered — clips will be hidden`, {
              timeMs: timeMs.toFixed(1),
              transitionKind: transition.kind,
            });
            setCompositorReady(true);
          }}
          holdAtEnd={compositorReady && !boundaryFrameReady}
          onBoundaryFrameReady={() => {
            dbg("comp", `Compositor: BOUNDARY CONFIRMED — revealing DOM B`, {
              timeMs: timeMs.toFixed(1),
            });
            setBoundaryFrameReady(true);
          }}
        />
      ))}

      {renderClips.map((clip) => {
        const item = clip as unknown as Parameters<typeof SequenceItemRenderer>[0];

        // For BETWEEN WebGL transitions, extend display ranges so both clips stay
        // mounted in the DOM during the full overlap window. Edge transitions
        // (IN/OUT) run within the clip's own display window — no extension needed.
        // Uses the CANONICAL builders from transition-context.ts (single source of
        // truth — same adjusted clip the compositor uses).
        let transitionAdjustedClip = clip;
        for (const { transition, outgoing, incomingSource, interval } of activeWebGLTransitions) {
          const incoming = incomingSource.type === "clip" ? incomingSource.clip : null;
          if (!incoming) continue; // edge transitions don't extend DOM ranges
          if (clip.id !== transition.outgoingClipId && clip.id !== transition.incomingClipId) continue;

          // Build the canonical overlap for this transition's geometry.
          const overlap = computeTransitionOverlap(
            transition.alignment ?? "center",
            transition.durationMs,
            outgoing.display.to,
            { display: outgoing.display, trim: (outgoing.trim ?? { from: 0, to: 0 }) as any, details: (outgoing.details ?? {}) as any },
            { display: (incoming as any).display, trim: ((incoming as any).trim ?? { from: 0, to: 0 }) as any, details: ((incoming as any).details ?? {}) as any },
          );

          if (clip.id === transition.outgoingClipId) {
            const adjusted = buildAdjustedOutgoing(clip as any, overlap);
            if (adjusted !== clip) transitionAdjustedClip = adjusted as any;
          } else if (clip.id === transition.incomingClipId) {
            const adjusted = buildAdjustedIncoming(clip as any, overlap);
            if (adjusted !== clip) transitionAdjustedClip = adjusted as any;
          }
        }
        const transitionAdjustedItem = transitionAdjustedClip as unknown as SequenceItemRendererProps["item"];

        // Hide clips during WebGL transition overlay.
        // - Incoming B: hidden ONLY after compositorReady.  Before the
        //   compositor has a valid canvas frame, B stays visible so the
        //   transparent canvas has a real clip behind it — no black frame.
        // - Outgoing A: hidden only after compositorReady
        // - Edge IN/OUT: outgoing hidden only after compositorReady (no incoming clip)
        const overrideStyle = getClipTransitionVisibility(
          clip,
          activeWebGLTransitions,
          inWebGLOverlap,
          compositorReady,
        );
        const style = overrideStyle ?? (transitionBlendMap.get(clip.id) ?? EMPTY_STYLE);

        // Log clip visibility changes (especially opacity: 0 from compositor)
        if (overrideStyle) {
          dbgThrottled("comp", `Clip HIDDEN by compositor`, {
            clipId: clip.id,
            timeMs: timeMs.toFixed(1),
          });
        }

        // Explicit z-index ensures correct layering regardless of CSS stacking
        // contexts created by filter/transform/opacity on video clips.
        // We bake the track order into the z-index so a V2 video visually
        // covers a V1 color matte (otherwise the colormatte hard-coded 10
        // would win over the V2 video 1). The type offset then keeps
        // text/captions above color mattes above regular video on the same track.
        const trackOrder = trackOrderMap.get(clip.trackId) ?? 0;
        const typeOffset =
          clip.type === "text" || clip.type === "caption" ? 20
          : clip.type === "colormatte" || clip.type === "adjustment" ? 10
          : 1;
        // Live-path boundary hold (Bug B): at a plain cut with no WebGL
        // transition, keep the OUTGOING clip mounted/visible a few frames
        // past its end so its last frame covers the incoming clip's <video>
        // seek/load gap. Membership is precomputed in `boundaryHoldClipIds`
        // (clip is the outgoing end of a same-track plain cut, not in a WebGL
        // transition); that set also drives the active-clips filter extension
        // so the clip's <Sequence> stays mounted through the hold window.
        // Split-seam fix: retarget the boundary hold to the merged segment's
        // LAST source clip. The head half's hold only existed to cover the
        // (now merged) tail; if the segment ends in a half that is itself the
        // outgoing end of a real plain cut, keep the hold so the next clip's
        // mount gap stays covered.
        const segSourceIds = (clip as unknown as { _segSourceIds?: string[] })._segSourceIds;
        const segLastId = segSourceIds ? segSourceIds[segSourceIds.length - 1] : clip.id;
        const isOutgoingCut = boundaryHoldClipIds.has(segLastId);
        const boundaryHoldFrames = isOutgoingCut ? BOUNDARY_HOLD_FRAMES : 0;
        const clipZIndex = trackOrder * 100 + typeOffset + (isOutgoingCut ? BOUNDARY_HOLD_Z : 0);
        // Blend mode — applied on the layer's stacking-context wrapper (the
        // zIndex div) so the entire layer composites against the accumulated
        // backdrop. This is the correct level per spec §37: blend is a
        // compositing operation of a source layer against the backdrop.
        const blendRaw = (clip as any)?.details?.blendMode as string | undefined;
        const cssBlend = blendRaw ? ((CSS_BLEND_MAP as Record<string, string>)[blendRaw] ?? "normal") : "normal";
        const layerStyle: React.CSSProperties = cssBlend !== "normal"
          ? ({ ...style, zIndex: clipZIndex, mixBlendMode: cssBlend } as React.CSSProperties)
          : ({ ...style, zIndex: clipZIndex } as React.CSSProperties);

        return (
          <div key={clip.id} data-clip-id={clip.id} style={layerStyle}>
            <SequenceItemRenderer
              item={transitionAdjustedItem}
              options={{
                fps,
                handleTextChange,
                onTextBlur,
                editableTextId,
                frame: displayFrame,
                playheadMs: enginePlayheadMs,
                size: canvasSize,
                mutedTrackIds,
                owningTrackId: clip.trackId,
                boundaryHoldFrames,
              }}
            />
          </div>
        );
      })}
      {/* ASC CDL effect mask overlay */}
      {selectedClip && canvasSize && asccdlEffect && (
        <MaskOverlay
          masks={asccdlMasks}
          canvasWidth={canvasSize.width}
          canvasHeight={canvasSize.height}
          selectedClipId={selectedClip.id}
          onMaskChange={handleMaskChange}
          onMaskCreate={handleMaskCreate}
          onMaskDelete={handleMaskDelete}
          onMaskDragStart={() => setMaskDragging(true)}
          onMaskDragEnd={() => setMaskDragging(false)}
        />
      )}
      {/* Opacity mask overlay (details.masks) — render when masks exist or
          when clip-level (non-effect) drawing mode is active */}
      {selectedClip && canvasSize && (opacityMasks.masks.length > 0 || isClipDrawMode) && (
        <MaskOverlay
          masks={opacityMasks}
          canvasWidth={canvasSize.width}
          canvasHeight={canvasSize.height}
          selectedClipId={selectedClip.id}
          onMaskChange={handleOpacityMaskChange}
          onMaskCreate={handleOpacityMaskCreate}
          onMaskDelete={handleOpacityMaskDelete}
          onMaskSelect={handleOpacityMaskSelect}
          isDrawingMode={isClipDrawMode}
          onMaskDragStart={() => setMaskDragging(true)}
          onMaskDragEnd={() => setMaskDragging(false)}
        />
      )}
      {/* Effect mask overlay — canonical mask system targeting the selected
          applied effect's params.effectMasks. Rendered while that effect's
          editor is open (activeMaskTarget) or being drawn on (drawingTarget). */}
      {selectedClip && canvasSize && maskTargetEffect && maskTargetClipId === selectedClip.id && (effectMasksBag.masks.length > 0 || (isEffectDrawMode && drawingTarget?.effectId === maskTargetEffect.id)) && (
        <MaskOverlay
          masks={effectMasksBag}
          canvasWidth={canvasSize.width}
          canvasHeight={canvasSize.height}
          selectedClipId={selectedClip.id}
          onMaskChange={handleEffectMaskChange}
          onMaskCreate={handleEffectMaskCreate}
          onMaskDelete={handleEffectMaskDelete}
          onMaskSelect={handleEffectMaskSelect}
          isDrawingMode={isEffectDrawMode && drawingTarget?.effectId === maskTargetEffect.id}
          onMaskDragStart={() => setMaskDragging(true)}
          onMaskDragEnd={() => setMaskDragging(false)}
        />
      )}

      {canvasSize && <HSLEyedropperOverlay canvasWidth={canvasSize.width} canvasHeight={canvasSize.height} />}
    </div>
    </AdjustmentLayerContext.Provider>
    </EffectParamOverrideProvider>
    </TransformOverrideProvider>
    </Profiler>
  );
};


// --- Split-seam render merge ---
// Two adjacent video clips that are the two halves of a single plain split
// fold into ONE render segment keyed by A1's id, so the (fake) cut between
// them does not exist in the render graph. A1's <Sequence>/<video> stays
// alive across the whole span: the incoming half is never remounted at the
// cut. Purely render-side: engine data is never touched and the merge is
// undone automatically the moment the halves diverge.
function effectsSig(c: Clip): string {
  return JSON.stringify((c as any).appliedEffects ?? (c as any).details?.appliedEffects ?? []);
}

function buildMergedRenderClips(
  sortedClips: Clip[],
  opts: {
    selectedIds: Set<string>;
    transitionClipIds: Set<string>;
    hasKeyframes: (clipId: string) => boolean;
  },
  internalBoundaryIds?: Set<string>,
): Clip[] {
  const out: Clip[] = [];
  for (let i = 0; i < sortedClips.length; i++) {
    const a = sortedClips[i];
    const b = sortedClips[i + 1];
    if (
      a &&
      b &&
      a.type === "video" &&
      b.type === "video" &&
      a.trackId === b.trackId &&
      typeof a.details?.src === "string" &&
      a.details?.src === b.details?.src &&
      Math.abs(b.display.from - a.display.to) <= CONTIGUOUS_EPSILON_MS &&
      Math.abs(b.trim.from - a.trim.to) <= CONTIGUOUS_EPSILON_MS &&
      effectsSig(a) === effectsSig(b) &&
      JSON.stringify(a.transform) === JSON.stringify(b.transform) &&
      ((a as any).opacity ?? (a as any).details?.opacity) === ((b as any).opacity ?? (b as any).details?.opacity) &&
      !opts.hasKeyframes(a.id) &&
      !opts.hasKeyframes(b.id) &&
      !opts.transitionClipIds.has(a.id) &&
      !opts.transitionClipIds.has(b.id) &&
      !opts.selectedIds.has(a.id) &&
      !opts.selectedIds.has(b.id)
    ) {
      const merged = {
        ...a,
        display: { from: a.display.from, to: b.display.to },
        trim: { from: a.trim.from, to: b.trim.to },
        _segSourceIds: [a.id, b.id],
        _segMerged: true,
      } as Clip & { _segSourceIds?: string[]; _segMerged?: boolean };
      // The second half (b.id) is the internal boundary of a merged segment:
      // the seam-hold must NOT treat A->B as a real media seam.
      internalBoundaryIds?.add(b.id);
      // Verification log (temporary): confirm the glitch clip's B id matches a
      // merged boundary B id -> validates the merge-boundary hypothesis.
      const pairKey = `${a.id}>${b.id}`;
      if (!_mergeBoundarySeen.has(pairKey)) {
        _mergeBoundarySeen.add(pairKey);
        console.warn("[Merge:BOUNDARY]", { aId: a.id, bId: b.id, merged: true });
      }
      out.push(merged);
      i++;
    } else {
      out.push(a);
    }
  }
  return out;
}

// Dedupes the temporary [Merge:BOUNDARY] verification log per clip pair.
const _mergeBoundarySeen = new Set<string>();


const Composition: React.FC = () => (
  <LivePlayheadProvider>
    <CompositionInner />
  </LivePlayheadProvider>
);

export default Composition;