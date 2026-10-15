/**
 * color-controls.tsx – Shared color grading UI components
 *
 * Extracted from lumetri-color-panel.tsx for reuse in both
 * the per-clip Lumetri panel and the global Color Workspace.
 *
 * Components: SubSection, ControlRow, ColorWheel, RangeSlider
 */

import React, { useState, useCallback, useEffect, useRef } from "react";
import { Slider } from "@/components/ui/slider";
import { Input } from "@/components/ui/input";
import { Checkbox } from "@/components/ui/checkbox";
import { ChevronDown, ChevronRight, RotateCcw } from "lucide-react";
import { cn } from "@/lib/utils";
import {
	beginEffectDrag,
	endEffectDrag,
	tickEffectDrag,
} from "../../player/effect-drag";

// ───────────────────────────────────────── SubSection ─────────────────────────────────────────

interface SubSectionProps {
  title: string;
  active: boolean;
  onActiveChange: (active: boolean) => void;
  onReset: () => void;
  children: React.ReactNode;
  defaultOpen?: boolean;
}

export const SubSection: React.FC<SubSectionProps> = ({
  title,
  active,
  onActiveChange,
  onReset,
  children,
  defaultOpen = true,
}) => {
  const [open, setOpen] = useState(defaultOpen);

  return (
    <div className={cn("border border-border/30 rounded p-2 my-2", !active && "opacity-50")}>
      <div className="flex items-center gap-2 mb-1">
        <button
          onClick={() => setOpen(!open)}
          className="text-muted-foreground hover:text-white"
        >
          {open ? <ChevronDown className="w-3 h-3" /> : <ChevronRight className="w-3 h-3" />}
        </button>

        <Checkbox
          checked={active}
          onCheckedChange={onActiveChange}
          className="w-3 h-3"
        />

        <span className="text-[9px] font-medium flex-1">{title}</span>

        <button
          onClick={onReset}
          className="text-muted-foreground hover:text-white"
        >
          <RotateCcw className="w-3 h-3" />
        </button>
      </div>

      {open && active && <div>{children}</div>}
    </div>
  );
};

// ───────────────────────────────────────── ControlRow ─────────────────────────────────────────

interface ControlRowProps {
  label: string;
  value: number;
  min?: number;
  max?: number;
  step?: number;
  unit?: string;
  onChange: (value: number) => void;
  onReset?: () => void;
}

export const ControlRow: React.FC<ControlRowProps> = ({
  label,
  value,
  min = -100,
  max = 100,
  step = 1,
  unit = "",
  onChange,
  onReset,
}) => {
  const [localValue, setLocalValue] = useState(value);

  // Continuous slider/input drags here funnel EVERY Lumetri parameter change.
  // Coalescing the parent onChange to one call per animation frame keeps
  // instant local feedback (setLocalValue) while capping the engine dispatch
  // cascade at frame rate instead of input-event rate.
  const onChangeRef = React.useRef(onChange);
  onChangeRef.current = onChange;
  const pendingRef = React.useRef<number | null>(null);
  const latestRef = React.useRef(0);
  const handleChange = useCallback((newValue: number) => {
    setLocalValue(newValue);
    latestRef.current = newValue;
    if (pendingRef.current !== null) return;
    pendingRef.current = requestAnimationFrame(() => {
      pendingRef.current = null;
      onChangeRef.current(latestRef.current);
      // Preview follow for the drag gesture (opened on slider
      // pointer-down below): rev-less tick, newest-wins, never a full
      // render mid-drag.
      tickEffectDrag();
    });
  }, []);

  // Flush a pending change synchronously on unmount so the last drag frame
  // is never dropped when the panel closes mid-drag — and close a gesture
  // the teardown interrupted, so no batch or gesture flag leaks.
  useEffect(() => {
    return () => {
      if (pendingRef.current !== null) {
        cancelAnimationFrame(pendingRef.current);
        onChangeRef.current(latestRef.current);
      }
      endEffectDrag("interrupted control-row gesture");
    };
  }, []);

  useEffect(() => {
    setLocalValue(value);
  }, [value]);

  return (
    <div className="flex items-center gap-2 group">
      <span className="text-[9px] text-muted-foreground w-16 truncate">{label}</span>
      <div className="flex-1">
        <Slider
          value={[localValue]}
          min={min}
          max={max}
          step={step}
          onValueChange={([v]) => handleChange(v)}
          // One drag = one undo entry (batch) + preview follow (ticks) +
          // one full refresh at release (trailing path). See effect-drag.ts.
          onPointerDown={() => beginEffectDrag()}
          onValueCommit={() => endEffectDrag(label)}
          className="h-1"
        />
      </div>
      <Input
        type="number"
        value={Math.round(localValue * 100) / 100}
        min={min}
        max={max}
        step={step}
        onChange={(e) => {
          const v = parseFloat(e.target.value) || 0;
          handleChange(v);
        }}
        className="w-12 h-5 text-[9px] px-1"
      />
      {unit && <span className="text-[8px] text-muted-foreground w-4">{unit}</span>}
      {onReset && (
        <button
          onClick={onReset}
          className="opacity-0 group-hover:opacity-100 text-muted-foreground hover:text-white"
        >
          <RotateCcw className="w-2.5 h-2.5" />
        </button>
      )}
    </div>
  );
};

// --- ColorWheel ------------------------------------------------------------

interface ColorWheelProps {
  value: { r: number; g: number; b: number };
  onChange: (color: { r: number; g: number; b: number }) => void;
  size?: number;
  position?: { x: number; y: number };
  onPositionChange?: (position: { x: number; y: number }) => void;
  outerRing?: boolean;
  /** Rotate the outer ring's conic gradient by this many degrees (clockwise). */
  ringRotation?: number;
}

// Canonical wheel-to-chroma conversion
function wheelPositionToBias(x: number, y: number): { r: number; g: number; b: number } {
  const dist = Math.sqrt(x * x + y * y);
  if (dist < 0.05) return { r: 0, g: 0, b: 0 };

  let nx = x;
  let ny = y;
  if (dist > 1) { nx /= dist; ny /= dist; }

  let bias = [nx, -ny, ny];
  const luma = 0.2126 * bias[0] + 0.7152 * bias[1] + 0.0722 * bias[2];
  bias[0] -= luma;
  bias[1] -= luma;
  bias[2] -= luma;

  const strength = Math.pow(dist, 1.8) * 50;
  bias = bias.map(v => v * strength);

  return {
    r: Math.max(-100, Math.min(100, Math.round(bias[0]))),
    g: Math.max(-100, Math.min(100, Math.round(bias[1]))),
    b: Math.max(-100, Math.min(100, Math.round(bias[2])))
  };
}

function biasToWheelPosition(r: number, g: number, b: number): { x: number; y: number } {
  const x = r / 100;
  const y = -b / 100;
  return { x: Math.max(-1, Math.min(1, x)), y: Math.max(-1, Math.min(1, y)) };
}

export const ColorWheel: React.FC<ColorWheelProps> = ({ value, onChange, size = 80, position, onPositionChange, outerRing = false, ringRotation = 0 }) => {
  const wheelRef = useRef<HTMLDivElement>(null);
  const [isDragging, setIsDragging] = useState(false);
  const isDraggingRef = useRef(false);
  const initialFromValue = position ?? biasToWheelPosition(value.r, value.g, value.b);
  const [localPosition, setLocalPosition] = useState<{ x: number; y: number }>(initialFromValue);
  const dragStateRef = useRef<{
    rect: DOMRect | null;
    pointerId: number | null;
  }>({ rect: null, pointerId: null });

  const clampToCircle = (x: number, y: number): { x: number; y: number } => {
    const dist = Math.sqrt(x * x + y * y);
    if (dist > 0.85) return { x: (x / dist) * 0.85, y: (y / dist) * 0.85 };
    return { x, y };
  };

  const updateColor = (clientX: number, clientY: number) => {
    const rect = dragStateRef.current.rect ?? wheelRef.current?.getBoundingClientRect();
    if (!rect) return;
    let x = ((clientX - rect.left) / rect.width - 0.5) * 2;
    let y = ((clientY - rect.top) / rect.height - 0.5) * 2;
    const clampedPos = clampToCircle(x, y);
    setLocalPosition(clampedPos);
    if (onPositionChange) onPositionChange(clampedPos);
    const rgb = wheelPositionToBias(x, y);
    onChange(rgb);
  };

  const handlePointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    e.preventDefault();
    e.stopPropagation();
    const rect = wheelRef.current?.getBoundingClientRect() ?? null;
    dragStateRef.current.rect = rect;
    dragStateRef.current.pointerId = e.pointerId;
    if (wheelRef.current) {
      try {
        wheelRef.current.setPointerCapture(e.pointerId);
      } catch {
        // capture may not be available in some test environments
      }
    }
    isDraggingRef.current = true;
    setIsDragging(true);
    beginEffectDrag();
    updateColor(e.clientX, e.clientY);
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!isDraggingRef.current) return;
    e.preventDefault();
    updateColor(e.clientX, e.clientY);
    tickEffectDrag();
  };

  const handlePointerUp = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!isDraggingRef.current) return;
    if (wheelRef.current && dragStateRef.current.pointerId !== null) {
      try {
        wheelRef.current.releasePointerCapture(dragStateRef.current.pointerId);
      } catch {
        // ignore
      }
    }
    dragStateRef.current.rect = null;
    dragStateRef.current.pointerId = null;
    isDraggingRef.current = false;
    setIsDragging(false);
    endEffectDrag("color wheel");
  };

  const handleDoubleClick = (e: React.MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    const zeroPosition = { x: 0, y: 0 };
    setLocalPosition(zeroPosition);
    if (onPositionChange) onPositionChange(zeroPosition);
    onChange({ r: 0, g: 0, b: 0 });
    endEffectDrag("color wheel reset");
    dragStateRef.current.rect = null;
    dragStateRef.current.pointerId = null;
    isDraggingRef.current = false;
    setIsDragging(false);
  };

  // Keep localPosition in sync when the parent updates the controlled
  // value/position prop (e.g. reset button, undo, or external change).
  useEffect(() => {
    if (isDraggingRef.current) return;
    const next = position ?? biasToWheelPosition(value.r, value.g, value.b);
    setLocalPosition((prev) => (prev.x === next.x && prev.y === next.y ? prev : next));
  }, [position, value.r, value.g, value.b]);

  // Global safety net: if pointer capture is lost (e.g. another widget
  // takes focus, or the browser cancels capture), make sure the drag ends
  // cleanly so the indicator does not get stuck to the cursor — and the
  // gesture (batch + flag) does not leak with it. Also runs on unmount.
  useEffect(() => {
    if (!isDragging) return;
    const handlePointerCancel = () => {
      dragStateRef.current.rect = null;
      dragStateRef.current.pointerId = null;
      setIsDragging(false);
      endEffectDrag("color wheel interrupted");
    };
    window.addEventListener("pointercancel", handlePointerCancel);
    return () => {
      window.removeEventListener("pointercancel", handlePointerCancel);
      if (isDraggingRef.current) {
        isDraggingRef.current = false;
        endEffectDrag("color wheel unmounted mid-drag");
      }
    };
  }, [isDragging]);

  const displayPos = clampToCircle(localPosition.x, localPosition.y);

  // Math alignment: right = red, up = green, left = cyan, down = blue.
  // The conic below uses these axis labels so the visual cue matches the
  // bias the math actually applies.
  const ringSize = size;
  const progress = Math.min(1, Math.sqrt(displayPos.x * displayPos.x + displayPos.y * displayPos.y));
  const dotColor = `rgb(${128 + value.r}, ${128 + value.g}, ${128 + value.b})`;

  const wheelBaseStyle: React.CSSProperties = {
    width: ringSize,
    height: ringSize,
    borderRadius: "50%",
    cursor: isDragging ? "grabbing" : "pointer",
    position: "relative",
    touchAction: "none",
    userSelect: "none",
    backgroundColor: "#0a0a0c",
    backgroundImage: [
      "radial-gradient(circle at 50% 50%, #06070a 0%, #0a0a0c 45%, #0a0a0c 70%, #14141a 100%)",
      "conic-gradient(from 90deg at 50% 50%, rgb(255,0,0) 0deg, rgb(255,0,255) 45deg, rgb(0,0,255) 90deg, rgb(0,128,255) 135deg, rgb(0,255,255) 180deg, rgb(0,255,128) 225deg, rgb(0,255,0) 270deg, rgb(128,255,0) 315deg, rgb(255,0,0) 360deg)",
    ].join(", "),
    backgroundBlendMode: "normal, normal",
    boxShadow:
      "inset 0 1px 1px rgba(255,255,255,0.08), inset 0 -1px 2px rgba(0,0,0,0.7), 0 0 0 1px rgba(0,0,0,0.55), 0 2px 4px rgba(0,0,0,0.5)",
    transition: "transform 180ms cubic-bezier(0.2, 0.8, 0.2, 1), box-shadow 180ms ease",
    transform: !isDragging ? "scale(1)" : "scale(1.0)",
  };

  // Outer hue ring (linked to wheel colors and current indicator position)
  const outerRingGap = 6;
  const outerRingWidth = 4;
  const outerSize = outerRing ? ringSize + (outerRingGap + outerRingWidth) * 2 : ringSize;
  const outerRingRadius = outerSize / 2 - outerRingWidth / 2;
  // Indicator angle on the ring: 0deg = top, increases clockwise. The
  // wheel math already places the indicator on the conic-aligned axes,
  // so we mirror that here for the marker tick.
  const ringAngle = (Math.atan2(displayPos.y, displayPos.x) * 180) / Math.PI + 90;
  const outerRingContainerStyle: React.CSSProperties = {
    position: "relative",
    width: outerSize,
    height: outerSize,
    display: "inline-block",
  };
  const innerWheelWrapStyle: React.CSSProperties = {
    position: "absolute",
    left: outerRing ? (outerSize - ringSize) / 2 : 0,
    top: outerRing ? (outerSize - ringSize) / 2 : 0,
  };
  const ringTrackStyle: React.CSSProperties = {
    position: "absolute",
    inset: 0,
    pointerEvents: "none",
  };

  const crosshairStyle: React.CSSProperties = {
    position: "absolute",
    inset: 0,
    borderRadius: "50%",
    pointerEvents: "none",
    backgroundImage:
      "linear-gradient(to right, transparent 49.6%, rgba(255,255,255,0.10) 49.6%, rgba(255,255,255,0.10) 50.4%, transparent 50.4%), linear-gradient(to bottom, transparent 49.6%, rgba(255,255,255,0.10) 49.6%, rgba(255,255,255,0.10) 50.4%, transparent 50.4%)",
    mixBlendMode: "screen",
  };

  const hubStyle: React.CSSProperties = {
    position: "absolute",
    left: "50%",
    top: "50%",
    width: 5,
    height: 5,
    borderRadius: "50%",
    background: "rgba(255,255,255,0.10)",
    boxShadow: "0 0 0 1px rgba(0,0,0,0.6)",
    transform: "translate(-50%, -50%)",
    pointerEvents: "none",
  };

  const indicatorGlowStyle: React.CSSProperties = {
    position: "absolute",
    left: `${50 + displayPos.x * 45}%`,
    top: `${50 + displayPos.y * 45}%`,
    width: 22,
    height: 22,
    borderRadius: "50%",
    background:
      "radial-gradient(circle, rgba(255,255,255,0.22) 0%, rgba(255,255,255,0) 65%)",
    transform: "translate(-50%, -50%)",
    pointerEvents: "none",
    zIndex: 9,
    transition: isDragging ? "none" : "left 90ms ease, top 90ms ease",
  };

  const indicatorDotStyle: React.CSSProperties = {
    position: "absolute",
    left: `${50 + displayPos.x * 45}%`,
    top: `${50 + displayPos.y * 45}%`,
    width: 10,
    height: 10,
    borderRadius: "50%",
    backgroundColor: dotColor,
    boxShadow:
      "inset 0 1px 1px rgba(255,255,255,0.35), inset 0 -1px 1px rgba(0,0,0,0.35), 0 0 0 1px rgba(0,0,0,0.5), 0 1px 2px rgba(0,0,0,0.6)",
    transform: "translate(-50%, -50%)",
    pointerEvents: "none",
    zIndex: 10,
    transition: isDragging ? "none" : "left 90ms ease, top 90ms ease",
  };

  const wheelFace = (
    <div
      ref={wheelRef}
      className="relative focus:outline-none focus-visible:ring-2 focus-visible:ring-ring/60"
      style={wheelBaseStyle}
      role="slider"
      tabIndex={0}
      aria-label="Color wheel"
      aria-valuetext={`R ${value.r}, G ${value.g}, B ${value.b}`}
      onPointerDown={handlePointerDown}
      onPointerMove={handlePointerMove}
      onPointerUp={handlePointerUp}
      onPointerCancel={handlePointerUp}
      onDoubleClick={handleDoubleClick}
    >
      <div style={crosshairStyle} />
      <div style={hubStyle} />
      <svg
        width={ringSize}
        height={ringSize}
        viewBox={`0 0 ${ringSize} ${ringSize}`}
        style={{
          position: "absolute",
          inset: 0,
          transform: "rotate(-90deg)",
          pointerEvents: "none",
          overflow: "visible",
        }}
      >
        <circle
          cx={ringSize / 2}
          cy={ringSize / 2}
          r={ringSize / 2 - 1.5}
          fill="none"
          stroke="rgba(255,255,255,0.06)"
          strokeWidth={1}
        />
        <circle
          cx={ringSize / 2}
          cy={ringSize / 2}
          r={ringSize / 2 - 1.5}
          fill="none"
          stroke={dotColor}
          strokeWidth={2}
          strokeLinecap="round"
          strokeDasharray={`${progress * 2 * Math.PI * (ringSize / 2 - 1.5)} ${2 * Math.PI * (ringSize / 2 - 1.5)}`}
          style={{ transition: isDragging ? "none" : "stroke-dasharray 120ms ease, stroke 120ms ease" }}
        />
      </svg>
      <div style={indicatorGlowStyle} />
      <div style={indicatorDotStyle} />
    </div>
  );

  if (!outerRing) return wheelFace;

  // Outer ring uses conic-gradient to match the inner wheel's color directions.
  // from 90deg puts 0� gradient at the RIGHT (CSS 90�).
  // Cardinal directions: RIGHT=Red(0�), BOTTOM=Blue(90�), LEFT=Cyan(180�), TOP=Green(270�)
  const ringStartAngle = 90 + ringRotation;
  const outerRingConicStyle: React.CSSProperties = {
    position: "absolute",
    inset: 0,
    borderRadius: "50%",
    background: `conic-gradient(from ${ringStartAngle}deg at 50% 50%, rgb(255,0,0) 0deg, rgb(255,0,255) 45deg, rgb(0,0,255) 90deg, rgb(0,128,255) 135deg, rgb(0,255,255) 180deg, rgb(0,255,128) 225deg, rgb(0,255,0) 270deg, rgb(128,255,0) 315deg, rgb(255,0,0) 360deg)`,
    pointerEvents: "none",
  };
  // Inner mask to create the ring shape (hides the center)
  const outerRingMaskStyle: React.CSSProperties = {
    position: "absolute",
    left: (outerRingGap + outerRingWidth) / 2,
    top: (outerRingGap + outerRingWidth) / 2,
    right: (outerRingGap + outerRingWidth) / 2,
    bottom: (outerRingGap + outerRingWidth) / 2,
    borderRadius: "50%",
    background: "#0a0a0c",
    pointerEvents: "none",
  };
  return (
    <div style={outerRingContainerStyle}>
      <div style={outerRingConicStyle} />
      <div style={outerRingMaskStyle} />
      <div style={innerWheelWrapStyle}>{wheelFace}</div>
    </div>
  );
};

// ───────────────────────────────────────── RangeSlider ─────────────────────────────────────────

/**
 * RangeSlider � a two-handle range bar with optional color gradient.
 *
 * `gradient`:
 *   - "hue"        : full 0..360 hue rainbow (for the H bar)
 *   - "saturation" : grayscale -> fully saturated target color (for the S bar)
 *   - "luma"       : black -> white (for the L bar)
 *   - undefined    : flat muted background (legacy callers)
 *
 * The selected range (between valueMin and valueMax) is highlighted with
 * a translucent white overlay so the user can see which portion of the
 * spectrum is currently included in the key.
 *
 * The track underneath the input is the gradient; the inputs are
 * transparent and capture pointer events across the whole bar so the
 * two handles can be dragged with the same hit area used by Premiere.
 */
interface RangeSliderProps {
  label: string;
  min: number;
  max: number;
  valueMin: number;
  valueMax: number;
  onChange: (min: number, max: number) => void;
  gradient?: "hue" | "saturation" | "luma";
  /** Optional: when gradient === "saturation", anchor the gradient
   *  to this hue (0-360). Defaults to 0 (red). */
  saturationHue?: number;
  /** Optional: when true, swap which handle moves on which input so
   *  dragging near the left edge moves the min handle. */
  invertHandles?: boolean;
  /** Optional: when set, double-clicking the track fires this with no
   *  argument, letting the host reset the bar to its defaults. */
  onDoubleClickReset?: () => void;
}

function buildGradient(kind: "hue" | "saturation" | "luma", hueAnchor = 0): string {
  if (kind === "hue") {
    // Standard 0-360 hue rainbow. Spaced to read like a color wheel.
    return "linear-gradient(to right," +
      "hsl(0, 100%, 50%)," +
      "hsl(60, 100%, 50%)," +
      "hsl(120, 100%, 50%)," +
      "hsl(180, 100%, 50%)," +
      "hsl(240, 100%, 50%)," +
      "hsl(300, 100%, 50%)," +
      "hsl(360, 100%, 50%)" +
      ")";
  }
  if (kind === "saturation") {
    // Gray on the left, fully saturated target hue on the right.
    const target = `hsl(${hueAnchor}, 100%, 50%)`;
    return `linear-gradient(to right, hsl(0, 0%, 50%), ${target})`;
  }
  if (kind === "luma") {
    // Black to white.
    return "linear-gradient(to right, hsl(0, 0%, 0%), hsl(0, 0%, 100%))";
  }
  return "transparent";
}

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
interface AmountSliderProps {
  value: number;
  min?: number;
  max?: number;
  onChange: (value: number) => void;
  ariaLabel?: string;
  vertical?: boolean;
}
export const AmountSlider: React.FC<AmountSliderProps> = ({
  value,
  min = -100,
  max = 100,
  onChange,
  ariaLabel = "Amount",
  vertical = false,
}) => {
  const trackRef = useRef<HTMLDivElement>(null);
  const [isDragging, setIsDragging] = useState(false);
  const isDraggingRef = useRef(false);
  const dragStartYRef = useRef(0);
  const dragStartValueRef = useRef(0);
  const [localValue, setLocalValue] = useState(value);
  const range = max - min;
  const clamp = (v: number) => Math.max(min, Math.min(max, v));

  // Sync local value from parent when not dragging
  useEffect(() => {
    if (!isDraggingRef.current) {
      setLocalValue(value);
    }
  }, [value]);

  // Unmount mid-drag must not leak the gesture (batch + flag).
  useEffect(() => {
    return () => {
      if (isDraggingRef.current) {
        isDraggingRef.current = false;
        endEffectDrag("amount slider unmounted mid-drag");
      }
    };
  }, []);

  const displayValue = isDragging ? localValue : value;
  const pct = range === 0 ? 0 : ((clamp(displayValue) - min) / range) * 100;
  const zeroPct = range === 0 ? 50 : ((0 - min) / range) * 100;
  const isPositive = displayValue > 0;
  const isNegative = displayValue < 0;

  const valueFromClient = (clientX: number, clientY: number): number => {
    const el = trackRef.current;
    if (!el) return displayValue;
    const rect = el.getBoundingClientRect();
    let ratio: number;
    if (vertical) {
      ratio = 1 - (clientY - rect.top) / rect.height;
    } else {
      ratio = (clientX - rect.left) / rect.width;
    }
    const raw = min + ratio * range;
    return clamp(Math.round(raw));
  };

  const handlePointerDown = (e: React.PointerEvent) => {
    e.preventDefault();
    e.stopPropagation();
    isDraggingRef.current = true;
    setIsDragging(true);
    beginEffectDrag();
    dragStartYRef.current = e.clientY;
    dragStartValueRef.current = displayValue;
    trackRef.current?.setPointerCapture(e.pointerId);
    const next = valueFromClient(e.clientX, e.clientY);
    setLocalValue(next);
    onChange(next);
  };
  const handlePointerMove = (e: React.PointerEvent) => {
    if (!isDraggingRef.current) return;
    const next = valueFromClient(e.clientX, e.clientY);
    setLocalValue(next);
    onChange(next);
    tickEffectDrag();
  };
  const handlePointerUp = (e: React.PointerEvent) => {
    if (!isDraggingRef.current) return;
    isDraggingRef.current = false;
    setIsDragging(false);
    endEffectDrag("amount slider");
    trackRef.current?.releasePointerCapture(e.pointerId);
  };
  const handleDoubleClick = () => {
    // Discrete reset: own undo entry, never inside a drag batch.
    endEffectDrag("amount reset");
    setLocalValue(0);
    onChange(0);
  };
  const handleKeyDown = (e: React.KeyboardEvent) => {
    const step = e.shiftKey ? 10 : 1;
    let next = displayValue;
    if (vertical) {
      switch (e.key) {
        case "ArrowUp":
        case "ArrowRight":
          next = displayValue + step;
          break;
        case "ArrowDown":
        case "ArrowLeft":
          next = displayValue - step;
          break;
        default:
          return;
      }
    } else {
      switch (e.key) {
        case "ArrowLeft":
        case "ArrowDown":
          next = displayValue - step;
          break;
        case "ArrowRight":
        case "ArrowUp":
          next = displayValue + step;
          break;
        case "Home":
          next = min;
          break;
        case "End":
          next = max;
          break;
        case "Escape":
        case "0":
          next = 0;
          break;
        default:
          return;
      }
    }
    e.preventDefault();
    const clamped = clamp(next);
    setLocalValue(clamped);
    onChange(clamped);
    // Keyboard nudge: discrete undo entry (no batch), but still follow the
    // value with a throttled preview tick.
    tickEffectDrag();
  };

  if (vertical) {
    const trackStyle: React.CSSProperties = {
      position: "relative",
      width: 20,
      height: "100%",
      borderRadius: 999,
      cursor: isDragging ? "grabbing" : "pointer",
      touchAction: "none",
    };
    const railStyle: React.CSSProperties = {
      position: "absolute",
      left: "50%",
      top: 0,
      bottom: 0,
      width: 6,
      marginLeft: -3,
      borderRadius: 999,
      background: "linear-gradient(to right, rgba(255,255,255,0.04), rgba(0,0,0,0.35))",
      boxShadow: "inset 0 1px 1px rgba(0,0,0,0.5), inset -1px 0 0 rgba(255,255,255,0.03), 0 0 0 1px rgba(0,0,0,0.4)",
      pointerEvents: "none",
    };
    const detentStyle: React.CSSProperties = {
      position: "absolute",
      top: `${zeroPct}%`,
      left: "50%",
      width: 10,
      marginLeft: -5,
      height: 1,
      background: "rgba(255,255,255,0.18)",
      transform: "translateY(-0.5px)",
      pointerEvents: "none",
    };
    const fillStyle: React.CSSProperties = isPositive
      ? {
          position: "absolute",
          left: "50%",
          marginLeft: -2,
          width: 4,
          bottom: `${zeroPct}%`,
          height: `${pct - zeroPct}%`,
          borderRadius: 999,
          background: "linear-gradient(to top, rgba(255,255,255,0.06), rgba(251,191,36,0.85))",
          boxShadow: "0 0 6px rgba(251,191,36,0.35)",
          pointerEvents: "none",
        }
      : isNegative
      ? {
          position: "absolute",
          left: "50%",
          marginLeft: -2,
          width: 4,
          top: `${pct}%`,
          height: `${zeroPct - pct}%`,
          borderRadius: 999,
          background: "linear-gradient(to top, rgba(56,189,248,0.85), rgba(255,255,255,0.06))",
          boxShadow: "0 0 6px rgba(56,189,248,0.35)",
          pointerEvents: "none",
        }
      : { display: "none" };
    const thumbStyle: React.CSSProperties = {
      position: "absolute",
      top: `${pct}%`,
      left: "50%",
      width: 10,
      height: 10,
      borderRadius: "50%",
      background: "#f5f5f5",
      boxShadow: "0 0 0 1px rgba(0,0,0,0.55), 0 1px 2px rgba(0,0,0,0.6), inset 0 1px 0 rgba(255,255,255,0.7)",
      transform: "translate(-50%, -50%)",
      pointerEvents: "none",
      transition: isDragging ? "none" : "top 80ms ease",
    };
    return (
      <div
        ref={trackRef}
        className="focus:outline-none focus-visible:ring-1 focus-visible:ring-ring/60 rounded-full"
        style={trackStyle}
        role="slider"
        tabIndex={0}
        aria-label={ariaLabel}
        aria-valuemin={min}
        aria-valuemax={max}
        aria-valuenow={displayValue}
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerUp}
        onPointerCancel={handlePointerUp}
        onDoubleClick={handleDoubleClick}
        onKeyDown={handleKeyDown}
      >
        <div style={railStyle} />
        <div style={detentStyle} />
        <div style={fillStyle} />
        <div style={thumbStyle} />
      </div>
    );
  }

  // Horizontal (default)
  const trackStyle: React.CSSProperties = {
    position: "relative",
    width: "100%",
    height: 14,
    borderRadius: 999,
    background:
      "linear-gradient(to bottom, rgba(255,255,255,0.04), rgba(0,0,0,0.35))",
    boxShadow:
      "inset 0 1px 1px rgba(0,0,0,0.5), inset 0 -1px 0 rgba(255,255,255,0.03), 0 0 0 1px rgba(0,0,0,0.4)",
    cursor: isDragging ? "grabbing" : "pointer",
    touchAction: "none",
  };
  const detentStyle: React.CSSProperties = {
    position: "absolute",
    left: `${zeroPct}%`,
    top: 2,
    bottom: 2,
    width: 1,
    background: "rgba(255,255,255,0.18)",
    transform: "translateX(-0.5px)",
    pointerEvents: "none",
  };
  const fillStyle: React.CSSProperties = isPositive
    ? {
        position: "absolute",
        top: 3,
        bottom: 3,
        left: `${zeroPct}%`,
        width: `${pct - zeroPct}%`,
        borderRadius: 999,
        background:
          "linear-gradient(to right, rgba(255,255,255,0.06), rgba(251,191,36,0.85))",
        boxShadow: "0 0 6px rgba(251,191,36,0.35)",
        pointerEvents: "none",
      }
    : isNegative
    ? {
        position: "absolute",
        top: 3,
        bottom: 3,
        left: `${pct}%`,
        width: `${zeroPct - pct}%`,
        borderRadius: 999,
        background:
          "linear-gradient(to right, rgba(56,189,248,0.85), rgba(255,255,255,0.06))",
        boxShadow: "0 0 6px rgba(56,189,248,0.35)",
        pointerEvents: "none",
      }
    : { display: "none" };
  const thumbStyle: React.CSSProperties = {
    position: "absolute",
    left: `${pct}%`,
    top: "50%",
    width: 10,
    height: 10,
    borderRadius: "50%",
    background: "#f5f5f5",
    boxShadow:
      "0 0 0 1px rgba(0,0,0,0.55), 0 1px 2px rgba(0,0,0,0.6), inset 0 1px 0 rgba(255,255,255,0.7)",
    transform: "translate(-50%, -50%)",
    pointerEvents: "none",
    transition: isDragging ? "none" : "left 80ms ease",
  };
  return (
    <div
      ref={trackRef}
      className="relative focus:outline-none focus-visible:ring-1 focus-visible:ring-ring/60 rounded-full"
      style={trackStyle}
      role="slider"
      tabIndex={0}
      aria-label={ariaLabel}
      aria-valuemin={min}
      aria-valuemax={max}
      aria-valuenow={displayValue}
      onPointerDown={handlePointerDown}
      onPointerMove={handlePointerMove}
      onPointerUp={handlePointerUp}
      onPointerCancel={handlePointerUp}
      onDoubleClick={handleDoubleClick}
      onKeyDown={handleKeyDown}
    >
      <div style={detentStyle} />
      <div style={fillStyle} />
      <div style={thumbStyle} />
    </div>
  );
};
