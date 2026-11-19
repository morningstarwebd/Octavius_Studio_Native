"use client";

import React, { useState } from "react";
import { cn } from "@/lib/utils";

interface StillItem {
  id: string;
  num: string;
  name: string;
  gradeColor: string;
  bgGrad: string;
}

const STILLS: StillItem[] = [
  { id: "01", num: "01", name: "Base", gradeColor: "#fb923c", bgGrad: "from-[#381c1c] to-[#1c1212]" },
  { id: "02", num: "02", name: "Warm", gradeColor: "#f59e0b", bgGrad: "from-[#45220c] to-[#241208]" },
  { id: "03", num: "03", name: "Cool", gradeColor: "#38bdf8", bgGrad: "from-[#0c2438] to-[#081420]" },
  { id: "04", num: "04", name: "Cinematic", gradeColor: "#a855f7", bgGrad: "from-[#2e1040] to-[#14081c]" },
  { id: "05", num: "05", name: "Teal & Orange", gradeColor: "#2dd4bf", bgGrad: "from-[#0f3434] to-[#2b170c]" },
  { id: "06", num: "06", name: "Moody", gradeColor: "#64748b", bgGrad: "from-[#1e222d] to-[#0c0d12]" },
];

export function GalleryStills({ onSelectStill }: { onSelectStill?: (id: string) => void }) {
  const [activeStill, setActiveStill] = useState<string>("01");

  return (
    <div className="flex flex-col gap-1.5 p-2 bg-[#101115]">
      <div className="flex items-center justify-between text-[9px] text-zinc-400 font-medium px-0.5">
        <span className="tracking-wider">STILLS (6)</span>
        <span className="text-[7.5px] text-zinc-500 uppercase">Double-click to apply</span>
      </div>

      {/* 3 columns x 2 rows Still cards matching reference image */}
      <div className="grid grid-cols-3 gap-1.5">
        {STILLS.map((still) => {
          const isSelected = activeStill === still.id;
          return (
            <button
              key={still.id}
              onClick={() => {
                setActiveStill(still.id);
                onSelectStill?.(still.id);
              }}
              className={cn(
                "group flex flex-col rounded bg-[#161820] border overflow-hidden transition-all text-left",
                isSelected
                  ? "border-[#9333ea] ring-1 ring-[#9333ea]/50 shadow-md"
                  : "border-[#252834] hover:border-zinc-500"
              )}
            >
              {/* Thumbnail preview of character */}
              <div className={cn("h-11 w-full relative flex items-center justify-center bg-gradient-to-b overflow-hidden", still.bgGrad)}>
                <span className="absolute top-0.5 right-1 text-[7px] font-mono text-zinc-400">
                  {still.num}
                </span>

                {/* Stylized face avatar silhouette with still grade */}
                <svg className="w-8 h-8 drop-shadow" viewBox="0 0 32 32">
                  <circle cx="16" cy="11" r="5.5" fill={still.gradeColor} opacity="0.9" />
                  <path d="M12 7 Q16 4 20 7 Q21 11 19 12 Q16 10 13 12 Z" fill="#78350f" />
                  <path d="M7 26 C7 18 11 17 16 17 C21 17 25 18 25 26 Z" fill="#3b4252" />
                  <path d="M13 17 L16 23 L19 17 Z" fill="#e5e9f0" />
                  <polygon points="15,19 17,19 16.5,24 15.5,24" fill="#991b1b" />
                </svg>
              </div>

              {/* Title footer */}
              <div className="px-1 py-0.5 bg-[#12131a] text-center border-t border-[#1d202b]">
                <span className="text-[8px] font-medium text-zinc-300 truncate block">
                  {still.num} {still.name}
                </span>
              </div>
            </button>
          );
        })}
      </div>
    </div>
  );
}
