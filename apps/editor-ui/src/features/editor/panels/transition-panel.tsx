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
import { ChevronDown, ChevronRight, X, Search, Diamond } from "lucide-react";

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
import { updateTransition, removeTransition, applyTransition } from "../engine/commands";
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
  const def = getTransitionDef(transition.kind);

  // Lock 1: engineDispatch IS the facade (see above).
  const dispatch = (
    command: ReturnType<typeof updateTransition> | ReturnType<typeof removeTransition>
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
  }, [transition.id, dispatch]);

  return (
    <div className="flex flex-col h-full overflow-hidden">
      {/* Header */}
      <div className="px-2.5 py-1.5 border-b border-border/30 shrink-0 flex items-center gap-2">
        <span className="w-3.5 h-3.5 rounded-sm bg-violet-400/20 shrink-0" />
        <div className="flex-1 min-w-0">
          <div className="text-[11px] font-medium truncate">
            {def?.name ?? transition.kind}
          </div>
          {def?.category && (
            <div className="text-[9px] text-muted-foreground capitalize">
              {TRANSITION_CATEGORY_LABELS[def.category] ?? def.category}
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
          <span className={controlLabel}>Duration</span>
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
            <span className="text-[9px] tabular-nums w-14 text-right text-muted-foreground">
              {transition.durationMs}ms
            </span>
          </div>
          <div className="text-[8px] text-muted-foreground/50 tabular-nums">
            {(transition.durationMs / 1000).toFixed(2)}s
          </div>
        </div>

        {/* Alignment */}
        <div className={cn("px-2.5 py-2 space-y-1", sectionBorder)}>
          <span className={controlLabel}>Alignment</span>
          <div className="flex rounded overflow-hidden border border-border/40">
            {(["center", "start", "end"] as const).map((align) => (
              <button
                key={align}
                onClick={() => handleAlignmentChange(align)}
                className={cn(
                  "flex-1 py-1 text-[9px] transition-colors",
                  transition.alignment === align
                    ? "bg-primary text-primary-foreground"
                    : "bg-transparent hover:bg-muted/50 text-muted-foreground"
                )}
              >
                {align === "start"
                  ? "Start at Cut"
                  : align === "end"
                    ? "End at Cut"
                    : "Center"}
              </button>
            ))}
          </div>
          {/* Visual alignment indicator */}
          <div className="flex items-center gap-0.5 mt-1">
            <div className="h-1.5 flex-1 rounded-full bg-muted/30 relative overflow-hidden">
              <div
                className="absolute top-0 h-full bg-violet-400/50 rounded-full transition-[width]"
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

/* â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
 * Transition Browser (when no transition is selected)
 * â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€ */

const CategorySection: React.FC<{
  label: string;
  count: number;
  defaultOpen?: boolean;
  children: React.ReactNode;
}> = ({ label, count, defaultOpen = false, children }) => {
  const [open, setOpen] = useState(defaultOpen);
  if (count === 0) return null;

  return (
    <div className="border-b border-border/20 last:border-b-0">
      <button
        onClick={() => setOpen(!open)}
        className="flex items-center gap-1.5 w-full px-2.5 py-[7px] hover:bg-white/[0.03] transition-colors text-left group"
      >
        <span className="text-muted-foreground/50 group-hover:text-foreground/70 transition-colors">
          {open ? (
            <ChevronDown className="w-2.5 h-2.5" />
          ) : (
            <ChevronRight className="w-2.5 h-2.5" />
          )}
        </span>
        <span className="text-[10px] font-light tracking-[0.13em] text-muted-foreground/70 group-hover:text-foreground/80 transition-colors uppercase flex-1 truncate">
          {label}
        </span>
        <span className="text-[9px] font-light tracking-wide text-muted-foreground/35 tabular-nums">{count}</span>
      </button>
      {open && <div className="pb-1 grid grid-cols-1 @[760px]:grid-cols-2 gap-x-4 content-start max-w-[700px] mx-auto w-full px-1">{children}</div>}
    </div>
  );
};

const TransitionBrowserCard: React.FC<{
  transition: VideoTransitionDef;
  onApply: (t: VideoTransitionDef) => void;
  disabled?: boolean;
}> = ({ transition, onApply, disabled }) => {
  const locked = !!disabled || isTransitionDisabled(transition.kind);
  return (
    <div
      onClick={() => !locked && onApply(transition)}
      title={
        isTransitionDisabled(transition.kind)
          ? `${transition.name} â€” disabled (coming soon)`
          : disabled
            ? "Select a clip or move playhead over a clip"
            : `${transition.name} â€” ${transition.description}`
      }
      className={cn(
        "group flex items-center gap-2 px-2.5 py-1.5 rounded cursor-pointer hover:bg-white/8 transition-colors select-none",
        locked && "opacity-40 cursor-not-allowed hover:bg-transparent"
      )}
    >
      <div className="flex-none w-1 h-5 flex flex-col gap-[2px] justify-center opacity-30 group-hover:opacity-60">
        {[0, 1, 2].map((i) => (
          <div key={i} className="w-1 h-[2px] rounded-full bg-current" />
        ))}
      </div>
      <span className="text-[10px] text-foreground/90 truncate flex-1 leading-tight">
        {transition.name}
      </span>
      {isTransitionDisabled(transition.kind) ? (
        <span className="text-[8px] text-muted-foreground/70 shrink-0 italic">Disabled</span>
      ) : (
        <span className="text-[8px] text-muted-foreground shrink-0 opacity-60 group-hover:opacity-100">
          {transition.defaultDuration}s
        </span>
      )}
    </div>
  );
};

type TransitionPlace = "auto" | "start" | "end" | "between";

const PLACE_OPTIONS: { value: TransitionPlace; label: string; title: string }[] = [
  { value: "auto", label: "Auto", title: "Auto: closest junction to playhead" },
  { value: "start", label: "Start", title: "Fade-in at start of selected clip" },
  { value: "end", label: "End", title: "Fade-out at end of selected clip" },
  { value: "between", label: "Between", title: "Between selected clip and its neighbour" },
];

const TransitionBrowser: React.FC = () => {
  const [search, setSearch] = useState("");
  const [place, setPlace] = useState<TransitionPlace>("auto");
  // Prefer the explicitly selected clip WHEN IT IS VISUAL. Fall back to the
  // visual clip at the playhead so the user can still apply transitions
  // without having to first select a clip. PREVIEW_FIX Phase 6: a selected
  // audio clip must never win over a video clip under the playhead.
  const activeClip = useEngineSelector(selectActiveClip);
  const playheadClip = useEngineSelector(selectClipAtPlayhead, { skipPlayhead: false });
  const targetClip = resolveVisualTransitionTarget(activeClip, playheadClip);
  const dispatch = useEngineDispatch();

  const handleApply = useCallback(
    (t: VideoTransitionDef) => {
      if (isTransitionDisabled(t.kind)) return;
      if (!targetClip) {
        toast.error("Select a video clip", { description: "Video transitions can only be applied to video or image clips." });
        return;
      }
      if (isNativeShell()) {
        pvLog(`transition-apply kind=${t.kind} target=${targetClip.id} type=${targetClip.type} track=${targetClip.trackId} place=${place} (active=${activeClip?.id ?? "none"}:${activeClip?.type ?? "-"} playhead=${playheadClip?.id ?? "none"}:${playheadClip?.type ?? "-"})`);
      }

      const state = engineStore.getState();
      const clip = state.clips[targetClip.id] as Clip | undefined;
      if (!clip) {
        toast.error("Clip not found", { description: "The selected clip may have been deleted." });
        return;
      }

      // All other clips on the same track, sorted by start time.
      const sameTrack = (Object.values(state.clips) as Clip[])
        .filter((c) => c.trackId === clip.trackId && c.id !== targetClip.id)
        .sort((a, b) => a.display.from - b.display.from);

      // Immediately previous clip: last one whose .to is <= the
      // target's .from (with 1ms tolerance for floating point).
      const previous =
        [...sameTrack]
          .filter((c) => c.display.to <= clip.display.from + 1)
          .sort((a, b) => b.display.to - a.display.to)[0] ?? null;
      // Immediately next clip: first one whose .from is >= target's .to.
      const next =
        sameTrack.find((c) => c.display.from >= clip.display.to - 1) ?? null;

      // Resolve the (outgoing, incoming) pair based on the user's
      // chosen "place" selector.
      let outgoingClipId: string | null = null;
      let incomingClipId: string | null = null;

      if (place === "start") {
        // "Start" = a fade-IN at the START of the selected clip.
        //
        // The transition belongs to the TARGET clip with placement IN: the
        // window sits inside the clip's own display range and the second
        // side is black.
        //
        // The retired code took the PREVIOUS clip as the outgoing side (and
        // so produced a junction BETWEEN transition), or — when there was no
        // previous clip — kept the placement at OUT, which put the fade at
        // the clip's TAIL. Either way the stored placement never recorded
        // that the user asked for an IN, and the interval did not match the
        // control's own label ("Fade-in at start of selected clip").
        outgoingClipId = targetClip.id;
        incomingClipId = null;
      } else if (place === "end") {
        outgoingClipId = targetClip.id;
        incomingClipId = null;
      } else if (place === "between") {
        outgoingClipId = targetClip.id;
        incomingClipId = next?.id ?? null;
      } else {
        // auto: pick the closest junction to the playhead.
        const playhead = state.ui?.playheadTime ?? clip.display.from;
        const distToStart = Math.abs(playhead - clip.display.from);
        const distToEnd = Math.abs(clip.display.to - playhead);
        if (previous && next) {
          if (distToStart < distToEnd) {
            outgoingClipId = previous.id;
            incomingClipId = targetClip.id;
          } else {
            outgoingClipId = targetClip.id;
            incomingClipId = next.id;
          }
        } else if (previous && distToStart < distToEnd) {
          outgoingClipId = previous.id;
          incomingClipId = targetClip.id;
        } else if (next) {
          outgoingClipId = targetClip.id;
          incomingClipId = next.id;
        } else {
          // Last clip on the track: fade-out.
          outgoingClipId = targetClip.id;
          incomingClipId = null;
        }
      }

      if (!outgoingClipId) return;

      // Resolve placement and validate.
      const outgoing = state.clips[outgoingClipId];
      if (!outgoing) {
        toast.error("Cannot apply transition", { description: "Outgoing clip not found." });
        return;
      }

      const incoming = incomingClipId ? state.clips[incomingClipId] : null;
      // The user's chosen placement decides the interval.
      //
      // "Start" is a fade-IN at the head of the selected clip, "End" is a
      // fade-OUT at its tail, and a junction is BETWEEN. The retired code
      // collapsed every single-edge transition to OUT, so an IN was
      // unreachable and the stored placement never matched the control.
      //
      // The model, the engine and the native evaluator all support IN: the
      // window sits inside the clip's own display range and the second side
      // is black (`engine-core.ts::transitionIntervalMs`,
      // `engine/transition-overlap.ts::getEffectiveTransitionSources`,
      // `ner-evaluation/src/transition_eval.rs`).
      const effectivePlacement: TransitionPlacement = incomingClipId
        ? "BETWEEN"
        : place === "start"
          ? "IN"
          : "OUT";

      // Check: both clips must be on the same track for BETWEEN transitions.
      if (effectivePlacement === "BETWEEN" && incoming && outgoing.trackId !== incoming.trackId) {
        toast.error("Cannot apply transition", { description: "Clips must be on the same track." });
        return;
      }

      // PREVIEW_FIX Phase 6 — both sides of a BETWEEN transition must be
      // visual clips. The reducer enforces this too; the panel explains it.
      if (!isVisualTransitionTarget(outgoing as Clip) || (incomingClipId && !isVisualTransitionTarget(incoming as Clip | null))) {
        toast.error("Select a video clip", { description: "Video transitions can only be applied to video or image clips." });
        return;
      }

      // Check: duplicate transition (same pair + same placement).
      const existingTransition = Object.values(state.transitions).find(
        (tr) =>
          tr.outgoingClipId === outgoingClipId &&
          tr.incomingClipId === incomingClipId &&
          tr.placement === effectivePlacement
      );
      if (existingTransition) {
        toast.info("Transition already exists", {
          description: `A ${existingTransition.kind} transition is already applied here.`,
        });
        return;
      }

      // Check: overlapping transition on the same clip pair.
      const durationMs = t.defaultDuration * 1000;
      const alignment = "center";
      const newInterval = transitionIntervalMs(
        effectivePlacement,
        alignment,
        durationMs,
        outgoing as Clip,
        incoming as Clip | undefined,
      );
      const hasOverlappingTransition = Object.values(state.transitions).some((tr) => {
        const sharesClip =
          tr.outgoingClipId === outgoingClipId ||
          tr.incomingClipId === outgoingClipId ||
          (incomingClipId != null &&
            (tr.outgoingClipId === incomingClipId || tr.incomingClipId === incomingClipId));
        if (!sharesClip) return false;
        const otherOutgoing = state.clips[tr.outgoingClipId];
        if (!otherOutgoing) return false;
        const otherIncoming = tr.incomingClipId ? state.clips[tr.incomingClipId] : null;
        const otherInterval = transitionIntervalMs(
          tr.placement,
          tr.alignment,
          tr.durationMs,
          otherOutgoing as Clip,
          otherIncoming as Clip | undefined,
        );
        return newInterval.start < otherInterval.end && otherInterval.start < newInterval.end;
      });
      if (hasOverlappingTransition) {
        toast.error("Cannot apply transition", {
          description: "This overlaps with an existing transition on the same clips.",
        });
        return;
      }

      // Clamp the duration with the CANONICAL function.
      //
      // The panel used to keep its own copy of the BETWEEN formula, which
      // had no `start`/`end` alignment branches (it hard-coded "center"), no
      // `IN` branch, no 0 floor and no 0.5 ms floor. The reducer clamps
      // again on apply, so the two could disagree: the panel accepted a
      // 0.2 ms transition that the reducer then rejected silently.
      const leftHandleMs = computeAvailableOutgoingHandle(outgoing as Clip);
      const rightHandleMs = incoming ? computeAvailableIncomingHandle(incoming as Clip) : 0;
      const clipDisplayDurationMs = (outgoing as Clip).display.to - (outgoing as Clip).display.from;
      const maxDuration = clampTransitionDuration(
        durationMs,
        effectivePlacement,
        alignment,
        leftHandleMs,
        rightHandleMs,
        clipDisplayDurationMs,
      );

      if (maxDuration <= 0) {
        toast.error("Cannot apply transition", {
          description: "This clip has no available handles. Try trimming less or using a shorter transition.",
        });
        return;
      }
      if (maxDuration < MIN_TRANSITION_DURATION_MS) {
        toast.error("Cannot apply transition", {
          description: `A transition must be at least ${MIN_TRANSITION_DURATION_MS} ms long.`,
        });
        return;
      }

      // Build default params from the def (typed, so a color control gets
      // its hex string and a toggle its boolean — not a coerced 0).
      const params = defaultTransitionParams(t);

      const placement = effectivePlacement;

      const applyCommand = applyTransition(
        outgoingClipId,
        incomingClipId,
        t.kind,
        durationMs,
        params,
        { placement }
      );
      // Lock 1: dispatch (engineDispatch facade) already routes the SAME
      // object to the native store, so the native timeline owns it.
      dispatch(applyCommand);

      // Verify the transition was actually stored (reducer may silently reject).
      const newState = engineStore.getState();
      const wasStored = Object.values(newState.transitions).some(
        (tr) =>
          tr.outgoingClipId === outgoingClipId &&
          tr.incomingClipId === incomingClipId &&
          tr.placement === placement
      );

      if (wasStored) {
        const stored = Object.values(newState.transitions).find(
          (tr) =>
            tr.outgoingClipId === outgoingClipId &&
            tr.incomingClipId === incomingClipId &&
            tr.placement === placement
        );
        if (isNativeShell()) {
          pvLog(`transition-stored kind=${t.kind} out=${outgoingClipId} in=${incomingClipId ?? "edge"} placement=${placement} dur=${stored?.durationMs ?? maxDuration}ms`);
        }
        toast.success(`Applied ${t.name}`, {
          description: `${((stored?.durationMs ?? maxDuration) / 1000).toFixed(1)}s ${placement.toLowerCase()} transition`,
        });
      } else {
        const duplicate = Object.values(newState.transitions).some(
          (tr) =>
            tr.outgoingClipId === outgoingClipId &&
            tr.incomingClipId === incomingClipId &&
            tr.placement === placement
        );
        if (duplicate) {
          if (isNativeShell()) {
            pvLog(`transition-rejected kind=${t.kind} out=${outgoingClipId} in=${incomingClipId ?? "edge"} reason=duplicate`);
          }
          toast.error("Transition already exists", {
            description: "A transition is already applied at this cut point.",
          });
        } else {
          if (isNativeShell()) {
            pvWarn(`transition-rejected kind=${t.kind} out=${outgoingClipId} in=${incomingClipId ?? "edge"} reason=reducer-declined (handles/overlap/visual-target?)`);
          }
          toast.error("Cannot apply transition", {
            description: "The reducer did not store this transition. Check clip handles or overlap constraints.",
          });
        }
      }
    },
    [targetClip, place, dispatch]
  );


  const filteredByCategory = useMemo(() => {
    const q = search.toLowerCase();
    return TRANSITION_CATEGORY_ORDER.map((cat) => {
      const transitions = getTransitionsByCategory(cat).filter(
        (t) =>
          (!q ||
            t.name.toLowerCase().includes(q) ||
            t.description.toLowerCase().includes(q)) &&
          // Phase 0.5: only transitions proven Preview == Native (PARITY_VERIFIED)
          // are selectable. Unsupported/approximated kinds are blocked here; the
          // Rust runtime retains UNSUPPORTED_TRANSITION as a defensive gate.
          isParityVerified(t.kind)
      );
      return { cat, transitions };
    }).filter(({ transitions }) => transitions.length > 0);
  }, [search]);

  return (
    <div className="flex flex-col h-full overflow-hidden @container">
      {/* Search â€” Group 2 */}
      <div className="px-2 py-2 border-b border-border/30 shrink-0 panel-expand-group" style={{ ["--peg-delay" as string]: "28ms" }}>
        <div className="relative">
          <Search className="absolute left-2 top-1/2 -translate-y-1/2 w-3 h-3 text-muted-foreground pointer-events-none" />
          <input
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Search transitions..."
            className="w-full h-7 pl-6 pr-2 text-[10px] bg-[#0e0e10] border border-border/50 rounded-md"
          />
        </div>
      </div>

      {/* Place selector â€” Group 2 (same logical group as Search) */}
      <div className="px-2.5 py-1.5 border-b border-border/20 shrink-0 flex items-center gap-1.5 panel-expand-group" style={{ ["--peg-delay" as string]: "38ms" }}>
        <span className="text-[9px] text-muted-foreground shrink-0">Apply at</span>
        {PLACE_OPTIONS.map((opt) => (
          <button
            key={opt.value}
            onClick={() => setPlace(opt.value)}
            title={opt.title}
            className={cn(
              "flex-1 py-1 text-[9px] rounded transition-colors",
              place === opt.value
                ? "bg-primary text-primary-foreground"
                : "bg-transparent hover:bg-muted/50 text-muted-foreground"
            )}
          >
            {opt.label}
          </button>
        ))}
      </div>

      {/* Categories â€” Group 3 (clipped list) */}
      <div className="flex-1 overflow-y-auto no-scrollbar panel-expand-group panel-expand-list" style={{ ["--peg-delay" as string]: "62ms" }}>
        {filteredByCategory.length === 0 ? (
          <div className="flex items-center justify-center h-24 text-[10px] text-muted-foreground px-4 text-center">
            No transitions match &quot;{search}&quot;
          </div>
        ) : (
          filteredByCategory.map(({ cat, transitions }) => (
            <CategorySection
              key={cat}
              label={TRANSITION_CATEGORY_LABELS[cat]}
              count={transitions.length}
              defaultOpen={search.length > 0 || cat === "dissolve"}
            >
              {transitions.map((t) => (
                <TransitionBrowserCard
                  key={t.id}
                  transition={t}
                  onApply={handleApply}
                  disabled={!targetClip}
                />
              ))}
            </CategorySection>
          ))
        )}
      </div>

      {/* Footer â€” Group 4 */}
      <div className="shrink-0 px-3 py-1.5 border-t border-border/30 text-[8px] text-muted-foreground/50 text-center panel-expand-group" style={{ ["--peg-delay" as string]: "88ms" }}>
        Click to apply at clip end
      </div>
    </div>
  );
};

/* â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
 * Transition Tab Content
 * â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€ */

const TransitionTabContent: React.FC = () => {
  const selectedTransition = useEngineSelector(selectSelectedTransition);

  if (selectedTransition) {
    return <TransitionEditView transition={selectedTransition} />;
  }

  return <TransitionBrowser />;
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

let _sidePanelTab = "transition";
const _tabListeners = new Set<() => void>();

function subscribeSidePanelTab(l: () => void): () => void {
  _tabListeners.add(l);
  return () => { _tabListeners.delete(l); };
}

function setSidePanelTab(tab: string) {
  if (tab === _sidePanelTab) return;
  _sidePanelTab = tab;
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
  // reset local useState back to "transition" — hence the module singleton.
  const [tab, setTab] = useSidePanelTab();
  const focus = useKeyframePanelFocus();
  const lastHandledSeq = React.useRef<number>(0);

  React.useEffect(() => {
    if (focus && focus.seq !== lastHandledSeq.current) {
      lastHandledSeq.current = focus.seq;
      setTab("keyframes");
    }
  }, [focus, setTab]);

  return (
    <div className="flex flex-col h-full min-h-0 overflow-hidden @container">
      <Tabs value={tab} onValueChange={setTab} className="flex flex-col h-full gap-0">
        {/* Tab bar — original studio styling (user preference: restored) */}
        <TabsList className="studio-tabbar flex-none h-9 px-2 gap-1 border-b rounded-none shrink-0 w-full panel-expand-group" style={{ ["--peg-delay" as string]: "0ms" }}>
          <TabsTrigger value="transition" className="text-[11px] h-full px-4 rounded-none font-medium">
            Transition
          </TabsTrigger>
          <TabsTrigger value="adopted" className="text-[11px] h-full px-4 rounded-none font-medium">
            Adopted
          </TabsTrigger>
          <TabsTrigger value="keyframes" className="text-[11px] h-full px-4 rounded-none font-medium">
            Keyframes
          </TabsTrigger>
          <TabsTrigger value="curve" className="text-[11px] h-full px-4 rounded-none font-medium">
            Curve
          </TabsTrigger>
        </TabsList>
        <TabsContent value="transition" className="flex-1 overflow-hidden mt-0">
          <TransitionTabContent />
        </TabsContent>
        <TabsContent value="adopted" className="flex-1 overflow-hidden mt-0">
          <AdoptedTransitionBrowser />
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
