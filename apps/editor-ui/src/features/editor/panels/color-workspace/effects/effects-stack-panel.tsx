"use client";

import React, { useState } from "react";
import { cn } from "@/lib/utils";
import { EffectsList } from "./effects-list";
import { LayerStack } from "./layer-stack";

const EFFECT_TABS = ["Effects Stack", "Library", "Settings"];

export function EffectsStackPanel() {
  const [activeTab, setActiveTab] = useState("Effects Stack");

  return (
    <div className="h-full flex flex-col bg-[#101115] border-l border-[#23252b] select-none overflow-hidden">
      {/* Top tabs */}
      <div className="flex items-center px-1.5 py-1 border-b border-[#23252b] bg-[#14151b] gap-1 flex-shrink-0">
        {EFFECT_TABS.map((tab) => {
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

      {/* Main Content */}
      <div className="flex-1 flex flex-col min-h-0 overflow-hidden">
        <EffectsList />
        <LayerStack />
      </div>
    </div>
  );
}
