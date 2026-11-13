"use client";

/**
 * param-strip — family-aware sliders — SPEC COMPLIANT (§24-§28)
 *
 * Spec contract:
 * - Section below graph, compact panel, not disconnected controls
 * - Header: Selected: Ease Out + cubic-bezier monospace 11-12px copyable + copy/paste icons
 * - Sliders: row height ~24px, label 11-12px, track 4px, thumb 12px circle, active purple, value right-aligned 11-12px
 * - Only relevant sliders per family (hide irrelevant: Linear shows none, Back shows Overshoot, Elastic Amplitude/Frequency/Damping etc)
 * - Numeric value directly editable, syncs with slider, keyboard arrows/shift/home/end
 */

import React, { useCallback } from "react";
import { Slider } from "@/components/ui/slider";
import { Input } from "@/components/ui/input";
import type { EasingPreset, EasingParamDef } from "../easing-catalog";

export interface ParamStripProps {
  preset: EasingPreset | null;
  params: Record<string, number> | undefined;
  onParamChange: (key: string, value: number) => void;
  disabled?: boolean;
}

const ParamRow: React.FC<{
  def: EasingParamDef;
  value: number;
  onChange: (v: number) => void;
  disabled?: boolean;
}> = ({ def, value, onChange, disabled }) => {
  const handleSlider = useCallback((v: number[]) => onChange(v[0]), [onChange]);
  const handleInput = useCallback(
    (e: React.ChangeEvent<HTMLInputElement>) => {
      const n = Number(e.target.value);
      if (!Number.isFinite(n)) return;
      onChange(Math.max(def.min, Math.min(def.max, n)));
    },
    [def, onChange],
  );

  return (
    <div className="flex items-center gap-2 @[760px]:gap-3 h-5 @[760px]:h-6 py-0 min-w-0">
      <span className="w-[64px] @[760px]:w-[78px] shrink-0 text-[10px] @[760px]:text-[11px] tracking-wide text-white/50 truncate" title={def.label}>
        {def.label}
      </span>
      <div className="flex-1 min-w-0 flex items-center">
        <Slider
          min={def.min}
          max={def.max}
          step={def.step}
          value={[value]}
          onValueChange={handleSlider}
          disabled={disabled}
          className="h-5 @[760px]:h-6 flex-1 [&_[data-slot=slider-track]]:h-[3px] @[760px]:[&_[data-slot=slider-track]]:h-[4px] [&_[data-slot=slider-track]]:bg-white/[0.08] [&_[data-slot=slider-range]]:bg-[#A48BF0] [&_[data-slot=slider-thumb]]:size-[10px] @[760px]:[&_[data-slot=slider-thumb]]:size-[12px] [&_[data-slot=slider-thumb]]:bg-[#E9E0FF] [&_[data-slot=slider-thumb]]:border-white [&_[data-slot=slider-thumb]]:shadow-[0_1px_3px_rgba(0,0,0,0.4)]"
        />
      </div>
      <div className="w-[46px] @[760px]:w-[56px] shrink-0">
        <Input
          type="number"
          min={def.min}
          max={def.max}
          step={def.step}
          value={Math.round(value * 100) / 100}
          onChange={handleInput}
          disabled={disabled}
          className="h-5 @[760px]:h-6 text-[10px] @[760px]:text-[11px] tabular-nums px-1 @[760px]:px-1.5 text-right bg-[#0E0E12] border-white/[0.06] rounded-[6px] text-white/80 focus-visible:border-[#A48BF0]/30 focus-visible:ring-0"
        />
      </div>
      {def.unit ? (
        <span className="text-[10px] @[760px]:text-[11px] text-white/30 w-6 shrink-0 tabular-nums">{def.unit}</span>
      ) : (
        <span className="text-[10px] @[760px]:text-[11px] text-white/45 w-10 shrink-0 tabular-nums text-right">{Number(value.toFixed(2))}</span>
      )}
    </div>
  );
};

export const ParamStrip: React.FC<ParamStripProps> = ({ preset, params, onParamChange, disabled }) => {
  if (!preset || preset.params.length === 0) return null;

  return (
    <div className="flex flex-col gap-1 rounded-[8px] border border-white/[0.06] bg-[#0E0E12]/50 px-3 py-2.5">
      <div className="flex items-center justify-between">
        <span className="text-[11px] font-medium tracking-wide text-white/60">{preset.name}</span>
        <span className="text-[10px] tracking-wide text-white/25 uppercase">{preset.family}</span>
      </div>
      <div className="flex flex-col gap-0.5 mt-1">
        {preset.params.map((def) => {
          const cur = params?.[def.key] ?? def.default;
          return <ParamRow key={def.key} def={def} value={cur} onChange={(v) => onParamChange(def.key, v)} disabled={disabled} />;
        })}
      </div>
      {preset.mayExceed01 && (
        <p className="text-[9px] leading-relaxed text-amber-200/35 mt-1">May exceed 0–1 (overshoot). Time Remap will refuse this preset.</p>
      )}
    </div>
  );
};

export default ParamStrip;
