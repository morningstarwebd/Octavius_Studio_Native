"use client";

/**
 * transition-panel.tsx
 * â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
 * Side Panel with two tabs:
 *   1. Transition â€” edit the selected transition or browse transitions
 *   2. Keyframes  â€” placeholder (to be implemented later)
 *
 * Matches the RightSidebar's Tabs pattern for visual consistency.
 */

import React, { useState, useCallback, useMemo, useSyncExternalStore } from "react";
import { ChevronLeft, ChevronDown, ChevronRight, X, Search, Diamond } from "lucide-react";

import { toast } from "sonner";
import { cn } from "@/lib/utils";
import { isNativeShell } from "../bridge/native-event-bridge";
import { pvLog, pvWarn } from "../bridge/preview-diag";
import { Tabs, TabsList, TabsTrigger, TabsContent } from "@/components/ui/tabs";
import {
  useEngineSelector,
  useEngineDispatch,
  useEngineSelection,
} from "../engine/engine-provider";
import { selectSelectedTransition, selectActiveClip, selectClipAtPlayhead } from "../engine/selectors";
import { updateTransition, removeTransition, applyTransition, setSelection } from "../engine/commands";
import { engineStore, type Clip, type Transition, type TransitionPlacement } from "../engine/engine-core";
import { transitionIntervalMs, resolveVisualTransitionTarget, isVisualTransitionTarget } from "../engine/engine-core";
import {
  computeAvailableOutgoingHandle,
  computeAvailableIncomingHandle,
  clampTransitionDuration,
  MIN_TRANSITION_DURATION_MS,
} from "../engine/transition-overlap";
import {
  getTransitionDef,
  VIDEO_TRANSITIONS,
  TRANSITION_CATEGORY_LABELS,
  TRANSITION_CATEGORY_ORDER,
  getTransitionsByCategory,
  isTransitionDisabled,
  type VideoTransitionDef,
  type TransitionCategory,
} from "../data/video-transitions";
import { isParityVerified } from "../transitions/parity-verified";
import {
  ADOPTED_TRANSITIONS,
} from "../data/adopted-transitions";
import { AdoptedTransitionBrowser } from "./adopted-transition-panel";
import {
  defaultTransitionParams,
  readBoolParam,
  readNumberParam,
  readStringParam,
  type TransitionParamValue,
} from "../transitions/params";

/* â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
 * Shared styles
 * â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€ */

const controlLabel = "text-muted-foreground text-[10px]";
const sectionBorder = "border-b border-border/30";

/* â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
 * Clip Name Display
 * â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€ */

const ClipConnectionDisplay: React.FC<{ transition: Transition }> = ({
  transition,
}) => {
  const outgoingClip = useEngineSelector<Clip | null>(
    (p) => (p.clips[transition.outgoingClipId] as Clip) ?? null
  );
  const incomingClip = useEngineSelector<Clip | null>(
    (p) =>
      transition.incomingClipId
        ? (p.clips[transition.incomingClipId] as Clip) ?? null
        : null
  );

  return (
    <div className="flex items-center gap-1.5 px-2.5 py-1.5">
      <div className="flex items-center gap-1 flex-1 min-w-0">
        <span className="text-[9px] text-foreground/80 truncate max-w-[80px]" title={outgoingClip?.name ?? "Unknown"}>
          {outgoingClip?.name ?? "Unknown"}
        </span>
        <span className="text-[8px] text-muted-foreground shrink-0">
          {transition.incomingClipId ? "â†’" : "â¬’"}
        </span>
        <span
          className="text-[9px] text-foreground/80 truncate max-w-[80px]"
          title={incomingClip?.name ?? (transition.incomingClipId ? "Unknown" : "Edge")}
        >
          {incomingClip?.name ?? (transition.incomingClipId ? "Unknown" : "Edge")}
        </span>
      </div>
    </div>
  );
};

/* â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
 * Per-Transition Custom Controls
 * â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€ */

const TransitionCustomControls: React.FC<{
  transition: Transition;
  def: VideoTransitionDef;
}> = ({ transition, def }) => {
  const engineDispatch = useEngineDispatch();

  // Lock 1: engineDispatch IS the facade — it already routes to the native
  // store in-shell. A second mirrorCommandToNative here would dispatch twice.
  const dispatch = (command: ReturnType<typeof updateTransition>) => {
    engineDispatch(command);
  };

  // The project-state bag is TYPED (number | string | boolean) and is only
  // narrowed to shader uniforms at the render bridge
  // (`encodeTransitionParams`). No cast: a color/toggle/select value stays
  // the type its control authored, so `gl.uniform1f` can never receive a
  // string and silently become NaN.
  const updateParam = useCallback(
    (key: string, value: TransitionParamValue) => {
      dispatch(
        updateTransition(transition.id, {
          params: { ...transition.params, [key]: value },
        })
      );
    },
    [transition.id, transition.params, dispatch]
  );

  if (def.controls.length === 0) return null;

  return (
    <div className={cn("pt-1 space-y-2", sectionBorder)}>
      <div className="px-2.5 py-1">
        <span className="text-[9px] text-muted-foreground font-medium uppercase tracking-wide">
          Controls
        </span>
      </div>
      {def.controls.map((ctrl) => (
        <div key={ctrl.key} className="px-2.5 pb-1.5">
          <label className="flex flex-col gap-1">
            <span className={controlLabel}>{ctrl.label}</span>

            {ctrl.type === "range" && (
              <div className="flex items-center gap-2">
                <input
                  type="range"
                  min={ctrl.min ?? 0}
                  max={ctrl.max ?? 1}
                  step={ctrl.step ?? 0.01}
                  value={readNumberParam(transition.params, ctrl)}
                  onChange={(e) => updateParam(ctrl.key, Number(e.target.value))}
                  className="flex-1 accent-primary h-1"
                />
                <span className="text-[9px] tabular-nums w-10 text-right text-muted-foreground">
                  {readNumberParam(transition.params, ctrl).toFixed(2)}
                </span>
              </div>
            )}

            {ctrl.type === "select" && ctrl.options && (() => {
              // Selects store the option VALUE in the typed bag; the shader
              // uniform is the option index (see encodeTransitionParams).
              const currentValue = readStringParam(transition.params, ctrl);
              const currentIdx =
                ctrl.options.findIndex((o) => o.value === currentValue);
              return (
                <select
                  value={String(currentIdx >= 0 ? currentIdx : 0)}
                  onChange={(e) => {
                    const opt = ctrl.options?.[Number(e.target.value)];
                    if (opt) updateParam(ctrl.key, opt.value);
                  }}
                  className="h-6 text-[10px] bg-transparent border border-border/40 rounded px-1.5"
                >
                  {ctrl.options.map((opt, idx) => (
                    <option key={idx} value={String(idx)}>
                      {opt.label}
                    </option>
                  ))}
                </select>
              );
            })()}

            {ctrl.type === "color" && (
              <input
                type="color"
                value={readStringParam(transition.params, ctrl) || "#000000"}
                onChange={(e) => updateParam(ctrl.key, e.target.value)}
                className="w-6 h-6 rounded cursor-pointer border border-border/40"
              />
            )}

            {ctrl.type === "toggle" && (
              <button
                onClick={() =>
                  updateParam(ctrl.key, !readBoolParam(transition.params, ctrl))
                }
                className={cn(
                  "w-9 h-4 rounded-full transition-colors",
                  readBoolParam(transition.params, ctrl)
                    ? "bg-primary"
                    : "bg-muted"
                )}
              >
                <div
                  className={cn(
                    "w-3 h-3 rounded-full bg-white transition-transform mx-0.5",
                    readBoolParam(transition.params, ctrl) && "translate-x-4"
                  )}
                />
              </button>
            )}
          </label>
        </div>
      ))}
    </div>
  );
};

/* â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
 * Transition Edit View (when a transition is selected)
 * â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€ */

const TransitionEditView: React.FC<{ transition: Transition }> = ({
  transition,
}) => {
  const engineDispatch = useEngineDispatch();
  const adoptedDef = useMemo(() => {
    return ADOPTED_TRANSITIONS.find(
      (a) => a.hostKind === transition.kind || a.donorId === transition.kind
    );
  }, [transition.kind]);
  const def = getTransitionDef(transition.kind);
  const displayName = adoptedDef?.name ?? def?.name ?? transition.kind;
  const displayGroup = adoptedDef?.group ?? (def?.category ? TRANSITION_CATEGORY_LABELS[def.category] ?? def.category : undefined);

  // Lock 1: engineDispatch IS the facade.
  const dispatch = (
    command: ReturnType<typeof updateTransition> | ReturnType<typeof removeTransition> | ReturnType<typeof setSelection>
  ) => {
    engineDispatch(command);
  };

  const handleDurationChange = useCallback(
    (ms: number) => {
      dispatch(updateTransition(transition.id, { durationMs: ms }));
    },
    [transition.id, dispatch]
  );

  const handleAlignmentChange = useCallback(
    (alignment: "center" | "start" | "end") => {
      dispatch(updateTransition(transition.id, { alignment }));
    },
    [transition.id, dispatch]
  );

  const handleEasingChange = useCallback(
    (easing: Transition["easing"]) => {
      dispatch(updateTransition(transition.id, { easing }));
    },
    [transition.id, dispatch]
  );

  const handleReverseChange = useCallback(
    (reverse: boolean) => {
      dispatch(updateTransition(transition.id, { reverse }));
    },
    [transition.id, dispatch]
  );

  const handleRemove = useCallback(() => {
    dispatch(removeTransition(transition.id));
    dispatch(setSelection([]));
  }, [transition.id, dispatch]);

  return (
    <div className="flex flex-col h-full overflow-hidden">
      {/* Header */}
      <div className="px-2.5 py-1.5 border-b border-border/30 shrink-0 flex items-center gap-1.5">
        <button
          onClick={() => dispatch(setSelection([]))}
          className="text-muted-foreground hover:text-foreground p-1 rounded hover:bg-white/5 transition-colors shrink-0"
          title="Back to transitions list"
        >
          <ChevronLeft className="w-3.5 h-3.5" />
        </button>
        <span className="w-3.5 h-3.5 rounded-sm bg-violet-400/20 shrink-0" />
        <div className="flex-1 min-w-0">
          <div className="text-[11px] font-medium truncate">
            {displayName}
          </div>
          {displayGroup && (
            <div className="text-[9px] text-muted-foreground capitalize">
              {displayGroup}
            </div>
          )}
        </div>
        <button
          onClick={handleRemove}
          className="text-[9px] text-red-400 hover:text-red-300 px-1.5 py-0.5 rounded hover:bg-red-500/10 transition-colors shrink-0"
          title="Remove transition"
        >
          <X className="w-3 h-3" />
        </button>
      </div>

      <div className="flex-1 overflow-y-auto no-scrollbar">
        {/* Clip Connection */}
        <div className={sectionBorder}>
          <ClipConnectionDisplay transition={transition} />
        </div>

        {/* Handle Warning */}
        {transition.handles?.warning && (
          <div className={cn("px-2.5 py-1.5", sectionBorder)}>
            <div className="text-[9px] text-gray-400 bg-gray-500/10 border border-gray-500/20 rounded px-2 py-1.5">
              Clips don't have enough unused media for the full transition
              duration
            </div>
          </div>
        )}

        {/* Duration */}
        <div className={cn("px-2.5 py-2 space-y-1", sectionBorder)}>
          <div className="flex items-center justify-between">
            <span className={controlLabel}>Duration</span>
            <div className="flex items-center gap-1 text-[9px] text-muted-foreground">
              <input
                type="number"
                min={100}
                max={5000}
                step={50}
                value={transition.durationMs}
                onChange={(e) => {
                  const val = Number(e.target.value);
                  if (val >= 100 && val <= 5000) handleDurationChange(val);
                }}
                className="w-14 h-5 px-1 text-right bg-background border border-border/50 rounded text-[9px] tabular-nums"
              />
              <span>ms</span>
              <span className="text-muted-foreground/60 tabular-nums">
                ({(transition.durationMs / 1000).toFixed(2)}s)
              </span>
            </div>
          </div>
          <div className="flex items-center gap-2">
            <input
              type="range"
              min={100}
              max={5000}
              step={50}
              value={transition.durationMs}
              onChange={(e) => handleDurationChange(Number(e.target.value))}
              className="flex-1 accent-primary h-1"
            />
          </div>
        </div>

        {/* Alignment / In-Out */}
        <div className={cn("px-2.5 py-2 space-y-1", sectionBorder)}>
          <span className={controlLabel}>In / Out Alignment</span>
          <div className="flex rounded overflow-hidden border border-border/40">
            {(["start", "center", "end"] as const).map((align) => (
              <button
                key={align}
                onClick={() => handleAlignmentChange(align)}
                className={cn(
                  "flex-1 py-1 text-[9px] transition-colors",
                  transition.alignment === align
                    ? "bg-primary text-primary-foreground font-medium"
                    : "bg-transparent hover:bg-muted/50 text-muted-foreground"
                )}
              >
                {align === "start"
                  ? "Start at Cut (In)"
                  : align === "end"
                    ? "End at Cut (Out)"
                    : "Center"}
              </button>
            ))}
          </div>
          {/* Visual alignment indicator */}
          <div className="flex items-center gap-0.5 mt-1">
            <div className="h-1.5 flex-1 rounded-full bg-muted/30 relative overflow-hidden">
              <div
                className="absolute top-0 h-full bg-violet-400/50 rounded-full transition-[width,left]"
                style={{
                  left:
                    transition.alignment === "start"
                      ? "0%"
                      : transition.alignment === "end"
                        ? "50%"
                        : "25%",
                  width: "50%",
                }}
              />
              <div className="absolute top-0 left-1/2 w-px h-full bg-foreground/30" />
            </div>
          </div>
        </div>

        {/* Easing */}
        <div className={cn("px-2.5 py-2 space-y-1", sectionBorder)}>
          <span className={controlLabel}>Easing</span>
          <select
            value={transition.easing}
            onChange={(e) =>
              handleEasingChange(e.target.value as Transition["easing"])
            }
            className="h-6 text-[10px] bg-transparent border border-border/40 rounded px-1.5 w-full"
          >
            <option value="linear">Linear</option>
            <option value="ease-in">Ease In</option>
            <option value="ease-out">Ease Out</option>
            <option value="ease-in-out">Ease In Out</option>
            <option value="ease-in-out-cubic">Ease In Out Cubic</option>
          </select>
        </div>

        {/* Reverse */}
        <div className={cn("px-2.5 py-2", sectionBorder)}>
          <label className="flex items-center gap-2 cursor-pointer" title="Invert motion or sweep direction for directional transitions">
            <input
              type="checkbox"
              checked={transition.reverse}
              onChange={(e) => handleReverseChange(e.target.checked)}
              className="accent-primary"
            />
            <span className={controlLabel}>Reverse</span>
          </label>
          <p className="text-[9px] text-muted-foreground/70 mt-0.5">
            Inverts sweep direction. For granular angle or direction, use controls below.
          </p>
        </div>

        {/* Per-Transition Controls */}
        {def && (
          <TransitionCustomControls transition={transition} def={def} />
        )}
      </div>
    </div>
  );
};

/**
 * Canonical transition placement resolver.
 * "Start" maps to IN (fade-in at cut head), a neighbor maps to BETWEEN (junction),
 * and trailing edge maps to OUT (fade-out at cut tail).
 */
export function resolveEffectivePlacement(
  incomingClipId: string | null | undefined,
  place: "auto" | "start" | "end" | "between" = "auto",
): TransitionPlacement {
  return incomingClipId ? "BETWEEN" : place === "start" ? "IN" : "OUT";
}

/* ─────────────────────────────────────────────────────────────────────────────
 * Transitions Tab Content (Adopted catalogue or Selected Transition Editor)
 * ─────────────────────────────────────────────────────────────────────────── */

const TransitionsTabContent: React.FC = () => {
  const selectedTransition = useEngineSelector(selectSelectedTransition);

  if (selectedTransition) {
    return <TransitionEditView transition={selectedTransition} />;
  }

  return <AdoptedTransitionBrowser />;
};

/* â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
 * Keyframes Tab Content
 * â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€ */

import KeyframePanel from "./keyframe-panel";
import { useKeyframePanelFocus } from "../store/use-keyframe-selection";
import CurveTab from "../curves/graph/curve-tab";

const KeyframesTabContent: React.FC = () => {
  return <KeyframePanel />;
};

const CurveTabContent: React.FC = () => {
  return <CurveTab />;
};

/* â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
 * Main Transition Panel (with tabs)
 */

/* Side-panel tab store — module singleton + useSyncExternalStore.
 *
 * WHY: expanding the panel portals the subtree into the floating layer
 * (ResizablePanelWrapper), which unmounts/remounts it — a local useState
 * would reset to "transition" on every expand. The active tab must persist
 * so double-click-expanding from Curve or Keyframes re-opens THAT tab.
 */

let _sidePanelTab = "transitions";
const _tabListeners = new Set<() => void>();

function subscribeSidePanelTab(l: () => void): () => void {
  _tabListeners.add(l);
  return () => { _tabListeners.delete(l); };
}

function setSidePanelTab(tab: string) {
  const target = tab === "transition" || tab === "adopted" ? "transitions" : tab;
  if (target === _sidePanelTab) return;
  _sidePanelTab = target;
  for (const l of _tabListeners) l();
}

function useSidePanelTab(): [string, (t: string) => void] {
  const tab = useSyncExternalStore(subscribeSidePanelTab, () => _sidePanelTab, () => _sidePanelTab);
  const setTab = useCallback((t: string) => setSidePanelTab(t), []);
  return [tab, setTab];
}

const TransitionPanel: React.FC = () => {
  // Tab persists across expand/collapse remounts (module store above) so
  // double-click-expanding always opens the tab the user is actually in.
  // The floating-expand portal unmounts/remounts this subtree, which would
  // reset local useState back to default — hence the module singleton.
  const [tab, setTab] = useSidePanelTab();
  const focus = useKeyframePanelFocus();
  const selectedTransition = useEngineSelector(selectSelectedTransition);
  const lastHandledSeq = React.useRef<number>(0);

  React.useEffect(() => {
    if (focus && focus.seq !== lastHandledSeq.current) {
      lastHandledSeq.current = focus.seq;
      setTab("keyframes");
    }
  }, [focus, setTab]);

  React.useEffect(() => {
    if (selectedTransition) {
      setTab("transitions");
    }
  }, [selectedTransition, setTab]);

  return (
    <div className="flex flex-col h-full min-h-0 overflow-hidden @container">
      <Tabs value={tab} onValueChange={setTab} className="flex flex-col h-full gap-0">
        {/* Tab bar — Transitions, Keyframes, and Curve */}
        <TabsList className="studio-tabbar flex-none h-9 px-1.5 gap-0.5 border-b rounded-none shrink-0 w-full panel-expand-group overflow-x-auto no-scrollbar justify-start" style={{ ["--peg-delay" as string]: "0ms" }}>
          <TabsTrigger value="transitions" className="text-[10px] h-full px-2 rounded-none font-medium shrink-0 whitespace-nowrap">
            Transitions
          </TabsTrigger>
          <TabsTrigger value="keyframes" className="text-[10px] h-full px-2 rounded-none font-medium shrink-0 whitespace-nowrap">
            Keyframes
          </TabsTrigger>
          <TabsTrigger value="curve" className="text-[10px] h-full px-2 rounded-none font-medium shrink-0 whitespace-nowrap">
            Curve
          </TabsTrigger>
        </TabsList>
        <TabsContent value="transitions" className="flex-1 overflow-hidden mt-0">
          <TransitionsTabContent />
        </TabsContent>
        <TabsContent value="keyframes" className="flex-1 overflow-hidden mt-0">
          <KeyframesTabContent />
        </TabsContent>
        <TabsContent value="curve" className="flex-1 overflow-hidden mt-0">
          <CurveTabContent />
        </TabsContent>
      </Tabs>
    </div>
  );
};

export default TransitionPanel;
