// Part 4 of the split module (mechanical; logic unchanged).
import type { AmountSliderProps } from "./part_03";
import React, { useState, useCallback, useEffect, useRef } from "react";
import {
	beginEffectDrag,
	endEffectDrag,
	tickEffectDrag,
} from "../../../player/effect-drag";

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

  // Global safety net: pointer capture lost => end the gesture cleanly
  // (batch + flag) and never leave the slider stuck in "dragging".
  useEffect(() => {
    if (!isDragging) return;
    const handlePointerCancel = () => {
      isDraggingRef.current = false;
      setIsDragging(false);
      endEffectDrag("amount slider interrupted");
    };
    window.addEventListener("pointercancel", handlePointerCancel);
    return () => window.removeEventListener("pointercancel", handlePointerCancel);
  }, [isDragging]);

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
