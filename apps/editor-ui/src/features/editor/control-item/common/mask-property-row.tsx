"use client";

import React, { useCallback, useEffect, useState } from "react";
import { ChevronDown, ChevronRight, KeyRound, RotateCcw } from "lucide-react";
import { Slider } from "@/components/ui/slider";

export interface MaskPropertyRowProps {
  label: string;
  value: number;
  min: number;
  max: number;
  unit?: string;
  defaultValue: number;
  onChange: (value: number) => void;
}

/**
 * One animatable mask parameter: number field, expandable slider and reset.
 * Canonical for every mask property so cursor and numeric editing agree on
 * ranges (the canvas handles write the same fields).
 */
export const MaskPropertyRow: React.FC<MaskPropertyRowProps> = ({
  label,
  value,
  min,
  max,
  unit = "",
  defaultValue,
  onChange,
}) => {
  const [localValue, setLocalValue] = useState(value);
  const [expanded, setExpanded] = useState(false);

  useEffect(() => {
    setLocalValue(value);
  }, [value]);

  const handleReset = useCallback(() => {
    setLocalValue(defaultValue);
    onChange(defaultValue);
  }, [defaultValue, onChange]);

  return (
    <div className="my-0.5">
      <div className="flex items-center gap-1.5">
        <button
          onClick={() => setExpanded(!expanded)}
          className="w-3 h-3 flex items-center justify-center shrink-0"
        >
          {expanded ? (
            <ChevronDown className="w-2 h-2" />
          ) : (
            <ChevronRight className="w-2 h-2" />
          )}
        </button>
        <KeyRound className="w-2.5 h-2.5 text-muted-foreground shrink-0" />
        <span className="text-[9px] flex-1 min-w-0">{label}</span>
        <input
          type="number"
          value={Math.round(localValue * 10) / 10}
          onChange={(e) => {
            const v = Number(e.target.value);
            if (!isNaN(v)) {
              setLocalValue(v);
              onChange(v);
            }
          }}
          onWheel={(e) => {
            const delta = e.deltaY > 0 ? -1 : 1;
            const newVal = Math.max(min, Math.min(max, localValue + delta));
            setLocalValue(newVal);
            onChange(newVal);
          }}
          min={min}
          max={max}
          className="w-10 h-4 text-[8px] text-center bg-black border border-border/50 rounded shrink-0"
        />
        {unit && <span className="text-[7px] text-muted-foreground w-3 shrink-0">{unit}</span>}
        <button
          onClick={handleReset}
          className="p-0.5 hover:bg-muted/30 rounded shrink-0"
          title={`Reset to ${defaultValue}`}
        >
          <RotateCcw className="w-2 h-2" />
        </button>
      </div>

      {expanded && (
        <div className="pl-6 mt-2 mb-2">
          <Slider
            value={[localValue]}
            onValueChange={([v]) => {
              setLocalValue(v);
              onChange(v);
            }}
            min={min}
            max={max}
            step={1}
            className="w-full h-[2px]"
          />
        </div>
      )}
    </div>
  );
};

export default MaskPropertyRow;
