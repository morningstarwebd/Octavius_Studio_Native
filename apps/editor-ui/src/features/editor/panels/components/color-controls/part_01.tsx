// Part 1 of the split module (mechanical; logic unchanged).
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
} from "../../../player/effect-drag";


// ───────────────────────────────────────── SubSection ─────────────────────────────────────────

export interface SubSectionProps {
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

export interface ControlRowProps {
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

export interface ColorWheelProps {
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
export function wheelPositionToBias(x: number, y: number): { r: number; g: number; b: number } {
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

export function biasToWheelPosition(r: number, g: number, b: number): { x: number; y: number } {
  const x = r / 100;
  const y = -b / 100;
  return { x: Math.max(-1, Math.min(1, x)), y: Math.max(-1, Math.min(1, y)) };
}
