"use client";

import React, { useState } from "react";
import { Check, Circle, PenTool, RotateCcw, Square } from "lucide-react";
import { cn } from "@/lib/utils";

interface MaskCardProps {
  params: Record<string, unknown>;
  onUpdate: (path: string, value: unknown) => void;
}

export function MaskCard({ params, onUpdate }: MaskCardProps) {
  // F-05: feather/opacity/invert read+write the canonical Lumetri mask
  // contract (flattened params.mask = LumetriMaskParams). Shape has no
  // field in that contract, so it stays a local preview selection.
  const [shape, setShape] = useState<"rect" | "ellipse" | "pen">("ellipse");
  const mask = (params.mask || {}) as Record<string, unknown>;
  const getNum = (key: string, fallback: number) =>
    typeof mask[key] === "number" ? (mask[key] as number) : fallback;
  const invert = typeof mask.inverted === "boolean" ? mask.inverted : false;
  const feather = getNum("feather", 0);
  const opacity = getNum("opacity", 100);

  return (
    <div className="w-[185px] flex-shrink-0 flex flex-col bg-[#12131a] border border-[#232532] rounded p-1.5 text-[8.5px] select-none">
      {/* Header */}
      <div className="flex items-center justify-between pb-1 border-b border-[#20222e]">
        <span className="font-semibold text-zinc-200">Mask & Window</span>
        <button
          onClick={() => {
            onUpdate("mask.feather", 0);
            onUpdate("mask.opacity", 100);
            onUpdate("mask.inverted", false);
          }}
          className="p-0.5 text-zinc-400 hover:text-zinc-200"
          title="Reset Mask"
        >
          <RotateCcw className="w-2.5 h-2.5" />
        </button>
      </div>

      {/* Toolbar: Shapes */}
      <div className="flex items-center justify-between py-1">
        <div className="flex items-center gap-1">
          <button
            onClick={() => setShape("rect")}
            className={cn("p-1 rounded transition-colors", shape === "rect" ? "bg-[#9333ea] text-white" : "bg-[#181a24] text-zinc-400")}
          >
            <Square className="w-2.5 h-2.5" />
          </button>
          <button
            onClick={() => setShape("ellipse")}
            className={cn("p-1 rounded transition-colors", shape === "ellipse" ? "bg-[#9333ea] text-white" : "bg-[#181a24] text-zinc-400")}
          >
            <Circle className="w-2.5 h-2.5" />
          </button>
          <button
            onClick={() => setShape("pen")}
            className={cn("p-1 rounded transition-colors", shape === "pen" ? "bg-[#9333ea] text-white" : "bg-[#181a24] text-zinc-400")}
          >
            <PenTool className="w-2.5 h-2.5" />
          </button>
        </div>

        <label className="flex items-center gap-1 cursor-pointer">
          <button
            type="button"
            onClick={() => onUpdate("mask.inverted", !invert)}
            className={cn(
              "w-2.5 h-2.5 rounded-[2px] flex items-center justify-center border",
              invert ? "bg-[#9333ea] border-[#9333ea] text-white" : "border-[#3b3e4f] bg-[#191b24]"
            )}
          >
            {invert && <Check className="w-2 h-2 stroke-[3]" />}
          </button>
          <span className="text-[7.5px] text-zinc-400">Invert</span>
        </label>
      </div>

      {/* Mask Preview Window (Video monitor surface with Elliptical Vignette Ring) */}
      <div className="flex-1 h-[68px] bg-[#0c0d12] rounded border border-[#2b2e3d] relative flex items-center justify-center overflow-hidden">
        {/* Subtle video frame grid */}
        <div className="w-full h-full opacity-30 flex items-center justify-center">
          <div className="w-full h-[0.5px] bg-zinc-700" />
          <div className="h-full w-[0.5px] bg-zinc-700 absolute" />
        </div>

        {/* Elliptical Mask Vector Overlay with control handles */}
        <div className="absolute inset-2 border-2 border-dashed border-white/80 rounded-full pointer-events-none flex items-center justify-center shadow-inner">
          <div className="w-1.5 h-1.5 bg-white rounded-full absolute -top-1 shadow" />
          <div className="w-1.5 h-1.5 bg-white rounded-full absolute -bottom-1 shadow" />
          <div className="w-1.5 h-1.5 bg-white rounded-full absolute -left-1 shadow" />
          <div className="w-1.5 h-1.5 bg-white rounded-full absolute -right-1 shadow" />
        </div>
      </div>

      {/* Sliders: Feather & Opacity */}
      <div className="flex flex-col gap-1 pt-1 border-t border-[#1e202c] mt-1 text-[7.5px]">
        <div className="flex flex-col">
          <div className="flex items-center justify-between text-zinc-400">
            <span>Feather</span>
            <span className="font-mono text-zinc-200">{feather.toFixed(1)}</span>
          </div>
          <input
            type="range"
            min={0}
            max={100}
            value={feather}
            onChange={(e) => onUpdate("mask.feather", parseFloat(e.target.value))}
            className="w-full h-1 bg-[#1f2230] rounded-lg appearance-none cursor-pointer accent-[#9333ea]"
          />
        </div>

        <div className="flex flex-col">
          <div className="flex items-center justify-between text-zinc-400">
            <span>Opacity</span>
            <span className="font-mono text-zinc-200">{opacity.toFixed(1)}</span>
          </div>
          <input
            type="range"
            min={0}
            max={100}
            value={opacity}
            onChange={(e) => onUpdate("mask.opacity", parseFloat(e.target.value))}
            className="w-full h-1 bg-[#1f2230] rounded-lg appearance-none cursor-pointer accent-[#9333ea]"
          />
        </div>
      </div>
    </div>
  );
}
