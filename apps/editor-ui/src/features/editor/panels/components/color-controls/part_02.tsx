// Part 2 of the split module (mechanical; logic unchanged).
import type { ColorWheelProps } from "./part_01";
import { biasToWheelPosition, wheelPositionToBias } from "./part_01";
import React, { useState, useCallback, useEffect, useRef } from "react";
import {
	beginEffectDrag,
	endEffectDrag,
	tickEffectDrag,
} from "../../../player/effect-drag";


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
      isDraggingRef.current = false;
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
export interface RangeSliderProps {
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

export function buildGradient(kind: "hue" | "saturation" | "luma", hueAnchor = 0): string {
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
