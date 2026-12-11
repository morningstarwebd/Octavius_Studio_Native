"use client";

import React from "react";
import { Check, Pipette, Plus, Minus, RotateCcw } from "lucide-react";
import { cn } from "@/lib/utils";

interface QualifierCardProps {
  params: Record<string, unknown>;
  onUpdate: (path: string, value: unknown) => void;
}

export function QualifierCard({ params, onUpdate }: QualifierCardProps) {
  // F-05: read/write the canonical HSL-secondary refine contract
  // (qualifier.refine.*, qualifier.correction.showMask — same paths the
  // qualifier.tsx panel writes through the bridge PATH_MAP). Flattened
  // params expose the qualifier slice as params.qualifier (hsl object)
  // and refine/correction at top level; accept either shape.
  const qualifier = (params.qualifier || {}) as Record<string, Record<string, unknown>>;
  const refine = (qualifier.refine || (params.refine as Record<string, unknown>) || {}) as Record<string, unknown>;
  const correction = (qualifier.correction || (params.correction as Record<string, unknown>) || {}) as Record<string, unknown>;
  const getNum = (obj: Record<string, unknown>, key: string, fallback: number) =>
    typeof obj[key] === "number" ? (obj[key] as number) : fallback;
  const showMatte = typeof correction.showMask === "boolean" ? correction.showMask : true;
  const blur = getNum(refine, "blur", 0);
  const feather = getNum(refine, "feather", 2);

  return (
    <div className="w-[215px] flex-shrink-0 flex flex-col bg-[#12131a] border border-[#232532] rounded p-1.5 text-[8.5px] select-none">
      {/* Header */}
      <div className="flex items-center justify-between pb-1 border-b border-[#20222e]">
        <span className="font-semibold text-zinc-200">Qualifier (HSL)</span>
        <div className="flex items-center gap-1">
          <button
            onClick={() => {
              onUpdate("qualifier.refine.blur", 0);
              onUpdate("qualifier.refine.feather", 2);
            }}
            className="p-0.5 text-zinc-400 hover:text-zinc-200"
            title="Reset Qualifier"
          >
            <RotateCcw className="w-2.5 h-2.5" />
          </button>
        </div>
      </div>

      {/* Eyedroppers & Color Range Bar */}
      <div className="flex items-center justify-between py-1">
        <span className="text-[8px] text-zinc-400">Color Range</span>
        <div className="flex items-center gap-1 text-zinc-300">
          <button className="p-0.5 rounded bg-[#1c1e2a] hover:text-white" title="Eyedropper Pick">
            <Pipette className="w-2.5 h-2.5 text-[#9333ea]" />
          </button>
          <button className="p-0.5 rounded bg-[#1c1e2a] hover:text-white" title="Add Color">
            <Plus className="w-2.5 h-2.5" />
          </button>
          <button className="p-0.5 rounded bg-[#1c1e2a] hover:text-white" title="Subtract Color">
            <Minus className="w-2.5 h-2.5" />
          </button>
        </div>
      </div>

      {/* Spectrum Hue Bar with Dual Range Handles */}
      <div className="flex flex-col gap-1">
        <div className="w-full h-2 rounded relative border border-[#2e3140]" style={{
          background: "linear-gradient(to right, red, yellow, lime, cyan, blue, magenta, red)"
        }}>
          {/* Range selection box */}
          <div className="absolute top-0 bottom-0 left-[20%] right-[30%] border border-white bg-white/20" />
        </div>

        {/* Saturation Bar */}
        <div className="flex items-center gap-1 text-[7.5px] text-zinc-400">
          <span>S</span>
          <div className="flex-1 h-1.5 rounded relative bg-gradient-to-r from-zinc-600 to-purple-500 border border-[#2e3140]">
            <div className="absolute top-0 bottom-0 left-[15%] right-[20%] border border-white bg-white/20" />
          </div>
        </div>

        {/* Luminance Bar */}
        <div className="flex items-center gap-1 text-[7.5px] text-zinc-400">
          <span>L</span>
          <div className="flex-1 h-1.5 rounded relative bg-gradient-to-r from-black to-white border border-[#2e3140]">
            <div className="absolute top-0 bottom-0 left-[10%] right-[25%] border border-white bg-white/20" />
          </div>
        </div>
      </div>

      {/* Matte Preview & Denoise/Blur controls */}
      <div className="flex-1 flex items-center justify-between gap-1.5 pt-1.5 border-t border-[#1e202c] mt-1">
        {/* Matte Silhouette Box */}
        <div className="flex flex-col items-center gap-0.5">
          <div className="w-12 h-10 bg-black rounded border border-[#2e3142] flex items-center justify-center overflow-hidden">
            <svg className="w-8 h-8" viewBox="0 0 32 32">
              <circle cx="16" cy="11" r="5" fill="#ffffff" />
              <path d="M8 26 C8 19 12 18 16 18 C20 18 24 19 24 26 Z" fill="#ffffff" />
            </svg>
          </div>
          <label className="flex items-center gap-1 cursor-pointer">
            <button
              type="button"
              onClick={() => onUpdate("qualifier.correction.showMask", !showMatte)}
              className={cn(
                "w-2.5 h-2.5 rounded-[2px] flex items-center justify-center border",
                showMatte ? "bg-[#9333ea] border-[#9333ea] text-white" : "border-[#3b3e4f] bg-[#191b24]"
              )}
            >
              {showMatte && <Check className="w-2 h-2 stroke-[3]" />}
            </button>
            <span className="text-[7px] text-zinc-400">Show Matte</span>
          </label>
        </div>

        {/* Sliders on right */}
        <div className="flex-1 flex flex-col gap-1 text-[7.5px]">
          <div className="flex flex-col">
            <div className="flex items-center justify-between text-zinc-400">
              <span>Blur</span>
              <span className="font-mono text-zinc-200">{blur.toFixed(1)}</span>
            </div>
            <input
              type="range"
              min={0}
              max={10}
              step={0.1}
              value={blur}
              onChange={(e) => onUpdate("qualifier.refine.blur", parseFloat(e.target.value))}
              className="w-full h-1 bg-[#1f2230] rounded-lg appearance-none cursor-pointer accent-[#9333ea]"
            />
          </div>

          <div className="flex flex-col">
            <div className="flex items-center justify-between text-zinc-400">
              <span>Feather</span>
              <span className="font-mono text-zinc-200">{feather.toFixed(1)}</span>
            </div>
            <input
              type="range"
              min={0}
              max={100}
              step={1}
              value={feather}
              onChange={(e) => onUpdate("qualifier.refine.feather", parseFloat(e.target.value))}
              className="w-full h-1 bg-[#1f2230] rounded-lg appearance-none cursor-pointer accent-[#9333ea]"
            />
          </div>
        </div>
      </div>
    </div>
  );
}
