"use client";

import React, { useState } from "react";
import { ChevronRight, Diamond, Eye, EyeOff } from "@/components/shared/premium-lucide";
import { cn } from "@/lib/utils";

interface TrackNode {
  id: string;
  name: string;
  enabled: boolean;
  hasKeyframes: boolean;
}

const NODES: TrackNode[] = [
  { id: "lumetri", name: "Lumetri Color", enabled: true, hasKeyframes: true },
  { id: "color_bal", name: "Color Balance", enabled: true, hasKeyframes: true },
  { id: "vignette", name: "Vignette", enabled: true, hasKeyframes: true },
  { id: "transform", name: "Transform", enabled: true, hasKeyframes: true },
  { id: "qualifier", name: "Qualifier", enabled: true, hasKeyframes: true },
  { id: "mask", name: "Mask (Ellipse)", enabled: true, hasKeyframes: true },
];

export function KeyframeTree() {
  const [nodes, setNodes] = useState(NODES);
  const [selectedId, setSelectedId] = useState("lumetri");

  const toggleNode = (id: string) => {
    setNodes((prev) =>
      prev.map((n) => (n.id === id ? { ...n, enabled: !n.enabled } : n))
    );
  };

  return (
    <div className="w-[170px] flex-shrink-0 flex flex-col bg-[#111218] border-r border-[#20222b] select-none text-[8.5px]">
      {/* Title */}
      <div className="h-5 flex items-center justify-between px-2 bg-[#14151b] border-b border-[#20222a] text-zinc-300 font-semibold">
        <span>Keyframes</span>
      </div>

      {/* Tree rows */}
      <div className="flex-1 overflow-y-auto no-scrollbar p-1 flex flex-col gap-0.5">
        {nodes.map((node) => {
          const isSelected = selectedId === node.id;
          return (
            <div
              key={node.id}
              onClick={() => setSelectedId(node.id)}
              className={cn(
                "flex items-center justify-between px-1.5 py-1 rounded cursor-pointer transition-colors",
                isSelected
                  ? "bg-[#1c1a2c] text-white border border-[#9333ea]/50"
                  : "text-zinc-400 hover:bg-[#161720] hover:text-zinc-200"
              )}
            >
              <div className="flex items-center gap-1 min-w-0">
                <ChevronRight className="w-2.5 h-2.5 text-zinc-500" />
                <span className="truncate font-medium">{node.name}</span>
              </div>

              <div className="flex items-center gap-1 flex-shrink-0">
                <Diamond
                  className={cn(
                    "w-2.5 h-2.5",
                    node.hasKeyframes
                      ? "text-[#a855f7] fill-[#a855f7]"
                      : "text-zinc-600"
                  )}
                />
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    toggleNode(node.id);
                  }}
                  className="p-0.5 hover:text-zinc-200"
                >
                  {node.enabled ? (
                    <Eye className="w-2.5 h-2.5 text-zinc-400" />
                  ) : (
                    <EyeOff className="w-2.5 h-2.5 text-zinc-600" />
                  )}
                </button>
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}
