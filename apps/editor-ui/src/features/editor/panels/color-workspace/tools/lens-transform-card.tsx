"use client";

import React, { useState } from "react";
import { Check, RotateCcw } from "lucide-react";
import { cn } from "@/lib/utils";

interface LensTransformCardProps {
  params: Record<string, unknown>;
  onUpdate: (path: string, value: unknown) => void;
}

export function LensTransformCard({ params: _params, onUpdate: _onUpdate }: LensTransformCardProps) {
  const [lensCorr, setLensCorr] = useState(true);
  const [distortion, setDistortion] = useState(0.0);
  const [vertical, setVertical] = useState(0.0);
  const [horizontal, setHorizontal] = useState(0.0);

  const [chroma, setChroma] = useState(true);
  const [chromaAmt, setChromaAmt] = useState(0.0);
  const [redCyan, setRedCyan] = useState(0.0);
  const [blueYellow, setBlueYellow] = useState(0.0);

  return (
    <div className="w-[185px] flex-shrink-0 flex flex-col bg-[#12131a] border border-[#232532] rounded p-1.5 text-[8.5px] select-none">
      {/* Header */}
      <div className="flex items-center justify-between pb-1 border-b border-[#20222e]">
        <span className="font-semibold text-zinc-200">Lens & Transform</span>
        <button
          onClick={() => {
            setDistortion(0);
            setVertical(0);
            setHorizontal(0);
            setChromaAmt(0);
            setRedCyan(0);
            setBlueYellow(0);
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
            onClick={() => setLensCorr(!lensCorr)}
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
          { label: "Distortion", val: distortion, set: setDistortion },
          { label: "Vertical", val: vertical, set: setVertical },
          { label: "Horizontal", val: horizontal, set: setHorizontal },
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
            onClick={() => setChroma(!chroma)}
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
          { label: "Amount", val: chromaAmt, set: setChromaAmt },
          { label: "Red/Cyan", val: redCyan, set: setRedCyan },
          { label: "Blue/Yellow", val: blueYellow, set: setBlueYellow },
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
