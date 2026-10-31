"use client";

import React, { useCallback, useEffect, useState } from "react";
import { ChevronDown, ChevronRight, KeyRound, RotateCcw } from "lucide-react";
import { Slider } from "@/components/ui/slider";
import { useKeyframeStore } from "../../store/use-keyframe-store";
import { useEngineSelector } from "../../engine/engine-provider";
import { selectPlayheadTime } from "../../engine/selectors";

export interface MaskPropertyRowProps {
  label: string;
  value: number;
  min: number;
  max: number;
  unit?: string;
  defaultValue: number;
  onChange: (value: number) => void;
  clipId?: string;
  propertyKey?: string;
}

/**
 * One animatable mask parameter: number field, expandable slider, reset,
 * and first-class keyframe stopwatch linkage to native curves.
 */
export const MaskPropertyRow: React.FC<MaskPropertyRowProps> = ({
  label,
  value,
  min,
  max,
  unit = "",
  defaultValue,
  onChange,
  clipId,
  propertyKey,
}) => {
  const [localValue, setLocalValue] = useState(value);
  const [expanded, setExpanded] = useState(false);

  const { hasKeyframes, addKeyframe, removeKeyframe, getTrack } = useKeyframeStore();
  const isAnimated = clipId && propertyKey ? hasKeyframes(clipId, propertyKey) : false;
  const playheadTime = useEngineSelector(selectPlayheadTime, { skipPlayhead: false });
  const clip = useEngineSelector((s) => (clipId ? s.clips?.[clipId] : null));
  const clipTimeMs = Math.max(0, playheadTime - (clip?.display?.from ?? 0));

  useEffect(() => {
    setLocalValue(value);
  }, [value]);

  const handleToggleKeyframe = useCallback(() => {
    if (!clipId || !propertyKey) return;
    const track = getTrack(clipId, propertyKey);
    const existing = track?.keyframes.find((kf) => Math.abs(kf.time - clipTimeMs) < 20);
    if (existing) {
      removeKeyframe(clipId, propertyKey, existing.id);
    } else {
      addKeyframe(clipId, propertyKey, clipTimeMs, localValue, "linear");
    }
  }, [clipId, propertyKey, getTrack, clipTimeMs, removeKeyframe, addKeyframe, localValue]);

  const handleCommitValue = useCallback(
    (newVal: number) => {
      setLocalValue(newVal);
      if (clipId && propertyKey && isAnimated) {
        addKeyframe(clipId, propertyKey, clipTimeMs, newVal, "linear");
      }
      onChange(newVal);
    },
    [clipId, propertyKey, isAnimated, clipTimeMs, addKeyframe, onChange]
  );

  const handleReset = useCallback(() => {
    handleCommitValue(defaultValue);
  }, [defaultValue, handleCommitValue]);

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
        <button
          type="button"
          onClick={handleToggleKeyframe}
          disabled={!clipId || !propertyKey}
          className={`w-3.5 h-3.5 flex items-center justify-center rounded shrink-0 transition-colors ${
            isAnimated
              ? "text-primary bg-primary/20 hover:bg-primary/30"
              : "text-muted-foreground/60 hover:text-muted-foreground hover:bg-muted/20"
          } ${(!clipId || !propertyKey) ? "cursor-default opacity-40" : "cursor-pointer"}`}
          title={
            !propertyKey
              ? "Keyframing unavailable"
              : isAnimated
              ? "Keyframed track (click to add/remove keyframe at playhead)"
              : "Click to enable keyframe animation"
          }
        >
          <KeyRound className="w-2.5 h-2.5" />
        </button>
        <span className="text-[9px] flex-1 min-w-0">{label}</span>
        <input
          type="number"
          value={Math.round(localValue * 10) / 10}
          onChange={(e) => {
            const v = Number(e.target.value);
            if (!isNaN(v)) {
              handleCommitValue(v);
            }
          }}
          onWheel={(e) => {
            const delta = e.deltaY > 0 ? -1 : 1;
            const newVal = Math.max(min, Math.min(max, localValue + delta));
            handleCommitValue(newVal);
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
              handleCommitValue(v);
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
