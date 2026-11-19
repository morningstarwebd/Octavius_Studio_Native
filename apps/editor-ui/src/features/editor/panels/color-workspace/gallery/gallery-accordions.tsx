"use client";

import React, { useState } from "react";
import { ChevronRight, MoreHorizontal } from "lucide-react";
import { cn } from "@/lib/utils";

interface ProfileItem {
  id: string;
  name: string;
  sub: string;
  grad: string;
}

const PROFILES: ProfileItem[] = [
  { id: "arri", name: "ARRI LogC", sub: "LogC3", grad: "from-[#292524] to-[#1c1917]" },
  { id: "red", name: "RED IPP2", sub: "IPP2", grad: "from-[#450a0a] to-[#1f0505]" },
  { id: "sony", name: "Sony S-Log3", sub: "S-Gamut3", grad: "from-[#172554] to-[#0a1128]" },
  { id: "rec709", name: "Rec.709", sub: "BT.709", grad: "from-[#14532d] to-[#071c10]" },
];

export function GalleryAccordions() {
  const [openPowerGrades, setOpenPowerGrades] = useState(true);
  const [openLooks, setOpenLooks] = useState(false);
  const [activeProfile, setActiveProfile] = useState("arri");

  return (
    <div className="flex-1 flex flex-col overflow-y-auto no-scrollbar px-2 py-1 gap-1 text-[9px] text-zinc-300">
      {/* PowerGrades */}
      <div className="border border-[#222530] rounded bg-[#13141b] overflow-hidden">
        <button
          onClick={() => setOpenPowerGrades(!openPowerGrades)}
          className="w-full flex items-center justify-between px-2 py-1 hover:bg-[#1a1c26] transition-colors"
        >
          <div className="flex items-center gap-1.5 font-medium">
            <ChevronRight className={cn("w-3 h-3 text-zinc-400 transition-transform", openPowerGrades && "rotate-90")} />
            <span>PowerGrades (12)</span>
          </div>
          <MoreHorizontal className="w-3 h-3 text-zinc-500 hover:text-zinc-300" />
        </button>

        {openPowerGrades && (
          <div className="px-2 py-1 flex flex-col gap-1 border-t border-[#1d202b] bg-[#0f1015]">
            {["Commercial Pop", "Film 2383 D60", "Bleach Bypass", "Vintage Kodachrome"].map((grade) => (
              <div key={grade} className="flex items-center justify-between py-0.5 px-1 rounded hover:bg-[#1c1e29] cursor-pointer text-zinc-400 hover:text-zinc-200">
                <span>{grade}</span>
                <span className="text-[7.5px] font-mono text-zinc-600">.drx</span>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Looks Library */}
      <div className="border border-[#222530] rounded bg-[#13141b] overflow-hidden">
        <button
          onClick={() => setOpenLooks(!openLooks)}
          className="w-full flex items-center justify-between px-2 py-1 hover:bg-[#1a1c26] transition-colors"
        >
          <div className="flex items-center gap-1.5 font-medium">
            <ChevronRight className={cn("w-3 h-3 text-zinc-400 transition-transform", openLooks && "rotate-90")} />
            <span>Looks Library (48)</span>
          </div>
          <MoreHorizontal className="w-3 h-3 text-zinc-500 hover:text-zinc-300" />
        </button>

        {openLooks && (
          <div className="px-2 py-1 flex flex-col gap-1 border-t border-[#1d202b] bg-[#0f1015]">
            {["Golden Hour Warmth", "Nordic Crisp", "Cyberpunk Neon", "Documentary Clean"].map((look) => (
              <div key={look} className="flex items-center justify-between py-0.5 px-1 rounded hover:bg-[#1c1e29] cursor-pointer text-zinc-400 hover:text-zinc-200">
                <span>{look}</span>
                <span className="text-[7.5px] font-mono text-zinc-600">3D LUT</span>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Film Emulation */}
      <div className="flex items-center justify-between px-2 py-1 border border-[#222530] rounded bg-[#13141b] hover:bg-[#1a1c26] cursor-pointer">
        <div className="flex items-center gap-1.5 font-medium">
          <ChevronRight className="w-3 h-3 text-zinc-400" />
          <span>Film Emulation</span>
        </div>
      </div>

      {/* Camera Profiles Section */}
      <div className="mt-1 flex flex-col gap-1">
        <div className="flex items-center justify-between px-0.5 text-[8.5px] text-zinc-400 font-medium">
          <span>Camera Profiles</span>
        </div>

        <div className="grid grid-cols-4 gap-1">
          {PROFILES.map((p) => {
            const isSelected = activeProfile === p.id;
            return (
              <button
                key={p.id}
                onClick={() => setActiveProfile(p.id)}
                className={cn(
                  "flex flex-col rounded p-1 text-left bg-gradient-to-b border transition-all",
                  p.grad,
                  isSelected ? "border-[#9333ea] ring-1 ring-[#9333ea]/60" : "border-[#2b2e3c] hover:border-zinc-500"
                )}
              >
                <span className="text-[7.5px] font-semibold text-zinc-200 truncate">{p.name}</span>
                <span className="text-[6.5px] font-mono text-zinc-400">{p.sub}</span>
              </button>
            );
          })}
        </div>
      </div>
    </div>
  );
}
