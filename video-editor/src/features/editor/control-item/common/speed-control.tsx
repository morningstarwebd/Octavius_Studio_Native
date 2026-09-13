"use client";

import React, { useState, useCallback, useRef } from "react";
import { RotateCcw } from "lucide-react";
import { useRafThrottle } from "../../hooks/use-raf-throttle";

interface SpeedControlProps {
  value: number;
  onChange: (value: number) => void;
  onReset: () => void;
}

const SpeedControl: React.FC<SpeedControlProps> = ({ value, onChange, onReset }) => {
  const [localValue, setLocalValue] = useState(value);
  const dragStartX = useRef<number | null>(null);
  const dragStartValue = useRef<number>(100);

  React.useEffect(() => {
    setLocalValue(value);
  }, [value]);

  // RAF-throttle parent onChange to avoid engine dispatch on every mousemove.
  const throttledOnChange = useRafThrottle((v: number) => {
    onChange(v);
  });

  const handleChange = useCallback((newVal: number) => {
    const clamped = Math.max(0, Math.min(5000, newVal));
    setLocalValue(clamped);
    throttledOnChange(clamped);
  }, [throttledOnChange]);

  const handleWheel = useCallback((e: React.WheelEvent) => {
    const delta = e.deltaY > 0 ? -10 : 10;
    const newSpeed = Math.max(0, Math.min(5000, localValue + delta));
    setLocalValue(newSpeed);
    throttledOnChange(newSpeed);
  }, [localValue, throttledOnChange]);

  const handleMouseDown = useCallback((e: React.MouseEvent) => {
    dragStartX.current = e.clientX;
    dragStartValue.current = localValue;
  }, [localValue]);

  const handleMouseMove = useCallback((e: React.MouseEvent) => {
    if (dragStartX.current === null) return;
    const delta = e.clientX - dragStartX.current;
    const change = Math.round(delta * 0.5);
    const newValue = Math.max(0, Math.min(5000, dragStartValue.current + change));
    setLocalValue(newValue);
    throttledOnChange(newValue);
  }, [throttledOnChange]);

  const handleMouseUp = useCallback(() => {
    dragStartX.current = null;
  }, []);

  return (
    <div className="flex items-center gap-2 px-1.5 py-2">
      <span className="text-[10px] text-muted-foreground w-16 shrink-0">Speed</span>
      <input
        type="number"
        value={localValue}
        onChange={(e) => handleChange(Number(e.target.value))}
        onWheel={handleWheel}
        onMouseDown={handleMouseDown}
        onMouseMove={handleMouseMove}
        onMouseUp={handleMouseUp}
        onMouseLeave={handleMouseUp}
        min={0}
        max={5000}
        className="w-20 h-5 text-[9px] text-center bg-black border border-border/50 rounded px-1 cursor-ew-resize outline-none"
      />
      <span className="text-[9px] text-muted-foreground">%</span>
      <button
        onClick={onReset}
        className="p-1 hover:bg-muted/30 rounded"
        title="Reset to normal speed"
      >
        <RotateCcw className="w-3 h-3" />
      </button>
    </div>
  );
};

export default SpeedControl;