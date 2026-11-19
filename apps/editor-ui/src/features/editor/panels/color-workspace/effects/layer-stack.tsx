"use client";

import React, { useState } from "react";
import { ChevronRight, Copy, Plus, Trash2 } from "lucide-react";
import { cn } from "@/lib/utils";

interface LayerItem {
  id: string;
  name: string;
  opacity: number;
  hasFx: boolean;
}

export function LayerStack() {
  const [blendMode, setBlendMode] = useState("Normal");
  const [layers] = useState<LayerItem[]>([
    { id: "adj", name: "Adjustment Layer", opacity: 100, hasFx: true },
    { id: "v1", name: "Video Layer (V1)", opacity: 100, hasFx: true },
  ]);
  const [selectedLayer, setSelectedLayer] = useState("adj");

  return (
    <div className="border-t border-[#23252b] bg-[#111218] p-1.5 flex flex-col gap-1 flex-shrink-0">
      {/* Header bar */}
      <div className="flex items-center justify-between px-1">
        <span className="text-[9px] font-semibold tracking-wider text-zinc-300 uppercase">
          Layer Stack
        </span>
        <select
          value={blendMode}
          onChange={(e) => setBlendMode(e.target.value)}
          className="h-4.5 bg-[#1a1c26] border border-[#2b2e3c] rounded px-1.5 text-[8.5px] text-zinc-200 outline-none cursor-pointer"
        >
          <option value="Normal">Normal</option>
          <option value="Multiply">Multiply</option>
          <option value="Screen">Screen</option>
          <option value="Overlay">Overlay</option>
          <option value="Soft Light">Soft Light</option>
        </select>
      </div>

      {/* Action buttons toolbar */}
      <div className="flex items-center gap-1 px-1 text-zinc-400">
        <button className="p-0.5 hover:text-zinc-200" title="Add Layer">
          <Plus className="w-3 h-3" />
        </button>
        <button className="p-0.5 hover:text-zinc-200" title="Duplicate Layer">
          <Copy className="w-3 h-3" />
        </button>
        <button className="p-0.5 hover:text-zinc-200" title="Delete Layer">
          <Trash2 className="w-3 h-3" />
        </button>
      </div>

      {/* Layer rows */}
      <div className="flex flex-col gap-1 mt-0.5">
        {layers.map((layer) => {
          const isSelected = selectedLayer === layer.id;
          return (
            <div
              key={layer.id}
              onClick={() => setSelectedLayer(layer.id)}
              className={cn(
                "flex items-center justify-between px-2 py-1 rounded border text-[9px] cursor-pointer transition-colors",
                isSelected
                  ? "bg-[#1d1b2e] border-[#9333ea]/60 text-white"
                  : "bg-[#151620] border-[#252836] text-zinc-300 hover:border-zinc-500"
              )}
            >
              <div className="flex items-center gap-1.5 min-w-0">
                <span className="text-[7.5px] font-mono text-purple-400 font-semibold">
                  fx
                </span>
                <span className="truncate font-medium">{layer.name}</span>
              </div>

              <div className="flex items-center gap-1 text-zinc-400">
                <span className="text-[8px] font-mono">{layer.opacity}%</span>
                <ChevronRight className="w-3 h-3 text-zinc-500" />
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}
