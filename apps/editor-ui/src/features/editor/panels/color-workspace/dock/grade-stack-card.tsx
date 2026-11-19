"use client";

import React, { useState } from "react";
import { Check, Layers } from "lucide-react";
import { cn } from "@/lib/utils";

export function GradeStackCard() {
  const [blend, setBlend] = useState("Normal");
  const [mix, setMix] = useState(100);
  const [affectAlpha, setAffectAlpha] = useState(true);

  return (
    <div className="w-[165px] flex-shrink-0 flex flex-col bg-[#111218] select-none text-[8px] p-1.5">
      {/* Header */}
      <div className="h-4 flex items-center justify-between pb-1 border-b border-[#20222a] text-zinc-300">
        <span className="font-semibold text-zinc-200">Grade Stack (Compositing)</span>
      </div>

      {/* Stack Visual & Controls */}
      <div className="flex-1 flex flex-col justify-between pt-1">
        <div className="flex items-center gap-2">
          {/* Isometric stacked layers icon in purple */}
          <div className="w-10 h-10 rounded bg-[#181628] border border-[#2b2742] flex items-center justify-center text-[#a855f7] flex-shrink-0 shadow-sm">
            <Layers className="w-6 h-6 stroke-[1.5]" />
          </div>

          <div className="flex-1 flex flex-col gap-1">
            <div className="flex items-center justify-between">
              <span className="text-zinc-400">Blend</span>
              <select
                value={blend}
                onChange={(e) => setBlend(e.target.value)}
                className="bg-[#191a24] border border-[#2b2e3c] rounded px-1 text-[7.5px] text-zinc-300 outline-none"
              >
                <option>Normal</option>
                <option>Add</option>
                <option>Multiply</option>
                <option>Overlay</option>
              </select>
            </div>

            <div className="flex flex-col">
              <div className="flex items-center justify-between text-zinc-400">
                <span>Mix</span>
                <span className="font-mono text-zinc-200">{mix}%</span>
              </div>
              <input
                type="range"
                min={0}
                max={100}
                value={mix}
                onChange={(e) => setMix(parseInt(e.target.value))}
                className="w-full h-1 bg-[#1f2230] rounded-lg appearance-none cursor-pointer accent-[#9333ea]"
              />
            </div>
          </div>
        </div>

        {/* Affect Alpha Checkbox */}
        <label className="flex items-center gap-1.5 cursor-pointer pt-1 border-t border-[#1c1d26]">
          <button
            type="button"
            onClick={() => setAffectAlpha(!affectAlpha)}
            className={cn(
              "w-2.5 h-2.5 rounded-[2px] flex items-center justify-center border",
              affectAlpha ? "bg-[#9333ea] border-[#9333ea] text-white" : "border-[#3b3e4f] bg-[#191b24]"
            )}
          >
            {affectAlpha && <Check className="w-2 h-2 stroke-[3]" />}
          </button>
          <span className="text-zinc-400 text-[7.5px]">Affect Alpha</span>
        </label>
      </div>
    </div>
  );
}
