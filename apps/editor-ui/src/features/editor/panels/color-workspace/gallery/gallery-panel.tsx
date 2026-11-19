"use client";

import React, { useState } from "react";
import { cn } from "@/lib/utils";
import { GalleryStills } from "./gallery-stills";
import { GalleryAccordions } from "./gallery-accordions";

const GALLERY_TABS = ["Gallery", "LUTs", "Looks", "Presets", "Stills", "Versions"];

export function GalleryPanel() {
  const [activeTab, setActiveTab] = useState("Gallery");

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
        <GalleryStills />
        <GalleryAccordions />
      </div>
    </div>
  );
}
