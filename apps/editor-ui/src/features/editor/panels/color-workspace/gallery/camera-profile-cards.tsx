"use client";

import React from "react";
import { cn } from "@/lib/utils";

interface CameraProfileProps {
  activeProfile: string;
  onSelect: (id: string) => void;
}

export function CameraProfileCards({ activeProfile, onSelect }: CameraProfileProps) {
  const profiles = [
    {
      id: "arri",
      name: "ARRI LogC",
      skyColor: "from-amber-700 via-orange-950 to-stone-900",
      sunColor: "#f59e0b",
      landColor: "#292524",
    },
    {
      id: "red",
      name: "RED IPP2",
      skyColor: "from-red-800 via-rose-950 to-neutral-900",
      sunColor: "#ef4444",
      landColor: "#3f1d1d",
    },
    {
      id: "sony",
      name: "Sony S-Log3",
      skyColor: "from-blue-800 via-indigo-950 to-slate-900",
      sunColor: "#38bdf8",
      landColor: "#1e293b",
    },
    {
      id: "rec709",
      name: "Rec.709",
      skyColor: "from-emerald-800 via-teal-950 to-zinc-900",
      sunColor: "#22c55e",
      landColor: "#14532d",
    },
  ];

  return (
    <div className="grid grid-cols-4 gap-1 px-2 pt-1 pb-2">
      {profiles.map((p) => {
        const isSelected = activeProfile === p.id;
        return (
          <button
            key={p.id}
            onClick={() => onSelect(p.id)}
            className={cn(
              "group flex flex-col rounded border overflow-hidden transition-all text-left bg-[#13141b]",
              isSelected
                ? "border-[#9333ea] ring-1 ring-[#9333ea]/60 shadow-sm"
                : "border-[#252835] hover:border-zinc-500"
            )}
          >
            {/* Photographic Landscape Vector Thumbnail */}
            <div className={`h-8 w-full relative bg-gradient-to-b ${p.skyColor} overflow-hidden`}>
              <svg className="w-full h-full" viewBox="0 0 60 30" preserveAspectRatio="none">
                {/* Sun on Horizon */}
                <circle cx="30" cy="18" r="8" fill={p.sunColor} opacity="0.4" />
                <circle cx="30" cy="18" r="4" fill="#ffffff" opacity="0.8" />

                {/* Mountains / Landscape Silhouette */}
                <polygon points="0,22 15,16 28,21 42,14 60,20 60,30 0,30" fill={p.landColor} />
                <polygon points="0,25 22,20 38,24 60,22 60,30 0,30" fill="#0c0d12" opacity="0.6" />

                {/* Highway winding through */}
                <path d="M 28 30 L 30 20 L 31 20 L 33 30 Z" fill="#78716c" opacity="0.4" />
              </svg>
            </div>

            {/* Title Footer */}
            <div className="px-1 py-0.5 bg-[#0e0f14] text-center border-t border-[#1e202c]">
              <span className="text-[7.5px] font-semibold text-zinc-300 truncate block">
                {p.name}
              </span>
            </div>
          </button>
        );
      })}
    </div>
  );
}
