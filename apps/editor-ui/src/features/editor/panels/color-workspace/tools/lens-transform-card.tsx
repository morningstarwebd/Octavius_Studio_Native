"use client";

import React from "react";
import { Check, RotateCcw } from "lucide-react";
import { cn } from "@/lib/utils";

interface LensTransformCardProps {
  params: Record<string, unknown>;
  onUpdate: (path: string, value: unknown) => void;
}

export function LensTransformCard({ params, onUpdate }: LensTransformCardProps) {
  // F-05: values now read/write bridge params (lens.* / chromaticAberration.*)
  // instead of component-local state. NOTE: the Lumetri model has no lens
  // contract yet, so these persist in effect params but no renderer
  // consumes them today — recorded residual, not silent local-only state.
  const lens = (params.lens || {}) as Record<string, unknown>;
  const chromaObj = (params.chromaticAberration || {}) as Record<string, unknown>;
  const getNum = (obj: Record<string, unknown>, key: string, fallback: number) =>
    typeof obj[key] === "number" ? (obj[key] as number) : fallback;
  const getBool = (obj: Record<string, unknown>, key: string, fallback: boolean) =>
    typeof obj[key] === "boolean" ? (obj[key] as boolean) : fallback;
  const lensCorr = getBool(lens, "enabled", true);
  const distortion = getNum(lens, "distortion", 0);
  const vertical = getNum(lens, "vertical", 0);
  const horizontal = getNum(lens, "horizontal", 0);
  const chroma = getBool(chromaObj, "enabled", true);
  const chromaAmt = getNum(chromaObj, "amount", 0);
  const redCyan = getNum(chromaObj, "redCyan", 0);
  const blueYellow = getNum(chromaObj, "blueYellow", 0);

  return (
    <div className="w-[185px] flex-shrink-0 flex flex-col bg-[#12131a] border border-[#232532] rounded p-1.5 text-[8.5px] select-none">
      {/* Header */}
      <div className="flex items-center justify-between pb-1 border-b border-[#20222e]">
        <span className="font-semibold text-zinc-200">Lens & Transform</span>
        <button
          onClick={() => {
            onUpdate("lens.distortion", 0);
            onUpdate("lens.vertical", 0);
            onUpdate("lens.horizontal", 0);
            onUpdate("chromaticAberration.amount", 0);
            onUpdate("chromaticAberration.redCyan", 0);
            onUpdate("chromaticAberration.blueYellow", 0);
          }}
          className="p-0.5 text-zinc-400 hover:text-zinc-200"
          title="Reset All"
        >
          <RotateCcw className="w-2.5 h-2.5" />
        </button>
      </div>

      {/* Section 1: Lens Correction */}
      <div className="flex flex-col gap-1 pt-1">
        <label className="flex items-center gap-1.5 cursor-pointer">
          <button
            type="button"
            onClick={() => onUpdate("lens.enabled", !lensCorr)}
            className={cn(
              "w-2.5 h-2.5 rounded-[2px] flex items-center justify-center border",
              lensCorr ? "bg-[#9333ea] border-[#9333ea] text-white" : "border-[#3b3e4f] bg-[#191b24]"
            )}
          >
            {lensCorr && <Check className="w-2 h-2 stroke-[3]" />}
          </button>
          <span className="font-semibold text-zinc-300 text-[8px]">Lens Correction</span>
        </label>

        {[
          { label: "Distortion", val: distortion, set: (v: number) => onUpdate("lens.distortion", v) },
          { label: "Vertical", val: vertical, set: (v: number) => onUpdate("lens.vertical", v) },
          { label: "Horizontal", val: horizontal, set: (v: number) => onUpdate("lens.horizontal", v) },
        ].map((item) => (
          <div key={item.label} className="flex flex-col">
            <div className="flex items-center justify-between text-zinc-400 text-[7.5px]">
              <span>{item.label}</span>
              <span className="font-mono text-zinc-200">{item.val.toFixed(2)}</span>
            </div>
            <input
              type="range"
              min={-1}
              max={1}
              step={0.01}
              value={item.val}
              onChange={(e) => item.set(parseFloat(e.target.value))}
              className="w-full h-1 bg-[#1f2230] rounded-lg appearance-none cursor-pointer accent-[#9333ea]"
            />
          </div>
        ))}
      </div>

      {/* Section 2: Chromatic Aberration */}
      <div className="flex flex-col gap-1 pt-1.5 border-t border-[#1e202c] mt-1">
        <label className="flex items-center gap-1.5 cursor-pointer">
          <button
            type="button"
            onClick={() => onUpdate("chromaticAberration.enabled", !chroma)}
            className={cn(
              "w-2.5 h-2.5 rounded-[2px] flex items-center justify-center border",
              chroma ? "bg-[#9333ea] border-[#9333ea] text-white" : "border-[#3b3e4f] bg-[#191b24]"
            )}
          >
            {chroma && <Check className="w-2 h-2 stroke-[3]" />}
          </button>
          <span className="font-semibold text-zinc-300 text-[8px]">Chromatic Aberration</span>
        </label>

        {[
          { label: "Amount", val: chromaAmt, set: (v: number) => onUpdate("chromaticAberration.amount", v) },
          { label: "Red/Cyan", val: redCyan, set: (v: number) => onUpdate("chromaticAberration.redCyan", v) },
          { label: "Blue/Yellow", val: blueYellow, set: (v: number) => onUpdate("chromaticAberration.blueYellow", v) },
        ].map((item) => (
          <div key={item.label} className="flex flex-col">
            <div className="flex items-center justify-between text-zinc-400 text-[7.5px]">
              <span>{item.label}</span>
              <span className="font-mono text-zinc-200">{item.val.toFixed(2)}</span>
            </div>
            <input
              type="range"
              min={-1}
              max={1}
              step={0.01}
              value={item.val}
              onChange={(e) => item.set(parseFloat(e.target.value))}
              className="w-full h-1 bg-[#1f2230] rounded-lg appearance-none cursor-pointer accent-[#9333ea]"
            />
          </div>
        ))}
      </div>
    </div>
  );
}
