"use client";

import React from "react";
import { RotateCcw, Maximize2 } from "lucide-react";
import { INPUT_LUT_OPTIONS } from "../../../engine/lumetri-types/model";

interface BasicCorrectionCardProps {
  params: Record<string, unknown>;
  onUpdate: (path: string, value: unknown) => void;
  onResetAll?: () => void;
}

export function BasicCorrectionCard({ params, onUpdate, onResetAll }: BasicCorrectionCardProps) {
  const getNum = (path: string, fallback: number) => {
    const val = params[path];
    return typeof val === "number" ? val : fallback;
  };

  const sliders = [
    { id: "temperature", label: "Temperature", min: -100, max: 100, step: 1, def: 0 },
    { id: "tint", label: "Tint", min: -100, max: 100, step: 1, def: 0 },
    { id: "exposure", label: "Exposure", min: -5, max: 5, step: 0.05, def: 0 },
    { id: "contrast", label: "Contrast", min: -100, max: 100, step: 1, def: 0 },
    { id: "highlights", label: "Highlights", min: -100, max: 100, step: 1, def: 0 },
    { id: "shadows", label: "Shadows", min: -100, max: 100, step: 1, def: 0 },
    { id: "whites", label: "Whites", min: -100, max: 100, step: 1, def: 0 },
    { id: "blacks", label: "Blacks", min: -100, max: 100, step: 1, def: 0 },
    { id: "saturation", label: "Saturation", min: 0, max: 200, step: 1, def: 100 },
  ];

  return (
    <div className="w-[195px] flex-shrink-0 flex flex-col bg-[#12131a] border border-[#232532] rounded p-1.5 text-[8.5px] select-none">
      {/* Header */}
      <div className="flex items-center justify-between pb-1 border-b border-[#20222e]">
        <span className="font-semibold text-zinc-200">Basic Correction</span>
        <div className="flex items-center gap-1 text-zinc-400">
          <button
            onClick={() => {
              sliders.forEach((s) => onUpdate(s.id, s.def));
              onResetAll?.();
            }}
            className="p-0.5 hover:text-zinc-200"
            title="Reset All (Clear Red Tint & Neutralize)"
          >
            <RotateCcw className="w-2.5 h-2.5" />
          </button>
          <Maximize2 className="w-2.5 h-2.5" />
        </div>
      </div>

      {/* Input LUT */}
      <div className="flex items-center justify-between pt-1 pb-0.5">
        <span className="text-zinc-400">Input LUT</span>
        <select className="h-4 bg-[#191a24] border border-[#2b2e3c] rounded px-1 text-[8px] text-zinc-300 outline-none">
          {INPUT_LUT_OPTIONS.map((lut) => (
            <option key={lut.value}>{lut.label}</option>
          ))}
        </select>
      </div>

      {/* Sliders list */}
      <div className="flex-1 flex flex-col gap-1 overflow-y-auto no-scrollbar pt-0.5">
        {sliders.map((s) => {
          const val = getNum(s.id, s.def);
          return (
            <div key={s.id} className="flex flex-col gap-0.2">
              <div className="flex items-center justify-between text-zinc-400">
                <span>{s.label}</span>
                <span className="font-mono text-zinc-200 text-[8px]">
                  {s.id === "exposure" ? val.toFixed(2) : val.toFixed(1)}
                </span>
              </div>
              <input
                type="range"
                min={s.min}
                max={s.max}
                step={s.step}
                value={val}
                onChange={(e) => onUpdate(s.id, parseFloat(e.target.value))}
                className="w-full h-1 bg-[#1f2230] rounded-lg appearance-none cursor-pointer accent-[#9333ea]"
              />
            </div>
          );
        })}
      </div>
    </div>
  );
}
