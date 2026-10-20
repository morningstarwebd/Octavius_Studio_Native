"use client";

import React, { useState, useCallback, useEffect, useRef } from "react";
import { createPortal } from "react-dom";
import { Slider } from "@/components/ui/slider";
import { Input } from "@/components/ui/input";
import {
  ChevronDown,
  ChevronRight,
  Diamond,
  Clock,
  RotateCcw,
  Trash2,
  Eye,
  EyeOff,
  Pause,
  Play,
  Copy,
} from "lucide-react";
import { cn } from "@/lib/utils";
import {
  useKeyframeStore,
  AnimatableProperty,
  PROPERTY_DEFAULTS,
  beginKeyframeEdit,
  endKeyframeEdit,
} from "../store/use-keyframe-store";
import { getClipLocalTimeMs } from "../engine/clip-time";
import { getTimelineTimeMs } from "../engine/clip-time";
import {
  getEffectDef,
  AppliedEffect,
  isGpuCapable,
} from "../data/video-effects";
import EffectMaskEditor from "./components/effect-mask-editor";
import {
  useEngineSelector,
  useEngineDispatch,
} from "../engine/engine-provider";
import { selectFps, selectActiveClip, selectSelection, selectAudibleVolumeTargets } from "../engine/selectors";
import { engineStore, newEffectId } from "../engine/engine-core";
import type { Clip } from "../engine/engine-core";
import { updateTransform } from "../engine/commands";
import { PresetDropdown } from "./components/preset-dropdown";
import { SimpleEffectList } from "./components/effect-reorder-list";
import { AppliedEffectsContextMenu, EffectContextMenu } from "./components/effect-context-menu";
import { useEffectClipboard, useEffectKeyboardShortcuts } from "../hooks/use-effect-clipboard";
import { useRafThrottle } from "../hooks/use-raf-throttle";
import MaskEditor from "../control-item/common/mask-editor";
import { useMaskDrawing } from "./mask-drawing-context";
import { selectCanvasSize } from "../engine/selectors";
import type { ClipMasks, AppliedEffect as EngineAppliedEffect } from "../engine/engine-core";
import { syncAdjustmentEffects, verifyAdjustmentSync, ADJUSTMENT_DEFS, isAdjustmentKey } from "../engine/adjustment-effects";
import { isNativeShell } from "../bridge/native-event-bridge";
import { pvLog } from "../bridge/preview-diag";
import {
	beginEffectDrag,
	endEffectDrag,
	tickEffectDrag,
} from "../player/effect-drag";
import { EffectParamGesture } from "../engine/effect-param-coalescer";
import { setEffectParamValue } from "../engine/property-registry";
import { getAudioEffectDef } from "../data/audio-effects";
import { getAudioPresets } from "../data/audio-presets";
import { bindingRequirementsMet } from "../audio/automation/types";
import { AudioEffectGraph, hasAudioEffectGraph } from "./components/audio-effect-graph";
import AudioFxCard from "./components/audio-fx/AudioFxCard";
import { AudioHealthBanner } from "./components/audio-health-banner";
import { finiteControlValue } from "./components/finite-control";

// â”€â”€â”€ Color control with explicit OK/Cancel confirmation â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
// The native color input fires onChange continuously while dragging; this
// wrapper keeps a local draft and only commits the effect param when the user
// presses OK. Outside click / Cancel discards the draft. The popover renders
// through a portal so the effect panel's scroll containers can never clip it.
const EffectColorControl: React.FC<{
  value: string;
  disabled?: boolean;
  onCommit: (hex: string) => void;
}> = ({ value, disabled, onCommit }) => {
  const [open, setOpen] = useState(false);
  const [draft, setDraft] = useState<string>(value || "#ffffff");
  const [pos, setPos] = useState<{ top: number; left: number } | null>(null);
  const anchorRef = useRef<HTMLDivElement | null>(null);
  const popRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (open) setDraft(value || "#ffffff");
  }, [open, value]);

  const openPopover = () => {
    const rect = anchorRef.current?.getBoundingClientRect();
    if (rect) {
      const left = Math.max(8, Math.min(rect.left, window.innerWidth - 190));
      const top = Math.min(rect.bottom + 6, window.innerHeight - 180);
      setPos({ top, left });
    }
    setOpen(true);
  };

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      const t = e.target as Node;
      if (anchorRef.current?.contains(t) || popRef.current?.contains(t)) return;
      setOpen(false);
    };
    document.addEventListener("mousedown", onDown);
    return () => document.removeEventListener("mousedown", onDown);
  }, [open]);

  const safeHex = (v: string) =>
    /^#[0-9a-fA-F]{6}$/.test(v.trim()) ? v.trim() : "#ffffff";

  return (
    <div ref={anchorRef} className="relative flex items-center shrink-0">
      <button
        type="button"
        disabled={disabled}
        onClick={() => (open ? setOpen(false) : openPopover())}
        title="Pick color"
        className={cn(
          "w-5 h-5 rounded border border-border/60 cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed",
          open && "ring-1 ring-primary"
        )}
        style={{ backgroundColor: safeHex(draft) }}
      />
      {open && !disabled && pos && createPortal(
        <div
          ref={popRef}
          style={{ position: "fixed", top: pos.top, left: pos.left, zIndex: 9999 }}
          className="w-44 rounded-md border border-border bg-popover text-popover-foreground p-2 shadow-xl"
        >
          <input
            type="color"
            value={safeHex(draft)}
            onChange={(e) => setDraft(e.target.value)}
            className="w-full h-8 rounded cursor-pointer bg-transparent"
          />
          <div className="mt-1.5 flex items-center gap-1">
            <Input
              type="text"
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
              className="h-5 text-[10px] px-1 py-0 font-mono bg-transparent border-border/40"
              placeholder="#rrggbb"
            />
          </div>
          <div className="mt-2 flex justify-end gap-1">
            <button
              type="button"
              onClick={() => setOpen(false)}
              className="px-2 py-0.5 text-[10px] rounded border border-border/60 hover:bg-muted/60"
            >
              Cancel
            </button>
            <button
              type="button"
              onClick={() => {
                onCommit(safeHex(draft));
                setOpen(false);
              }}
              className="px-2 py-0.5 text-[10px] rounded bg-primary text-primary-foreground hover:bg-primary/90"
            >
              OK
            </button>
          </div>
        </div>,
        document.body
      )}
    </div>
  );
};

import LumetriColorPanel from "./components/lumetri-color-panel";
import ASCCDLPanel from "./components/asccdl-panel";
import ColorBalancePanel from "./components/color-balance-panel";
import TintPanel from "./components/tint-panel";
import ExtractPanel from "./components/extract-panel";
import CameraBlurPanel from "./components/camera-blur-panel";
import GaussianBlurPanel from "./components/gaussian-blur-panel";
import DirectionalBlurPanel from "./components/directional-blur-panel";
import ReduceFlickerPanel from "./components/reduce-flicker-panel";
import UnsharpMaskPanel from "./components/unsharp-mask-panel";
import { useEffectParamKeyframes, ParamStopwatch, isControlAnimatable } from "./components/effect-keyframe-control";
import { requestKeyframePanelFocus } from "../store/use-keyframe-selection";
import { removeEffectParamTracks } from "../store/use-keyframe-store";
import { isLumetriColorParams, createLumetriColorParams } from "../engine/lumetri-types";

interface PropertyRowProps {
  clipId: string;
  property: AnimatableProperty;
  label: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  unit?: string;
  currentTimeMs: number;
  onChange: (v: number) => void;
  /** Open the edit-gesture undo batch (one drag = one entry). */
  onGestureBegin?: () => void;
  /** Close the gesture batch, recording it under this label. */
  onGestureEnd?: (label: string) => void;
}

const kfEpsilon = (fps: number) => Math.max(8, 1000 / Math.max(1, fps) / 2);

// PREVIEW_FIX 4.1 — single finite resolver lives in a leaf module so tests
// can import it without mounting this panel.
export { finiteControlValue };

const PropertyRow: React.FC<PropertyRowProps> = ({
  clipId,
  property,
  label,
  value,
  min,
  max,
  step = 1,
  unit = "",
  currentTimeMs,
  onChange,
  // Default: the shared effect-drag gesture, so every slider in this panel
  // costs one undo entry per drag (durability batch) while the preview
  // follows at preview quality through rev-less drag ticks (the batch holds
  // the native revision flat, so follow renders cannot be revision-driven).
  // Injectable for tests.
  onGestureBegin = () => beginEffectDrag(),
  onGestureEnd = (rowLabel: string) => endEffectDrag(rowLabel),
}) => {
  const fps = useEngineSelector(selectFps);
  // Subscribe to the playhead so this row re-renders on every scrub and the
  // slider/input always display the evaluated value at the playhead.
  useEngineSelector((s) => s.ui?.playheadTime ?? 0);
  // Canonical clip-local time at the current playhead.
  const playheadLocalMs = getClipLocalTimeMs(clipId);
  const { hasKeyframes, addKeyframe, removeKeyframe, getTrack, getValue } = useKeyframeStore();
  const isAnimated = hasKeyframes(clipId, property);
  const rawKfValue = isAnimated ? getValue(clipId, property, playheadLocalMs) : value;
  const safeKfValue = finiteControlValue({
    raw: rawKfValue,
    defaultValue: PROPERTY_DEFAULTS[property] ?? value,
    min,
    max,
  });
  const eps = kfEpsilon(fps);
  const keyframeAtPlayhead = (() => {
    if (!isAnimated) return null;
    const track = getTrack(clipId, property);
    return track?.keyframes.find((k) => Math.abs(k.time - playheadLocalMs) <= eps) ?? null;
  })();

  const [localValue, setLocalValue] = useState(safeKfValue);
  const rafRef = useRef<number | null>(null);
  const pendingRef = useRef<number | null>(null);
  // The latest callback, so the unmount flush never writes a stale value.
  const onChangeRef = useRef(onChange);
  onChangeRef.current = onChange;

  useEffect(() => {
    setLocalValue(safeKfValue);
  }, [safeKfValue]);

  useEffect(() => {
    return () => {
      // Teardown order that matters: flush the last committed value FIRST,
      // cancel the scheduled animation frame SECOND. The gesture itself is
      // closed by the panel's unmount cleanup, so no batch can leak.
      if (rafRef.current) {
        cancelAnimationFrame(rafRef.current);
        rafRef.current = null;
      }
      if (pendingRef.current !== null) {
        const pending = pendingRef.current;
        pendingRef.current = null;
        onChangeRef.current(pending);
      }
    };
  }, []);

  const handleAddAtPlayhead = useCallback(() => {
    // Enabling animation opens the Keyframe Panel focused on this property.
    if (!isAnimated) requestKeyframePanelFocus(clipId, property);
    addKeyframe(clipId, property, playheadLocalMs, localValue);
  }, [clipId, property, playheadLocalMs, localValue, addKeyframe, isAnimated]);

  const handleRemoveAtPlayhead = useCallback(() => {
    beginKeyframeEdit();
    try {
      const track = getTrack(clipId, property);
      const hit = track?.keyframes.find((k) => Math.abs(k.time - playheadLocalMs) <= eps);
      if (hit) removeKeyframe(clipId, property, hit.id);
    } finally {
      endKeyframeEdit(`remove ${property} keyframe`);
    }
  }, [clipId, property, playheadLocalMs, eps, getTrack, removeKeyframe]);

  // Auto-keyframe: when property is already animated and user changes value,
  // automatically create/update a keyframe at the current playhead time.
  const autoKeyframe = useCallback(
    (v: number) => {
      if (!hasKeyframes(clipId, property)) return;
      addKeyframe(clipId, property, playheadLocalMs, v);
    },
    [clipId, property, playheadLocalMs, hasKeyframes, addKeyframe]
  );

  const handleReset = useCallback(() => {
    const def = PROPERTY_DEFAULTS[property];
    setLocalValue(def);
    onChange(def);
  }, [property, onChange]);

  return (
    <div className="flex items-center gap-1.5 px-2 py-1 hover:bg-[rgba(255,255,255,0.025)] rounded-md group transition-colors">
      <ParamStopwatch
        atPlayhead={!!keyframeAtPlayhead}
        animated={isAnimated}
        onAdd={handleAddAtPlayhead}
        onRemove={handleRemoveAtPlayhead}
      />

      <span className="text-[10px] font-light tracking-wide text-muted-foreground/60 w-14 flex-none truncate">{label}</span>

      <div className="flex-1 min-w-0">
        <Slider
          value={[localValue]}
          min={min}
          max={max}
          step={step}
          onValueChange={([v]) => {
            setLocalValue(v);
            if (rafRef.current) cancelAnimationFrame(rafRef.current);
            rafRef.current = requestAnimationFrame(() => {
              onChange(v);
              // Preview follow for the batched gesture: the batch holds the
              // native revision flat, so this rev-less tick (not a revision
              // event) is what moves the image with the slider.
              tickEffectDrag();
              autoKeyframe(v);
            });
          }}
          // One drag = one undo entry: the gesture batch opens on
          // pointer-down and records on commit (pointer-up / keyboard).
          // A commit without a begin is a safe no-op inside the batch.
          onPointerDown={() => onGestureBegin?.()}
          onValueCommit={() => onGestureEnd?.(label)}
          className="h-0.5"
        />
      </div>

      <Input
        type="number"
        value={Math.round(finiteControlValue({ raw: localValue, defaultValue: PROPERTY_DEFAULTS[property] ?? value, min, max }) * 100) / 100}
        min={min}
        max={max}
        step={step}
        onChange={(e) => {
          const v = parseFloat(e.target.value);
          if (!isNaN(v)) {
            setLocalValue(v);
            if (rafRef.current) cancelAnimationFrame(rafRef.current);
            rafRef.current = requestAnimationFrame(() => {
              onChange(v);
              autoKeyframe(v);
            });
          }
        }}
        className="w-12 h-6 px-1.5 text-[11px] text-center bg-[#18181F] border border-[rgba(255,255,255,0.06)] rounded-md shrink-0 focus:border-[rgba(180,150,255,0.4)] focus:shadow-[0_0_0_1px_rgba(180,150,255,0.25)]"
      />

      {unit && <span className="text-[9px] text-muted-foreground w-2 shrink-0">{unit}</span>}

      <button
        onClick={handleReset}
        className="opacity-0 group-hover:opacity-100 transition-opacity text-muted-foreground hover:text-white shrink-0"
        title="Reset to default"
      >
        <RotateCcw className="w-2 h-2" />
      </button>
    </div>
  );
};

interface AppliedEffectRowProps {
  effect: AppliedEffect;
  clipId: string;
  onRemove: () => void;
  onCopy?: () => void;
  bypassAll?: boolean;
}

/**
 * A range control (slider + numeric field) for one effect parameter.
 *
 * The thumb follows the pointer through a LOCAL DRAFT, so the control stays
 * responsive while the value itself is coalesced into the store at most once
 * per animation frame. The draft is dropped again as soon as the store value
 * moves somewhere else (undo / redo / another writer), so the control never
 * shows a stale value.
 */
const EffectParamRangeControl: React.FC<{
  value: number;
  min: number;
  max: number;
  step?: number;
  disabled?: boolean;
  label: string;
  /** Queue the value (coalesced to one state command per frame). */
  onChange: (value: number) => void;
  /** Open the gesture batch (slider pointer-down). */
  onGestureBegin: () => void;
  /** Commit the gesture: flush the final value, then close the batch. */
  onGestureEnd: (label: string) => void;
  /** Discrete reset to the control default. */
  onReset: () => void;
}> = ({
  value,
  min,
  max,
  step = 1,
  disabled,
  label,
  onChange,
  onGestureBegin,
  onGestureEnd,
  onReset,
}) => {
  const [draft, setDraft] = useState<number | null>(null);
  const lastEmittedRef = useRef<number | null>(null);

  // Adopt an external change (undo / redo / another writer): the draft only
  // survives while it still matches what this control last emitted.
  useEffect(() => {
    if (lastEmittedRef.current === null) return;
    if (value === lastEmittedRef.current) return;
    lastEmittedRef.current = null;
    setDraft(null);
  }, [value]);

  const shown = draft ?? value;

  const emit = useCallback(
    (v: number) => {
      lastEmittedRef.current = v;
      setDraft(v);
      onChange(v);
    },
    [onChange]
  );

  return (
    <>
      <Slider
        value={[shown]}
        min={min}
        max={max}
        step={step}
        onValueChange={([v]) => emit(v)}
        // Same gesture as PropertyRow rows: one drag = one undo entry on
        // both stacks, one full refresh at release.
        onPointerDown={() => onGestureBegin()}
        onValueCommit={() => onGestureEnd(label)}
        disabled={disabled}
        className="flex-1 h-1"
      />
      <Input
        type="number"
        value={shown}
        onChange={(e) => {
          // A cleared field means 0 (the historical behaviour of this
          // control) — the value is coalesced like every other change.
          const v = parseFloat(e.target.value);
          emit(Number.isFinite(v) ? v : 0);
        }}
        disabled={disabled}
        // w-14 + tabular-nums: every value in the declared ranges
        // (e.g. "-24", "-60.0", "16000") fits fully â€” the old w-8
        // clipped negatives/decimals on both sides. Spin buttons
        // are hidden: they eat width the value needs.
        className="w-14 h-5 text-[10px] px-1.5 py-0 text-right tabular-nums bg-zinc-900/60 border-border/40 shrink-0 [appearance:textfield] [&::-webkit-outer-spin-button]:appearance-none [&::-webkit-inner-spin-button]:appearance-none"
      />
      <button
        onClick={onReset}
        title={`Reset ${label}`}
        className="text-muted-foreground/50 hover:text-white opacity-0 group-hover:opacity-100 transition-opacity w-4 shrink-0"
      >
        <RotateCcw className="w-2 h-2" />
      </button>
    </>
  );
};

const AppliedEffectRow: React.FC<AppliedEffectRowProps> = ({ effect, clipId, onRemove, onCopy, bypassAll }) => {
  const engineDispatch = useEngineDispatch();
  const videoDef = getEffectDef(effect.kind);
  const audioDef = videoDef ? undefined : getAudioEffectDef(effect.kind);
  // Audio defs share the same EffectControl[] shape; adapt to what the row
  // needs. Audio controls carry the extra `requires` contract, so normalize
  // both to that richer type â€” the panel hides controls whose `requires` is
  // unmet (no dead sliders), which is a no-op for video controls.
  const effectDef: { name: string; controls: import("../data/audio-effects").AudioEffectControl[] } | undefined =
    videoDef
      ? { name: videoDef.name, controls: videoDef.controls as import("../data/audio-effects").AudioEffectControl[] }
      : audioDef
      ? { name: audioDef.name, controls: audioDef.controls }
      : undefined;
  const kf = useEffectParamKeyframes(clipId, effect);
  const canvasSize = useEngineSelector(selectCanvasSize);
  // Use bypassAll prop OR individual effect's __muted state
  const isMuted = bypassAll || !!effect.params?.__muted;

  /**
   * Apply one or more parameter changes as ONE state command.
   *
   * The parameter path may be DOTTED (nested params, e.g. Lumetri's
   * `basicCorrection.whiteBalance.temperature`), so the value is written
   * through the canonical dotted-path resolver: a literal dotted key would
   * SHADOW the nested object instead of replacing the branch it addresses.
   */
  const applyParamChanges = useCallback(
    (entries: Array<{ key: string; value: unknown }>) => {
      if (entries.length === 0) return;
      // Any manual parameter edit invalidates the applied-preset claim â€” the
      // dropdown must never show a preset the current values no longer match.
      const { __preset: _stalePreset, ...restParams } = (effect.params ?? {}) as Record<string, unknown>;
      void _stalePreset;
      let params: Record<string, unknown> = restParams;
      for (const entry of entries) {
        params = setEffectParamValue(params, entry.key, entry.value);
        if (isNativeShell()) {
          pvLog(`fx-param clip=${clipId} kind=${effect.kind} id=${effect.id} ${entry.key}=${typeof entry.value === "number" ? Math.round(entry.value * 1000) / 1000 : typeof entry.value}`);
        }
      }
      engineDispatch({
        type: "UPDATE_EFFECT",
        payload: { clipId, effectId: effect.id, params },
      });
      // Auto-keyframe policy (spec Phase 25). EffectMaskEditor can pass
      // non-primitive values (e.g. effectMasks objects); those are never
      // animatable keys, so only forward primitives to the keyframe layer.
      for (const entry of entries) {
        const value = entry.value;
        if (typeof value === "number" || typeof value === "string" || typeof value === "boolean") {
          kf.autoKeyframeIfAnimated(entry.key, value);
        }
      }
      // Preview follow for the batched gesture (rev-less tick, newest-wins,
      // never a full render mid-drag).
      tickEffectDrag();
    },
    [clipId, effect, engineDispatch, kf]
  );

  const handleParamChange = useCallback(
    (key: string, value: unknown) => {
      applyParamChanges([{ key, value }]);
    },
    [applyParamChanges]
  );

  /**
   * One drag = one undo entry + one trailing full-quality refresh.
   *
   * The gesture coalesces the slider's per-move updates into ONE state
   * command per animation frame (keyed by clip / effect / param, so two
   * controls moved in the same frame never overwrite each other) and flushes
   * the final value SYNCHRONOUSLY before the batch closes.
   */
  const applyParamChangesRef = useRef(applyParamChanges);
  applyParamChangesRef.current = applyParamChanges;
  const gestureRef = useRef<EffectParamGesture | null>(null);
  if (!gestureRef.current) {
    gestureRef.current = new EffectParamGesture({
      onUpdate: (updates) => {
        applyParamChangesRef.current(
          updates.map((u) => ({ key: u.paramKey, value: u.value })),
        );
      },
      beginGesture: () => beginEffectDrag(),
      endGesture: (label) => endEffectDrag(label),
    });
  }
  const gesture = gestureRef.current;

  // Teardown: flush the last committed value FIRST, cancel the scheduled
  // animation frame SECOND, close the gesture LAST â€” so a torn-down panel
  // can neither lose a value nor leak an open batch (a leaked batch would
  // swallow the NEXT gesture's undo entry).
  useEffect(() => {
    const owned = gestureRef.current;
    return () => {
      owned?.dispose("interrupted effect parameter gesture");
    };
  }, []);


  const handleToggleMute = useCallback(() => {
    // Don't allow individual toggle when bypassAll is active
    if (bypassAll) return;
    
    const newMuted = !isMuted;
    engineDispatch({ 
      type: "UPDATE_EFFECT", 
      payload: { clipId, effectId: effect.id, params: { ...effect.params, __muted: newMuted } } 
    });
  }, [clipId, effect, isMuted, bypassAll, engineDispatch]);

  const handleApplyPreset = useCallback(
    (params: Record<string, number | string | boolean>) => {
      engineDispatch({
        type: "UPDATE_EFFECT",
        payload: { clipId, effectId: effect.id, params: { ...params } }
      });
    },
    [clipId, effect, engineDispatch]
  );

  // Audio FX card preset semantics (spec: one dispatch, merged into current
  // params, stamps the applied-preset claim so the dropdown tells the truth).
  const handleApplyAudioPreset = useCallback(
    (presetId: string) => {
      const p = getAudioPresets(effect.kind).find((x) => x.id === presetId);
      if (!p) return;
      engineDispatch({
        type: "UPDATE_EFFECT",
        payload: { clipId, effectId: effect.id, params: { ...(effect.params ?? {}), ...p.params, __preset: p.id } },
      });
    },
    [clipId, effect, engineDispatch]
  );

  const handleClearAudioPreset = useCallback(() => {
    engineDispatch({
      type: "UPDATE_EFFECT",
      payload: { clipId, effectId: effect.id, params: { ...(effect.params ?? {}), __preset: "" } },
    });
  }, [clipId, effect, engineDispatch]);

  const [collapsed, setCollapsed] = useState(false);

  const handleReset = useCallback(() => {
    if (!effectDef) return;
    const defaultParams: Record<string, number | string | boolean> = {};
    for (const ctrl of effectDef.controls) {
      defaultParams[ctrl.key] = ctrl.default;
    }
    // Reset also clears the applied-preset claim.
    defaultParams.__preset = "";
    engineDispatch({
      type: "UPDATE_EFFECT",
      payload: { clipId, effectId: effect.id, params: defaultParams }
    });
  }, [clipId, effect, effectDef, engineDispatch]);

  if (!effectDef) return null;

  // ── Audio FX visual redesign: audio effects render through the shared
  // AudioFxCard system (header → graph → preset → parameters → advanced).
  // Video effects keep the legacy row layout below — only audio is redesigned.
  if (audioDef) {
    return (
      <AudioFxCard
        effect={effect}
        def={audioDef}
        clipId={clipId}
        isMuted={isMuted}
        bypassAll={!!bypassAll}
        kf={kf}
        onToggleMute={handleToggleMute}
        onReset={handleReset}
        onParamChange={handleParamChange}
        onApplyPreset={handleApplyAudioPreset}
        onClearPreset={handleClearAudioPreset}
        onRemove={onRemove}
        onCopy={onCopy}
      />
    );
  }

  // Use custom Lumetri Color panel
  if (effect.kind === "lumetri-color") {
    return (
      <div className={cn("border-b border-border/20 last:border-b-0", isMuted && "opacity-50")}>
        <LumetriColorPanel
          effect={effect}
          clipId={clipId}
          onRemove={onRemove}
        />
      </div>
    );
  }

  // Use custom ASC CDL panel
  if (effect.kind === "asc-cdl") {
    return (
      <div className={cn("border-b border-border/20 last:border-b-0", isMuted && "opacity-50")}>
        <ASCCDLPanel
          effect={effect}
          clipId={clipId}
          onRemove={onRemove}
        />
      </div>
    );
  }

  // Use custom Color Balance panel with three-way controls
  if (effect.kind === "color-balance") {
    return (
      <div className={cn("border-b border-border/20 last:border-b-0", isMuted && "opacity-50")}>
        <ColorBalancePanel
          effect={effect}
          clipId={clipId}
          onRemove={onRemove}
        />
      </div>
    );
  }

  // Use custom Tint panel (Adobe Premiere Pro style)
  if (effect.kind === "tint") {
    return (
      <div className={cn("border-b border-border/20 last:border-b-0", isMuted && "opacity-50")}>
        <TintPanel
          effect={effect}
          clipId={clipId}
          onRemove={onRemove}
        />
      </div>
    );
  }

  // Use custom Extract panel (Adobe Premiere Pro style)
  if (effect.kind === "extract") {
    return (
      <div className={cn("border-b border-border/20 last:border-b-0", isMuted && "opacity-50")}>
        <ExtractPanel
          effect={effect}
          clipId={clipId}
          onRemove={onRemove}
        />
      </div>
    );
  }

  // Use custom Camera Blur panel
  if (effect.kind === "camera-blur") {
    return (
      <div className={cn("border-b border-border/20 last:border-b-0", isMuted && "opacity-50")}>
        <CameraBlurPanel
          effect={effect}
          clipId={clipId}
          onRemove={onRemove}
        />
      </div>
    );
  }

  // Use custom Gaussian Blur panel
  if (effect.kind === "gaussian-blur") {
    return (
      <div className={cn("border-b border-border/20 last:border-b-0", isMuted && "opacity-50")}>
        <GaussianBlurPanel
          effect={effect}
          clipId={clipId}
          onRemove={onRemove}
        />
      </div>
    );
  }

  // Use custom Directional Blur panel
  if (effect.kind === "directional-blur") {
    return (
      <div className={cn("border-b border-border/20 last:border-b-0", isMuted && "opacity-50")}>
        <DirectionalBlurPanel
          effect={effect}
          clipId={clipId}
          onRemove={onRemove}
        />
      </div>
    );
  }

  // Use custom Reduce Interlace Flicker panel
  if (effect.kind === "reduce-interlace-flicker") {
    return (
      <div className={cn("border-b border-border/20 last:border-b-0", isMuted && "opacity-50")}>
        <ReduceFlickerPanel
          effect={effect}
          clipId={clipId}
          onRemove={onRemove}
        />
      </div>
    );
  }

  // Use custom Unsharp Mask panel
  if (effect.kind === "unsharp-mask") {
    return (
      <div className={cn("border-b border-border/20 last:border-b-0", isMuted && "opacity-50")}>
        <UnsharpMaskPanel
          effect={effect}
          clipId={clipId}
          onRemove={onRemove}
        />
      </div>
    );
  }

  return (
    <div className={cn("border-b border-border/20 last:border-b-0", isMuted && "opacity-50")}>
      <div className="flex items-center gap-1 px-1.5 py-1">
        {/* Collapse Toggle */}
        <button
          onClick={() => setCollapsed(!collapsed)}
          title={collapsed ? "Expand effect" : "Collapse effect"}
          className="w-4 h-4 flex items-center justify-center rounded hover:bg-white/10 text-muted-foreground hover:text-foreground transition-colors shrink-0"
        >
          {collapsed ? (
            <ChevronRight className="w-3 h-3" />
          ) : (
            <ChevronDown className="w-3 h-3" />
          )}
        </button>

        {/* FX Toggle */}
        <button
          onClick={handleToggleMute}
          className={cn(
            "text-[8px] font-bold px-1 py-0.5 rounded transition-colors shrink-0",
            isMuted
              ? "text-muted-foreground/40 line-through"
              : "text-foreground hover:text-white"
          )}
          title={isMuted ? `Enable ${effectDef.name}` : `Disable ${effectDef.name}`}
        >
          FX
        </button>

        {/* Effect Name */}
        <span className="text-[10px] font-light tracking-wide flex-1 text-muted-foreground/70">{effectDef.name}</span>

        {/* Reset Button */}
        <button
          onClick={handleReset}
          title="Reset all parameters"
          className="text-muted-foreground/50 hover:text-white w-4 h-4 flex items-center justify-center"
        >
          <RotateCcw className="w-2.5 h-2.5" />
        </button>
      </div>

      {/* Live graph/curve (EQ response, dynamics transfer) â€” audio effects.
          Rendered between header and controls, same slot as Lumetri's curves. */}
      {!collapsed && hasAudioEffectGraph(effect.kind) && (
        <AudioEffectGraph
          clipId={clipId}
          effectId={effect.id}
          kind={effect.kind}
          params={effect.params as Record<string, any>}
        />
      )}

      {/* Parameter Controls */}
      {!collapsed && (
      <div className="space-y-0.5 mt-1 pl-6">
        {/* Phase 2: honor the control `requires` contract â€” a control whose
            gating condition is unmet is a DEAD control (e.g. Linked Gain with
            Channel Link OFF routes per-channel instead). Hide, never lie. */}
        {(() => {
          const visible = effectDef.controls.filter((ctrl) =>
            bindingRequirementsMet(ctrl.requires, effect.params ?? {})
          );
          const renderRow = (ctrl: import("../data/audio-effects").AudioEffectControl) => {
          const value = effect.params?.[ctrl.key] ?? ctrl.default;
          const isDisabled = isMuted;
          const animatable = ctrl.type === "range" && isControlAnimatable(ctrl);
          const animated = animatable ? kf.isAnimated(ctrl.key) : false;
          // When the param is keyframed, DISPLAY the evaluated value at the
          // playhead so this slider stays in sync with the Keyframe Panel.
          const shownValue = animated
            ? kf.displayValue(ctrl.key, typeof value === "number" || typeof value === "string" ? value : ctrl.default)
            : value;

          return (
            <div key={ctrl.key} className={cn("flex items-center gap-1 group", isDisabled && "opacity-50")}>
              {animatable ? (
                <ParamStopwatch
                  atPlayhead={!!kf.keyframeAtPlayhead(ctrl.key)}
                  animated={animated}
                  disabled={isDisabled}
                  onAdd={() =>
                    kf.addAtPlayhead(
                      ctrl.key,
                      typeof value === "number" || typeof value === "string" ? value : ctrl.default
                    )
                  }
                  onRemove={() => kf.removeAtPlayhead(ctrl.key)}
                />
              ) : (
                <span className="w-3 h-3 flex-none shrink-0" />
              )}
              <span className="text-[9px] text-muted-foreground/70 w-14 shrink-0">{ctrl.label}</span>
              {ctrl.type === "range" && (
                <EffectParamRangeControl
                  value={
                    typeof shownValue === "number" ? shownValue : Number(shownValue) || 0
                  }
                  min={ctrl.min ?? 0}
                  max={ctrl.max ?? 100}
                  step={ctrl.step ?? 1}
                  disabled={isDisabled}
                  label={ctrl.label}
                  // The value is COALESCED: at most one state command per
                  // animation frame, keyed by (clip, effect, param) so two
                  // controls moved in the same frame never overwrite each
                  // other. The thumb itself follows the pointer through the
                  // control's local draft.
                  onChange={(v) => {
                    if (isDisabled) return;
                    gesture.change({
                      clipId,
                      effectId: effect.id,
                      paramKey: ctrl.key,
                      value: v,
                    });
                  }}
                  onGestureBegin={() => gesture.begin()}
                  // Commit: flush the final value SYNCHRONOUSLY, then close
                  // the batch (one drag = one undo entry).
                  onGestureEnd={(label) => gesture.commit(label)}
                  onReset={() => {
                    if (isDisabled) return;
                    // A reset is discrete: flush any pending drag value first
                    // so it cannot land AFTER the reset and undo it.
                    gesture.flushPending();
                    handleParamChange(ctrl.key, ctrl.default);
                  }}
                />
              )}
              {ctrl.type === "color" && (
                <EffectColorControl
                  value={String(shownValue ?? ctrl.default ?? "#ffffff")}
                  disabled={isDisabled}
                  onCommit={(hex) => handleParamChange(ctrl.key, hex)}
                />
              )}
              {ctrl.type === "select" && ctrl.options && (
                <select
                  value={String(shownValue)}
                  onChange={(e) => !isDisabled && handleParamChange(ctrl.key, e.target.value)}
                  disabled={isDisabled}
                  className="text-[9px] bg-transparent border border-border/40 rounded px-1 py-0.5 flex-1 disabled:opacity-50"
                >
                  {ctrl.options.map((opt) => (
                    <option key={opt.value} value={opt.value}>
                      {opt.label}
                    </option>
                  ))}
                </select>
              )}
              {ctrl.type === "toggle" && (
                <button
                  onClick={() => !isDisabled && handleParamChange(ctrl.key, !shownValue)}
                  disabled={isDisabled}
                  className={cn("w-8 h-4 rounded-full transition-colors", shownValue ? "bg-primary" : "bg-muted", isDisabled && "opacity-50")}
                >
                  <div
                    className={cn(
                      "w-3 h-3 rounded-full bg-white transition-transform",
                      shownValue && "translate-x-4"
                    )}
                  />
                </button>
              )}
              {ctrl.type === "text" && (
                <input
                  type="text"
                  value={typeof shownValue === "string" ? shownValue : String(ctrl.default ?? "")}
                  onChange={(e) => !isDisabled && handleParamChange(ctrl.key, e.target.value)}
                  disabled={isDisabled}
                  className="flex-1 h-5 text-[10px] px-1.5 py-0 bg-zinc-900/60 border border-border/40 rounded shrink-0 disabled:opacity-50"
                />
              )}
            </div>
          );
          };
          const primary = visible.filter((c) => !c.advanced);
          const secondary = visible.filter((c) => c.advanced);
          const presets = getAudioPresets(effect.kind);
          // Applied-preset tracking: `__preset` is engine metadata (same
          // family as __muted/__measuredPeakDb) â€” never a DSP param, never
          // rendered as a slider. It exists ONLY so the dropdown can tell the
          // truth about what's applied instead of resetting to "Selectâ€¦".
          const appliedPresetId = typeof effect.params?.__preset === "string" ? (effect.params.__preset as string) : "";
          const appliedPreset = presets.find((p) => p.id === appliedPresetId);
          const applyPreset = (p: (typeof presets)[number]) => {
            if (isMuted) return;
            engineDispatch({
              type: "UPDATE_EFFECT",
              payload: {
                clipId,
                effectId: effect.id,
                params: { ...effect.params, ...p.params, __preset: p.id },
              },
            });
          };
          return (
            <>
              {presets.length > 0 && (
                <div className="flex items-center gap-1.5 text-[9px] px-1 py-0.5 rounded group/preset hover:bg-white/5">
                  <span className="text-muted-foreground/70 w-14 shrink-0">Preset</span>
                  <select
                    value={appliedPresetId}
                    onChange={(e) => {
                      const p = presets.find((x) => x.id === e.target.value);
                      if (p) applyPreset(p);
                    }}
                    disabled={isMuted}
                    title={appliedPreset ? `Applied: ${appliedPreset.name}` : "Choose a starting point"}
                    className="flex-1 min-w-0 text-[10px] text-foreground bg-zinc-900/80 border border-border/50 rounded px-1.5 py-1 disabled:opacity-50 focus:outline-none focus:border-amber-400/50 cursor-pointer"
                  >
                    <option value="">Selectâ€¦</option>
                    {presets.map((p) => (
                      <option key={p.id} value={p.id}>{p.name}</option>
                    ))}
                  </select>
                  {appliedPreset && (
                    <button
                      type="button"
                      title="Clear applied preset (keeps current values)"
                      onClick={() =>
                        engineDispatch({
                          type: "UPDATE_EFFECT",
                          payload: { clipId, effectId: effect.id, params: { ...effect.params, __preset: "" } },
                        })
                      }
                      className="shrink-0 w-4 h-4 flex items-center justify-center text-muted-foreground/50 hover:text-white opacity-0 group-hover/preset:opacity-100 transition-opacity"
                    >
                      Ã—
                    </button>
                  )}
                </div>
              )}
              {primary.map(renderRow)}
              {secondary.length > 0 && (
                <AdvancedSection label={`Advanced (${secondary.length})`}>
                  {secondary.map(renderRow)}
                </AdvancedSection>
              )}
            </>
          );
        })()}

        {/* Mask Section â€” canonical mask system bound to this effect.
            Gated to effects with real render pipelines (GPU-capable set);
            distort/FI effects are intentionally excluded. */}
        {isGpuCapable(effect.kind) && canvasSize && (
          <EffectMaskEditor
            effect={effect}
            clipId={clipId}
            canvasWidth={canvasSize.width}
            canvasHeight={canvasSize.height}
            onUpdate={handleParamChange}
            disabled={isMuted}
          />
        )}
      </div>
      )}
    </div>
  );
};

const EffectSection: React.FC<{
  title: React.ReactNode;
  children: React.ReactNode;
  defaultOpen?: boolean;
}> = ({ title, children, defaultOpen = true }) => {
  const [open, setOpen] = useState(defaultOpen);
  return (
    <div className="border-b border-[rgba(255,255,255,0.04)]">
      <div
        role="button"
        tabIndex={0}
        onClick={() => setOpen(!open)}
        onKeyDown={(e) => e.key === 'Enter' && setOpen(!open)}
        className="flex items-center gap-1.5 w-full px-2 py-[7px] text-[10px] font-light tracking-[0.12em] uppercase text-muted-foreground/70 hover:text-foreground/80 hover:bg-[rgba(255,255,255,0.02)] transition-colors cursor-pointer"
      >
        {open ? <ChevronDown className="w-2.5 h-2.5 shrink-0 opacity-50" /> : <ChevronRight className="w-2.5 h-2.5 shrink-0 opacity-50" />}
        <span className="truncate">{title}</span>
      </div>
      {open && <div className="pb-0.5 pt-0.5">{children}</div>}
    </div>
  );
};

/**
 * Phase B card polish: secondary controls collapse behind an "Advanced â–¾"
 * disclosure (default CLOSED â€” "fewer simultaneous controls"). Pure UI
 * grouping: the same control rows render inside; DSP metadata is untouched.
 */
const AdvancedSection: React.FC<{
  label: React.ReactNode;
  children: React.ReactNode;
}> = ({ label, children }) => {
  const [open, setOpen] = useState(false);
  return (
    <div className="mt-1 pt-0.5 border-t border-border/20">
      <div
        role="button"
        tabIndex={0}
        onClick={() => setOpen(!open)}
        onKeyDown={(e) => e.key === 'Enter' && setOpen(!open)}
        className="flex items-center gap-1 text-[8px] ui-monospace text-muted-foreground/60 hover:text-white/80 cursor-pointer select-none py-0.5"
      >
        {open ? <ChevronDown className="w-2 h-2" /> : <ChevronRight className="w-2 h-2" />}
        <span>{label}</span>
      </div>
      {open && <div className="space-y-0.5 mt-0.5">{children}</div>}
    </div>
  );
};

const EffectControlsPanel: React.FC = () => {
  const { enterDrawingMode } = useMaskDrawing();
  const clip = useEngineSelector(selectActiveClip);
  const selection = useEngineSelector(selectSelection);
  const allClips = useEngineSelector((p: any) => p.clips || {});
  
  // For multi-selection: use first selected clip for display
  const activeClip = clip ?? (selection.length > 0 ? allClips[selection[0]] : null);
  const clipId = activeClip?.id ?? null;
  const selectedClipIds = selection.length > 0 ? selection : (clipId ? [clipId] : []);
  
  const engineDispatch = useEngineDispatch();
  const canvasSize = useEngineSelector(selectCanvasSize);
  
  // Copy/Paste functionality
  const {
    clipboard,
    hasClipboard,
    clipboardCount,
    copyEffect,
    cutEffect,
    copyAllEffects,
    pasteEffects,
    clearClipboard,
  } = useEffectClipboard();

  const currentTimeMs = useCallback(() => {
    // Phase 4: the player element is unmounted — sample the engine playhead
    // (the native clock's mirror) instead of a player frame. The old path
    // read frame 0 forever once the ref went null, so every effect sampled
    // time 0 during native playback.
    return getTimelineTimeMs();
  }, []);

  const dispatchEdit = useCallback(
    (property: string, value: any) => {
      if (selectedClipIds.length === 0) return;

      let safeValue: any = value;
      if (typeof value === "number") {
        safeValue = Number.isFinite(value) ? value : 0;
      }

      // Apply to all selected clips
      for (const id of selectedClipIds) {
        engineDispatch({
          type: "UPDATE_CLIP",
          payload: {
            clipId: id,
            details: { [property]: safeValue }
          },
        });
      }
    },
    [selectedClipIds, engineDispatch]
  );

  // RAF-coalesced variants of the two per-drag dispatch boundaries. Sliders,
  // color wheels and transform pads call these on every pointermove/input
  // event; without coalescing a drag produced one full store cascade (reducer
  // + ~220 subscribers) per EVENT instead of per FRAME. Immediate dispatches
  // (clicks, commits) keep using dispatchEdit/dispatchTransform directly.
  const dispatchEditRaf = useRafThrottle(dispatchEdit);

  // Volume is special: extraction-muted videos (volume 0 + linked extracted
  // companion) must not be written — the companion carries the sound.
  // Redirect volume edits to the audible targets so the video's embedded
  // track doesn't un-mute and cause double playback (echo).
  const volumeValue = useEngineSelector((p) => {
    const ids = selectAudibleVolumeTargets(p as Parameters<typeof selectAudibleVolumeTargets>[0]);
    if (ids.length === 0) return 100;
    const clips = (p as unknown as { clips?: Record<string, { details?: Record<string, unknown> }> }).clips ?? {};
    const first = clips[ids[0]];
    return Math.min(200, Math.max(0, (first?.details?.volume as number) ?? 100));
  });
  const handleVolumeChange = useCallback((v: number) => {
    const state = engineStore.getState() as unknown as Parameters<typeof selectAudibleVolumeTargets>[0];
    const ids = selectAudibleVolumeTargets(state);
    const targets = ids.length > 0 ? ids : selectedClipIds;
    const clamped = Math.min(200, Math.max(0, v));
    for (const id of targets) {
      engineDispatch({ type: "UPDATE_CLIP", payload: { clipId: id, details: { volume: clamped } } });
    }
  }, [selectedClipIds, engineDispatch]);
  const handleVolumeChangeRaf = useRafThrottle(handleVolumeChange);

  const dispatchTransform = useCallback(
    (transformUpdate: Record<string, any>) => {
      if (selectedClipIds.length === 0) return;
      for (const id of selectedClipIds) {
        engineDispatch(updateTransform(id, transformUpdate));
      }
    },
    [selectedClipIds, engineDispatch]
  );
  const dispatchTransformRaf = useRafThrottle(dispatchTransform);

  const handleAdjustment = useCallback(
    (key: string, value: number) => {
      if (selectedClipIds.length === 0) return;
      // PREVIEW_FIX 4.2 — fall back to the adjustment's identity default
      // (brightness/contrast/saturation = 100), never 0 which would crush
      // the image. Unknown keys are ignored, not dispatched.
      if (!isAdjustmentKey(key)) return;
      const def = ADJUSTMENT_DEFS[key];
      const safeValue = Number.isFinite(value) ? value : def.defaultValue;
      for (const id of selectedClipIds) {
        const clip = engineStore.getState().clips[id];
        if (!clip) continue;
        const details = { ...clip.details, [key]: safeValue };
        const next = syncAdjustmentEffects(details, clip.appliedEffects ?? []);
        if (isNativeShell()) {
          pvLog(`adjust clip=${id} ${key}=${safeValue} kind=${def.kind}.${def.paramKey} fx=${next.length} (was ${(clip.appliedEffects ?? []).length})`);
        }
        engineDispatch({
          type: "UPDATE_CLIP",
          payload: {
            clipId: id,
            details: { [key]: safeValue },
            appliedEffects: next,
          },
        });
        verifyAdjustmentSync({ ...clip, details, appliedEffects: next });
      }
    },
    [selectedClipIds, engineDispatch]
  );

  const currentTimeMsValue = currentTimeMs();
  const details = (activeClip?.details ?? {}) as Record<string, any>;
  const from = activeClip?.display?.from ?? 0;
  const clipLocalTime = Math.max(0, currentTimeMsValue - from);
  const appliedEffects: AppliedEffect[] = activeClip?.appliedEffects ?? activeClip?.details?.appliedEffects ?? [];

  // Helper to ensure effect exists in appliedEffects (creates if not, updates if exists)
  const ensureEffect = useCallback(
    (effectKind: string, newParams: Record<string, unknown>) => {
      if (selectedClipIds.length === 0) return;
      
      // Apply to all selected clips
      for (const id of selectedClipIds) {
        const state = engineStore.getState();
        const targetClip = state.clips[id];
        const targetEffects: EngineAppliedEffect[] = targetClip?.appliedEffects ?? targetClip?.details?.appliedEffects ?? [];
        const existingIdx = targetEffects.findIndex(e => e.kind === effectKind);
        
        if (existingIdx >= 0) {
          const updatedEffects = [...targetEffects];
          updatedEffects[existingIdx] = {
            ...updatedEffects[existingIdx],
            params: { ...updatedEffects[existingIdx].params, ...newParams },
          };
          engineDispatch({
            type: "UPDATE_CLIP",
            payload: {
              clipId: id,
              appliedEffects: updatedEffects
            },
          });
        } else {
          let validatedParams = newParams;
          if (effectKind === "lumetri-color" && newParams) {
            if (!isLumetriColorParams(newParams)) {
              // Same idiom as engine/commands.ts:366 â€” the canonical Lumetri
              // shape lacks an index signature but params bags are
              // Record<string, unknown>.
              validatedParams = createLumetriColorParams() as unknown as Record<string, unknown>;
            }
          }
          if (effectKind === "asc-cdl" && (!newParams || Object.keys(newParams).length === 0)) {
            validatedParams = {
              slopeR: 1.0, slopeG: 1.0, slopeB: 1.0,
              offsetR: 0, offsetG: 0, offsetB: 0,
              powerR: 1.0, powerG: 1.0, powerB: 1.0,
              saturation: 1.0,
            };
          }
          engineDispatch({
            type: "APPLY_EFFECT",
            payload: {
              clipId: id,
              effect: {
                id: newEffectId(effectKind),
                kind: effectKind,
                params: validatedParams,
                enabled: true,
              },
            },
          });
        }
      }
},
    [selectedClipIds, appliedEffects, engineDispatch]
  );

  // Bypass All Effects toggle
  const [bypassAll, setBypassAll] = useState(false);

  // Handle paste effects (defined after appliedEffects)
  const handlePasteEffects = useCallback(() => {
    if (selectedClipIds.length === 0 || !hasClipboard) return;
    for (const id of selectedClipIds) {
      const newEffects = pasteEffects(id);
      if (newEffects) {
        const state = engineStore.getState();
        const targetClip = state.clips[id];
        const targetEffects: EngineAppliedEffect[] = targetClip?.appliedEffects ?? targetClip?.details?.appliedEffects ?? [];
        const pasted: EngineAppliedEffect[] = newEffects.map((e) => ({ ...e, enabled: true }));
        const merged = syncAdjustmentEffects(targetClip?.details ?? {}, [...targetEffects, ...pasted]);
        engineDispatch({
          type: "UPDATE_CLIP",
          payload: {
            clipId: id,
            appliedEffects: merged
          },
        });
      }
    }
  }, [selectedClipIds, hasClipboard, pasteEffects, engineDispatch]);

  // Handle copy all effects (defined after appliedEffects)
  const handleCopyAllEffects = useCallback(() => {
    if (!clipId || appliedEffects.length === 0) return;
    copyAllEffects(appliedEffects, clipId);
  }, [clipId, appliedEffects, copyAllEffects]);

  // Handle remove all effects
  const handleRemoveAllEffects = useCallback(() => {
    if (selectedClipIds.length === 0) return;
    if (isNativeShell()) {
      pvLog(`fx-remove-all clips=[${selectedClipIds.join(",")}]`);
    }
    for (const id of selectedClipIds) {
      removeEffectParamTracks(id);
      engineDispatch({
        type: "UPDATE_CLIP",
        payload: {
          clipId: id,
          appliedEffects: []
        },
      });
    }
  }, [selectedClipIds, engineDispatch]);

  // Handle remove individual effect
  const removeEffect = useCallback((index: number) => {
    if (selectedClipIds.length === 0) return;
    for (const id of selectedClipIds) {
      const state = engineStore.getState();
      const targetClip = state.clips[id];
      const targetEffects: EngineAppliedEffect[] = targetClip?.appliedEffects ?? targetClip?.details?.appliedEffects ?? [];
      const removedEffect = targetEffects[index];
      const newEffects = [...targetEffects];
      newEffects.splice(index, 1);
      if (isNativeShell()) {
        pvLog(`fx-remove clip=${id} kind=${removedEffect?.kind ?? "?"} id=${removedEffect?.id ?? "?"} remaining=${newEffects.length}`);
      }
      // Cascade: keyframes authored on this effect's params die with it.
      if (removedEffect?.id) removeEffectParamTracks(id, removedEffect.id);
      engineDispatch({
        type: "UPDATE_CLIP",
        payload: {
          clipId: id,
          appliedEffects: newEffects
        },
      });
    }
  }, [selectedClipIds, engineDispatch]);

  // Toggle bypass all effects
  const handleToggleBypassAll = useCallback(() => {
    if (selectedClipIds.length === 0) return;
    const newBypassState = !bypassAll;
    setBypassAll(newBypassState);
    
    // Update all effects with __muted flag on all selected clips
    for (const id of selectedClipIds) {
      const state = engineStore.getState();
      const targetClip = state.clips[id];
      const targetEffects: EngineAppliedEffect[] = targetClip?.appliedEffects ?? targetClip?.details?.appliedEffects ?? [];
      const updatedEffects = targetEffects.map(eff => ({
        ...eff,
        params: { ...eff.params, __muted: newBypassState }
      }));
      engineDispatch({
        type: "UPDATE_CLIP",
        payload: {
          clipId: id,
          appliedEffects: updatedEffects
        },
      });
    }
  }, [selectedClipIds, bypassAll, engineDispatch]);

  // Keyboard shortcuts
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (!clipId) return;
      // Ctrl+Shift+C = Copy all effects
      if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "c") {
        e.preventDefault();
        handleCopyAllEffects();
      }
      // Ctrl+Shift+V = Paste effects
      if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "v") {
        e.preventDefault();
        handlePasteEffects();
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [clipId, handleCopyAllEffects, handlePasteEffects]);

  // Gesture hygiene: a slider torn down mid-drag (clip deleted, selection
  // changed, panel unmounted) must not leak an open batch (would swallow the
  // NEXT gesture's undo entry) or a stuck gesture flag (would defer every
  // trailing refresh indefinitely). Ending records the partial drag as its
  // own single entry — honest, and bounded to one.
  useEffect(() => {
    return () => {
      endEffectDrag("interrupted slider gesture");
    };
  }, []);

  if (!activeClip) {
    return (
      <div className="flex flex-col items-center justify-center h-full text-muted-foreground text-[9px] gap-1 px-2 text-center">
        <Clock className="w-4 h-4 opacity-40" />
        <p>Select a clip to see properties</p>
      </div>
    );
  }

  return (
    <div 
      className="flex flex-col h-full overflow-hidden"
      style={{
        color: "#d2c4b3",
        fontSize: "10px",
        gap: "2px",
        letterSpacing: "0",
        lineHeight: "12px",
        padding: "0px 4px",
      }}
    >
      <div className="flex items-center justify-between px-1.5 py-1.5 border-b border-border/35 shrink-0">
        <span
          className="text-[10px] font-medium truncate max-w-[80px]"
          title={activeClip.name ?? "Clip"}
        >
          {activeClip.name ?? "Clip"}
        </span>
        <span className="text-[8px] text-muted-foreground shrink-0">{activeClip.type?.toUpperCase()}</span>
      </div>

      <div className="flex-1 overflow-y-auto overflow-x-hidden no-scrollbar">
        {activeClip.type === "colormatte" && (
          <EffectSection title="Color" defaultOpen>
            <div className="flex items-center gap-2 px-3 py-2">
              <input
                type="color"
                value={typeof (details as any).color === "string" ? (details as any).color : "#3B82F6"}
                onChange={(e) => dispatchEditRaf("color", e.target.value)}
                className="w-10 h-8 rounded border border-border/40 cursor-pointer bg-transparent"
              />
              <Input
                value={typeof (details as any).color === "string" ? (details as any).color : "#3B82F6"}
                onChange={(e) => dispatchEditRaf("color", e.target.value)}
                className="flex-1 h-8 text-xs font-mono"
              />
            </div>
          </EffectSection>
        )}

        <EffectSection title="Motion" defaultOpen>
          <PropertyRow
            clipId={clipId}
            property="positionX"
            label="Position X"
            value={activeClip.transform?.x ?? details.left ?? 0}
            min={-4000}
            max={4000}
            step={1}
            unit="px"
            currentTimeMs={clipLocalTime}
            onChange={(v) => {
              dispatchEditRaf("left", v);
              dispatchTransformRaf({ x: v });
            }}
          />
          <PropertyRow
            clipId={clipId}
            property="positionY"
            label="Position Y"
            value={activeClip.transform?.y ?? details.top ?? 0}
            min={-4000}
            max={4000}
            step={1}
            unit="px"
            currentTimeMs={clipLocalTime}
            onChange={(v) => {
              dispatchEditRaf("top", v);
              dispatchTransformRaf({ y: v });
            }}
          />
          <PropertyRow
            clipId={clipId}
            property="scale"
            label="Scale"
            value={activeClip.transform?.scaleX !== undefined ? activeClip.transform.scaleX * 100 : (details.scale !== undefined ? Number(details.scale) : 100)}
            min={1}
            max={500}
            step={1}
            unit="%"
            currentTimeMs={clipLocalTime}
            onChange={(v) => {
              const scaleFactor = v / 100;
              dispatchTransformRaf({ scaleX: scaleFactor, scaleY: scaleFactor });
              dispatchEditRaf("scale", v);
            }}
          />
          <PropertyRow
            clipId={clipId}
            property="rotation"
            label="Rotation"
            value={activeClip.transform?.rotate ?? details.rotate ?? 0}
            min={-360}
            max={360}
            step={1}
            unit="°"
            currentTimeMs={clipLocalTime}
            onChange={(v) => {
              dispatchEditRaf("rotate", v);
              dispatchTransformRaf({ rotate: v });
            }}
          />
          <PropertyRow
            clipId={clipId}
            property="anchorX"
            label="Anchor X"
            value={activeClip.transform?.anchorX !== undefined ? activeClip.transform.anchorX * 100 : 50}
            min={0}
            max={100}
            step={1}
            unit="%"
            currentTimeMs={clipLocalTime}
            onChange={(v) => {
              dispatchTransformRaf({ anchorX: v / 100 });
              dispatchEditRaf("anchorX", v / 100);
            }}
          />
          <PropertyRow
            clipId={clipId}
            property="anchorY"
            label="Anchor Y"
            value={activeClip.transform?.anchorY !== undefined ? activeClip.transform.anchorY * 100 : 50}
            min={0}
            max={100}
            step={1}
            unit="%"
            currentTimeMs={clipLocalTime}
            onChange={(v) => {
              dispatchTransformRaf({ anchorY: v / 100 });
              dispatchEditRaf("anchorY", v / 100);
            }}
          />
        </EffectSection>

        <EffectSection title="Opacity" defaultOpen>
          <PropertyRow
            clipId={clipId}
            property="opacity"
            label="Opacity"
            value={activeClip.transform?.opacity !== undefined ? Math.min(100, Math.max(0, activeClip.transform.opacity * 100)) : (details.opacity !== undefined ? Math.min(100, Math.max(0, Number(details.opacity) * 100)) : 100)}
            min={0}
            max={100}
            step={1}
            unit="%"
            currentTimeMs={clipLocalTime}
            onChange={(v) => {
              const normalized = Math.min(1, Math.max(0, v / 100));
              dispatchTransformRaf({ opacity: normalized });
              dispatchEditRaf("opacity", normalized);
            }}
          />

{(activeClip.type === "video" || activeClip.type === "image" || activeClip.type === "colormatte") && (
            <div className="mt-2 pt-2 border-t border-border/30">
              <MaskEditor
                masks={(details.masks as ClipMasks) || null}
                blendMode={(details.blendMode as string) || "normal"}
                canvasWidth={canvasSize.width}
                canvasHeight={canvasSize.height}
                onMaskChange={(newMasks) => {
                  dispatchEdit("masks", newMasks);
                }}
                onBlendModeChange={(mode) => {
                  dispatchEdit("blendMode", mode);
                }}
                onEnterDrawingMode={enterDrawingMode}
              />
            </div>
          )}

          {(activeClip.type === "video" || activeClip.type === "image" || activeClip.type === "audio") && (
            <EffectSection title="Time Remapping" defaultOpen={false}>
              <PropertyRow
                clipId={clipId}
                property="timeRemap"
                label="Speed"
                value={details.timeRemap ?? 100}
                min={0}
                max={1000}
                step={1}
                unit="%"
                currentTimeMs={clipLocalTime}
                onChange={(v) => {
                  const speed = Math.max(1, Math.min(1000, v));
                  dispatchEdit("timeRemap", speed);
                  // Adjust clip display duration for all selected clips
                  for (const id of selectedClipIds) {
                    const state = engineStore.getState();
                    const targetClip = state.clips[id];
                    if (!targetClip) continue;
                    const trimFrom = (targetClip.trim?.from ?? 0) as number;
                    const trimTo = (targetClip.trim?.to ?? 0) as number;
                    const sourceDuration = trimTo - trimFrom;
                    if (sourceDuration > 0) {
                      const newDisplayDuration = Math.round(sourceDuration / (speed / 100));
                      const displayFrom = (targetClip.display?.from ?? 0) as number;
                      engineDispatch({
                        type: "TRIM_CLIP",
                        payload: {
                          clipId: id,
                          display: { from: displayFrom, to: displayFrom + newDisplayDuration },
                          trim: { from: trimFrom, to: trimTo },
                        },
                      });
                    }
                  }
                }}
              />
              {/* Frame Blend (Phase 6 temporal foundation): how frames are
                  sampled when speed ≠ 100%. "Nearest" duplicates/drops frames
                  (current behaviour); "Frame Blend" cross-fades neighbouring
                  source frames in linear light (donor temporal.rs blending —
                  the donor's "optical flow" label is adopted under its honest
                  name; genuine optical flow is NOT claimed). */}
              <PropertyRow
                clipId={clipId}
                property="frameBlend"
                label="Frame Blend"
                value={details.frameBlend ?? 0}
                min={0}
                max={100}
                step={1}
                unit="%"
                currentTimeMs={clipLocalTime}
                onChange={(v) => dispatchEdit("frameBlend", Math.max(0, Math.min(100, v)))}
              />
              <label className="flex items-center justify-between px-2 py-1 text-xs">
                <span>Reverse Playback</span>
                <input
                  type="checkbox"
                  checked={(details.reverse as boolean) || false}
                  onChange={(e) => dispatchEdit("reverse", e.target.checked)}
                />
              </label>
            </EffectSection>
          )}
        </EffectSection>

        {(activeClip.type === "video" || activeClip.type === "image" || activeClip.type === "adjustment" || activeClip.type === "colormatte") && (
          <EffectSection title="Adjustments" defaultOpen={false}>
            <PropertyRow
              clipId={clipId}
              property="blur"
              label="Blur"
              value={details.blur ?? 0}
              min={0}
              max={100}
              step={1}
              currentTimeMs={clipLocalTime}
              onChange={(v) => handleAdjustment("blur", v)}
            />
            <PropertyRow
              clipId={clipId}
              property="brightness"
              label="Brightness"
              value={details.brightness ?? 100}
              min={0}
              max={200}
              step={1}
              unit="%"
              currentTimeMs={clipLocalTime}
              onChange={(v) => handleAdjustment("brightness", v)}
            />
            <PropertyRow
              clipId={clipId}
              property="contrast"
              label="Contrast"
              value={details.contrast ?? 100}
              min={0}
              max={200}
              step={1}
              unit="%"
              currentTimeMs={clipLocalTime}
              onChange={(v) => handleAdjustment("contrast", v)}
            />
            <PropertyRow
              clipId={clipId}
              property="saturation"
              label="Saturation"
              value={details.saturation ?? 100}
              min={0}
              max={200}
              step={1}
              unit="%"
              currentTimeMs={clipLocalTime}
              onChange={(v) => handleAdjustment("saturation", v)}
            />
          </EffectSection>
        )}

        {(activeClip.type === "video" || activeClip.type === "audio") && (
          <EffectSection title="Audio" defaultOpen>
            <PropertyRow
              clipId={clipId}
              property="volume"
              label="Volume"
              // details.volume is percent 0–200 (100 = unity). Same shared
              // parameter the timeline Volume slider edits. Show the audible
              // target's value (extraction-muted videos redirect to their
              // companion) so both UIs display the same number live.
              value={volumeValue}
              min={0}
              max={200}
              step={1}
              unit="%"
              currentTimeMs={clipLocalTime}
              onChange={handleVolumeChangeRaf}
            />
          </EffectSection>
        )}

        {(activeClip.type === "video" || activeClip.type === "image" || activeClip.type === "adjustment" || activeClip.type === "colormatte") && (
          <EffectSection title="Crop" defaultOpen={false}>
            <PropertyRow
              clipId={clipId}
              property="cropLeft"
              label="Left"
              value={details.cropLeft ?? 0}
              min={0}
              max={100}
              step={1}
              unit="%"
              currentTimeMs={clipLocalTime}
              onChange={(v) => dispatchEditRaf("cropLeft", v)}
            />
            <PropertyRow
              clipId={clipId}
              property="cropRight"
              label="Right"
              value={details.cropRight ?? 0}
              min={0}
              max={100}
              step={1}
              unit="%"
              currentTimeMs={clipLocalTime}
              onChange={(v) => dispatchEditRaf("cropRight", v)}
            />
            <PropertyRow
              clipId={clipId}
              property="cropTop"
              label="Top"
              value={details.cropTop ?? 0}
              min={0}
              max={100}
              step={1}
              unit="%"
              currentTimeMs={clipLocalTime}
              onChange={(v) => dispatchEditRaf("cropTop", v)}
            />
            <PropertyRow
              clipId={clipId}
              property="cropBottom"
              label="Bottom"
              value={details.cropBottom ?? 0}
              min={0}
              max={100}
              step={1}
              unit="%"
              currentTimeMs={clipLocalTime}
              onChange={(v) => dispatchEditRaf("cropBottom", v)}
            />
          </EffectSection>
        )}

        {(activeClip.type === "video" || activeClip.type === "image" || activeClip.type === "adjustment" || activeClip.type === "audio") && (
          <EffectSection 
            title={
              <div className="flex items-center gap-2">
                <span>Applied Effects ({appliedEffects.length})</span>
                {appliedEffects.length > 0 && (
                  <div
                    role="button"
                    tabIndex={0}
                    onClick={handleToggleBypassAll}
                    onKeyDown={(e) => e.key === 'Enter' && handleToggleBypassAll()}
                    className={cn(
                      "text-[9px] px-1.5 py-0.5 rounded transition-colors cursor-pointer",
                      bypassAll 
                        ? "bg-orange-500/20 text-orange-400 hover:bg-orange-500/30" 
                        : "bg-muted/30 text-muted-foreground hover:bg-muted/50"
                    )}
                    title={bypassAll ? "Enable all effects" : "Bypass all effects"}
                  >
                    {bypassAll ? "â—‰ BYPASSED" : "â—‹ BYPASS"}
                  </div>
                )}
              </div>
            } 
            defaultOpen
          >
            {/* Phase 1: DSP quarantine diagnostics â€” never let audio die silently. */}
            <AudioHealthBanner
              effects={appliedEffects}
              onBypass={(eid) => {
                if (!clipId) return;
                const current = engineStore.getState().clips[clipId]?.appliedEffects ?? [];
                engineDispatch({
                  type: "UPDATE_CLIP",
                  payload: {
                    clipId,
                    appliedEffects: current.map((f) => (f.id === eid ? { ...f, enabled: false } : f)),
                  },
                });
              }}
              onReset={(eid) => {
                if (!clipId) return;
                // Param-object nudge: changes the mixer rebuild signature so a
                // fresh (clean) stage instance replaces the quarantined one.
                const current = engineStore.getState().clips[clipId]?.appliedEffects ?? [];
                engineDispatch({
                  type: "UPDATE_CLIP",
                  payload: {
                    clipId,
                    appliedEffects: current.map((f) =>
                      f.id === eid ? { ...f, params: { ...(f.params ?? {}), _resetAt: Date.now() } } : f
                    ),
                  },
                });
              }}
            />
            {appliedEffects.length === 0 ? (
              <div className="px-1.5 py-1 text-[8px] text-muted-foreground">
                No effects applied. Drag effects from the Effects tab or use keyboard shortcuts.
                <div className="mt-1 text-[7px] opacity-60">
                  Ctrl+Shift+C = Copy | Ctrl+Shift+V = Paste
                </div>
              </div>
            ) : (
              <AppliedEffectsContextMenu
                effects={appliedEffects}
                hasClipboard={hasClipboard}
                clipboardCount={clipboardCount}
                onCopyAllEffects={handleCopyAllEffects}
                onPasteEffects={handlePasteEffects}
                onRemoveAllEffects={handleRemoveAllEffects}
              >
                <SimpleEffectList
                  effects={appliedEffects}
                  onReorder={(fromIndex, toIndex) => {
                    if (selectedClipIds.length === 0) return;
                    for (const id of selectedClipIds) {
                      const state = engineStore.getState();
                      const targetClip = state.clips[id];
                      const targetEffects: EngineAppliedEffect[] = targetClip?.appliedEffects ?? targetClip?.details?.appliedEffects ?? [];
                      const newEffects = [...targetEffects];
                      const [moved] = newEffects.splice(fromIndex, 1);
                      newEffects.splice(toIndex, 0, moved);
                      engineDispatch({
                        type: "UPDATE_CLIP",
                        payload: {
                          clipId: id,
                          appliedEffects: newEffects
                        },
                      });
                    }
                  }}
                >
                  {(effect, index) => (
                    <EffectContextMenu
                      effect={effect}
                      clipId={clipId}
                      hasClipboard={hasClipboard}
                      clipboardCount={clipboardCount}
                      onCutEffect={() => {
                        cutEffect(effect, clipId);
                        removeEffect(index);
                      }}
                      onCopyEffect={() => copyEffect(effect, clipId)}
                      onCopyAllEffects={handleCopyAllEffects}
                      onPasteEffects={() => {
                        if (selectedClipIds.length === 0) return;
                        for (const id of selectedClipIds) {
                          const newEffects = pasteEffects(id);
                          if (newEffects) {
                            const state = engineStore.getState();
                            const targetClip = state.clips[id];
                            const currentEffects: EngineAppliedEffect[] = targetClip?.appliedEffects ?? targetClip?.details?.appliedEffects ?? [];
                            const pasted: EngineAppliedEffect[] = newEffects.map((e) => ({ ...e, enabled: true }));
                            const merged = syncAdjustmentEffects(targetClip?.details ?? {}, [...currentEffects, ...pasted]);
                            engineDispatch({
                              type: "UPDATE_CLIP",
                              payload: {
                                clipId: id,
                                appliedEffects: merged
                              },
                            });
                          }
                        }
                      }}
                      onRemoveEffect={() => removeEffect(index)}
                    >
                      <AppliedEffectRow
                        key={`${effect.id}-${index}`}
                        effect={effect}
                        clipId={clipId}
                        onRemove={() => removeEffect(index)}
                        onCopy={() => copyEffect(effect, clipId)}
                        bypassAll={bypassAll}
                      />
                    </EffectContextMenu>
                  )}
                </SimpleEffectList>
              </AppliedEffectsContextMenu>
            )}
          </EffectSection>
        )}

        <EffectSection title="Clip Info" defaultOpen={false}>
          <div className="px-3 py-2 space-y-1 text-xs text-muted-foreground">
            <div className="flex justify-between">
              <span>Type</span>
              <span className="text-foreground">{activeClip.type}</span>
            </div>
            <div className="flex justify-between">
              <span>Duration</span>
              <span className="text-foreground">
                {activeClip.display
                  ? `${((activeClip.display.to - activeClip.display.from) / 1000).toFixed(2)}s`
                  : "â€”"}
              </span>
            </div>
            <div className="flex justify-between">
              <span>Timeline In</span>
              <span className="text-foreground">
                {activeClip.display ? `${(activeClip.display.from / 1000).toFixed(2)}s` : "â€”"}
              </span>
            </div>
            <div className="flex justify-between">
              <span>Timeline Out</span>
              <span className="text-foreground">
                {activeClip.display ? `${(activeClip.display.to / 1000).toFixed(2)}s` : "â€”"}
              </span>
            </div>
          </div>
        </EffectSection>
      </div>
    </div>
  );
};

export default EffectControlsPanel;



