// Part 3 of the split module (mechanical; logic unchanged).
import type { RangeSliderProps } from "./part_02";
import { buildGradient } from "./part_02";
import React, { useState, useCallback, useEffect, useRef } from "react";
import {
	beginEffectDrag,
	endEffectDrag,
	tickEffectDrag,
} from "../../../player/effect-drag";


export const RangeSlider: React.FC<RangeSliderProps> = ({
  label,
  min,
  max,
  valueMin,
  valueMax,
  onChange,
  gradient,
  saturationHue = 0,
  invertHandles = false,
  onDoubleClickReset,
}) => {
  // Two-handle range bar with optional color gradient. The handles are
  // custom DOM nodes (no native range inputs) and we drive dragging via
  // pointer events on the track + handles. The handle closest to the
  // pointer position is the one that gets dragged, so the user can
  // freely move both ends without one of them blocking clicks.
  const trackRef = React.useRef<HTMLDivElement | null>(null);
  const [activeHandle, setActiveHandle] = React.useState<"min" | "max" | null>(null);
  const isDraggingRef = React.useRef(false);
  React.useEffect(() => {
    return () => {
      isDraggingRef.current = false;
      // Unmount mid-drag must not leak the gesture (batch + flag).
      endEffectDrag("range slider unmounted mid-drag");
    };
  }, []);

  // Clamp to a safe internal range so the highlight never overflows.
  const lo = Math.max(min, Math.min(valueMin, valueMax));
  const hi = Math.min(max, Math.max(valueMin, valueMax));
  const range = max - min;
  const loPct = range > 0 ? ((lo - min) / range) * 100 : 0;
  const hiPct = range > 0 ? ((hi - min) / range) * 100 : 100;

  const trackStyle: React.CSSProperties = gradient
    ? {
        background: buildGradient(gradient, saturationHue),
        boxShadow: "inset 0 0 0 1px rgba(0,0,0,0.25)",
      }
    : { background: "rgba(255,255,255,0.06)" };

  // Convert a clientX to a value in the bar range, snapping to integer
  // for clean H/S/L numbers.
  const clientXToValue = React.useCallback(
    (clientX: number): number | null => {
      const el = trackRef.current;
      if (!el) return null;
      const rect = el.getBoundingClientRect();
      if (rect.width <= 0) return null;
      const ratio = Math.max(0, Math.min(1, (clientX - rect.left) / rect.width));
      const raw = min + ratio * (max - min);
      return Math.round(raw);
    },
    [min, max],
  );

  // Pick the handle closest to the current click position. If both
  // handles are within ~6px we use the click side (left/right of
  // midpoint) to disambiguate, so both handles stay grabbable in the
  // middle without one snapping onto the other.
  const pickHandle = React.useCallback(
    (clientX: number): "min" | "max" => {
      const el = trackRef.current;
      if (!el) return "min";
      const rect = el.getBoundingClientRect();
      const x = clientX - rect.left;
      const midX = rect.width / 2;
      const loX = (loPct / 100) * rect.width;
      const hiX = (hiPct / 100) * rect.width;
      const dLo = Math.abs(x - loX);
      const dHi = Math.abs(x - hiX);
      if (Math.abs(dLo - dHi) < 6) {
        return x < midX ? "min" : "max";
      }
      return dLo <= dHi ? "min" : "max";
    },
    [loPct, hiPct],
  );

  // Drag a handle. Clamp so the user can never cross the other handle
  // (otherwise the slider would silently flip and the highlight would
  // visually jump).
  const updateFromClientX = React.useCallback(
    (clientX: number) => {
      const v = clientXToValue(clientX);
      if (v === null) return;
      if (activeHandle === "min") {
        const clamped = Math.min(v, hi);
        onChange(clamped, hi);
      } else if (activeHandle === "max") {
        const clamped = Math.max(v, lo);
        onChange(lo, clamped);
      }
    },
    [clientXToValue, activeHandle, lo, hi, onChange],
  );

  const onPointerDown = React.useCallback(
    (e: React.PointerEvent<HTMLDivElement>) => {
      if (e.button !== 0) return;
      e.preventDefault();
      const handle = pickHandle(e.clientX);
      setActiveHandle(handle);
      isDraggingRef.current = true;
      try {
        (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
      } catch {
        // ignore: capture may not be available in some test envs
      }
      updateFromClientX(e.clientX);
      beginEffectDrag();
    },
    [pickHandle, updateFromClientX],
  );

  const onPointerMove = React.useCallback(
    (e: React.PointerEvent<HTMLDivElement>) => {
      if (!isDraggingRef.current || !activeHandle) return;
      updateFromClientX(e.clientX);
      tickEffectDrag();
    },
    [activeHandle, updateFromClientX],
  );

  const stopDrag = React.useCallback(
    (e: React.PointerEvent<HTMLDivElement>) => {
      if (!isDraggingRef.current) return;
      isDraggingRef.current = false;
      setActiveHandle(null);
      endEffectDrag("range slider");
      try {
        (e.currentTarget as HTMLElement).releasePointerCapture(e.pointerId);
      } catch {
        // ignore: capture may already be released
      }
    },
    [],
  );

  // Double-clicking the track resets the bar to its full range. This
  // matches Premiere/Resolve and is the workflow the user described
  // in the original transcript ("if you want to reset then you can
  // just double click here it will reset").
  const onDoubleClick = React.useCallback(
    (_e: React.MouseEvent<HTMLDivElement>) => {
      // A reset is a discrete action with its own undo entry: close any
      // gesture first so it never joins a drag batch.
      endEffectDrag("range reset");
      if (onDoubleClickReset) onDoubleClickReset();
    },
    [onDoubleClickReset],
  );

  const handleWidth = 6;
  const handleHeight = 16;
  const handleTop = -2;

  return (
    <div className="space-y-1 select-none">
      <div className="flex items-center justify-between">
        <span className="text-[8px] text-muted-foreground">{label}</span>
        <span className="text-[8px] text-muted-foreground font-mono">
          {Math.round(valueMin)} - {Math.round(valueMax)}
        </span>
      </div>
      <div
        ref={trackRef}
        className="relative rounded overflow-hidden touch-none"
        style={{ ...trackStyle, height: 12, cursor: "ew-resize" }}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={stopDrag}
        onPointerCancel={stopDrag}
        onDoubleClick={onDoubleClick}
        role="slider"
        aria-label={`${label} range`}
        aria-valuemin={min}
        aria-valuemax={max}
        aria-valuenow={valueMin}
        tabIndex={0}
        onKeyDown={(e) => {
          // Keyboard nudge: arrows move both handles together, Shift
          // moves just the nearest one. This keeps the bar fully
          // keyboard-accessible.
          const step = e.shiftKey ? 1 : Math.max(1, Math.round((max - min) / 50));
          if (e.key === "ArrowLeft" || e.key === "ArrowDown") {
            e.preventDefault();
            onChange(Math.max(min, valueMin - step), Math.max(min, valueMax - step));
            tickEffectDrag();
          } else if (e.key === "ArrowRight" || e.key === "ArrowUp") {
            e.preventDefault();
            onChange(Math.min(max, valueMin + step), Math.min(max, valueMax + step));
            tickEffectDrag();
          }
        }}
      >
        {/* Selected range highlight. Sits ABOVE the gradient track. */}
        <div
          className="absolute top-0 bottom-0 pointer-events-none"
          style={{
            left: `${loPct}%`,
            width: `${Math.max(0, hiPct - loPct)}%`,
            background: "rgba(255,255,255,0.22)",
            boxShadow: "inset 0 0 0 1px rgba(255,255,255,0.55)",
          }}
        />
        {/* Min handle. Tints amber while being dragged. */}
        <div
          className="absolute rounded-sm"
          style={{
            left: `calc(${loPct}% - ${handleWidth / 2}px)`,
            top: handleTop,
            width: handleWidth,
            height: handleHeight,
            background: activeHandle === "min" ? "#fbbf24" : "white",
            boxShadow: "0 0 0 1px black, 0 0 0 2px rgba(0,0,0,0.4)",
            cursor: "ew-resize",
          }}
          aria-hidden
        />
        {/* Max handle. Tints amber while being dragged. */}
        <div
          className="absolute rounded-sm"
          style={{
            left: `calc(${hiPct}% - ${handleWidth / 2}px)`,
            top: handleTop,
            width: handleWidth,
            height: handleHeight,
            background: activeHandle === "max" ? "#fbbf24" : "white",
            boxShadow: "0 0 0 1px black, 0 0 0 2px rgba(0,0,0,0.4)",
            cursor: "ew-resize",
          }}
          aria-hidden
        />
      </div>
    </div>
  );
};

// ─── AmountSlider ────────────────────────────────────────────────────────────
// Bipolar slider for the color-wheel Amount control. No numeric input, no reset
// button — just a clean track with a center detent at 0. Pointer drag, keyboard
// arrows (1 step), Shift+arrow (10 steps), double-click → 0.
export interface AmountSliderProps {
  value: number;
  min?: number;
  max?: number;
  onChange: (value: number) => void;
  ariaLabel?: string;
  vertical?: boolean;
}
