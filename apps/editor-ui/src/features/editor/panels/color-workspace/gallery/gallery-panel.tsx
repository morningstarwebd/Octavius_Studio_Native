"use client";

import React, { useState } from "react";
import { cn } from "@/lib/utils";
import { GalleryStills, type StillGradeType } from "./gallery-stills";
import { GalleryAccordions } from "./gallery-accordions";

const GALLERY_TABS = ["Gallery", "LUTs", "Looks", "Presets", "Stills", "Versions"];

interface GalleryPanelProps {
  onApplyGrade?: (patch: Record<string, unknown>) => void;
}

export function GalleryPanel({ onApplyGrade }: GalleryPanelProps) {
  const [activeTab, setActiveTab] = useState("Gallery");

  const handleSelectStill = (grade: StillGradeType) => {
    if (!onApplyGrade) return;
    const presets: Record<StillGradeType, Record<string, unknown>> = {
      base: { temperature: 0, tint: 0, contrast: 0, saturation: 100, highlights: 0, shadows: 0, exposure: 0 },
      warm: { temperature: 25, tint: 5, contrast: 10, highlights: -5, shadows: 5 },
      cool: { temperature: -25, tint: -5, contrast: 5 },
      cinematic: { contrast: 35, blacks: -15, whites: 10, saturation: 110 },
      teal_orange: { temperature: 15, tint: -10, contrast: 20, saturation: 120 },
      moody: { contrast: 25, exposure: -0.5, saturation: 75, shadows: -20 },
    };
    onApplyGrade(presets[grade] || presets.base);
  };

  return (
    <div className="h-full flex flex-col bg-[#101115] border-r border-[#23252b] select-none overflow-hidden">
      {/* Top tabs */}
      <div className="flex items-center px-1.5 py-1 border-b border-[#23252b] bg-[#14151b] gap-1 overflow-x-auto no-scrollbar flex-shrink-0">
        {GALLERY_TABS.map((tab) => {
          const isActive = activeTab === tab;
          return (
            <button
              key={tab}
              onClick={() => setActiveTab(tab)}
              className={cn(
                "px-2 py-0.5 rounded text-[9.5px] font-medium transition-colors whitespace-nowrap",
                isActive
                  ? "bg-[#9333ea] text-white font-semibold"
                  : "text-zinc-400 hover:text-zinc-200 hover:bg-[#1f222c]"
              )}
            >
              {tab}
            </button>
          );
        })}
      </div>

      {/* Main content body */}
      <div className="flex-1 flex flex-col overflow-y-auto no-scrollbar">
        <GalleryStills onSelectStill={handleSelectStill} />
        <GalleryAccordions onApplyGrade={onApplyGrade} />
      </div>
    </div>
  );
}
