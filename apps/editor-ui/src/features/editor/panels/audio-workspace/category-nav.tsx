"use client";

import React from "react";
import { cn } from "@/lib/utils";
import type { AudioEffectCategory } from "../../data/audio-effects";
import { AUDIO_CATEGORY_LABELS } from "../../data/audio-effects";

/**
 * Category navigation mapped to the REAL registry taxonomy
 * (data/audio-effects). "All" shows everything applied. Selecting a category
 * filters the cards to applied effects in that registry category — it never
 * fabricates a card.
 */
const CATEGORY_ORDER: (AudioEffectCategory | "All")[] = [
  "All",
  "volume",
  "eq",
  "dynamics",
  "cleanup",
  "spatial",
  "time-pitch",
  "creative",
  "analysis",
];

export type EffectCategoryFilter = (typeof CATEGORY_ORDER)[number];

interface CategoryNavProps {
  activeCategory: EffectCategoryFilter;
  onSelectCategory: (cat: EffectCategoryFilter) => void;
}

export function CategoryNav({ activeCategory, onSelectCategory }: CategoryNavProps) {
  return (
    <div className="h-7 px-2.5 flex items-center border-b border-border/30 bg-[#0E1015] select-none shrink-0 overflow-x-auto whitespace-nowrap scrollbar-none gap-1">
      {CATEGORY_ORDER.map((cat) => {
        const isActive = activeCategory === cat;
        const label = cat === "All" ? "All" : AUDIO_CATEGORY_LABELS[cat];
        return (
          <button
            key={cat}
            onClick={() => onSelectCategory(cat)}
            className={cn(
              "px-2.5 py-0.5 rounded text-[9.5px] font-medium transition-colors flex items-center gap-1 flex-none",
              isActive
                ? "bg-[#A78BFA]/20 text-[#A78BFA] border border-[#A78BFA]/40 shadow-[0_0_6px_rgba(155,115,255,0.2)] font-semibold"
                : "text-muted-foreground hover:text-foreground hover:bg-white/5 border border-transparent",
            )}
          >
            {label}
          </button>
        );
      })}
    </div>
  );
}
