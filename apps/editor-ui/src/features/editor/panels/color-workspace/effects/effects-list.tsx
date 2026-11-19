"use client";

import React, { useState } from "react";
import { Eye, EyeOff, GripVertical, Lock, Search } from "lucide-react";
import { cn } from "@/lib/utils";

interface EffectItem {
  id: string;
  name: string;
  enabled: boolean;
  locked?: boolean;
}

const INITIAL_EFFECTS: EffectItem[] = [
  { id: "lumetri", name: "Lumetri Color", enabled: true },
  { id: "color_balance", name: "Color Balance", enabled: true },
  { id: "brightness_contrast", name: "Brightness & Contrast", enabled: true },
  { id: "saturation", name: "Saturation", enabled: true },
  { id: "film_grain", name: "Film Grain", enabled: true },
  { id: "vignette", name: "Vignette", enabled: true },
  { id: "sharpen", name: "Sharpen", enabled: true },
  { id: "lens_distortion", name: "Lens Distortion", enabled: true },
  { id: "chromatic_aberration", name: "Chromatic Aberration", enabled: true },
  { id: "glow", name: "Glow", enabled: true },
  { id: "dehaze", name: "Dehaze", enabled: true },
];

export function EffectsList() {
  const [effects, setEffects] = useState<EffectItem[]>(INITIAL_EFFECTS);
  const [query, setQuery] = useState("");

  const toggleEffect = (id: string) => {
    setEffects((prev) =>
      prev.map((e) => (e.id === id ? { ...e, enabled: !e.enabled } : e))
    );
  };

  const filtered = effects.filter((e) =>
    e.name.toLowerCase().includes(query.toLowerCase())
  );

  return (
    <div className="flex-1 flex flex-col min-h-0">
      {/* Search Bar */}
      <div className="p-1.5 border-b border-[#23252b] bg-[#101116]">
        <div className="flex items-center px-2 py-1 rounded bg-[#171821] border border-[#2b2e3a] gap-1.5">
          <Search className="w-3 h-3 text-zinc-400" />
          <input
            type="text"
            placeholder="Search effects... (Ctrl+/)"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            className="flex-1 bg-transparent text-[9.5px] text-zinc-200 placeholder:text-zinc-500 outline-none"
          />
        </div>
      </div>

      {/* Applied Effects List */}
      <div className="flex-1 overflow-y-auto no-scrollbar p-1.5 flex flex-col gap-1">
        {filtered.map((effect) => (
          <div
            key={effect.id}
            className={cn(
              "flex items-center justify-between px-2 py-1 rounded border transition-colors",
              effect.enabled
                ? "bg-[#14161f] border-[#252836] text-zinc-200"
                : "bg-[#0e0f14] border-[#1d1e26] text-zinc-500 opacity-60"
            )}
          >
            <div className="flex items-center gap-1.5 min-w-0">
              <span className="px-1 py-0.2 rounded text-[7.5px] font-bold bg-[#9333ea] text-white tracking-wider flex-shrink-0">
                FX
              </span>
              <span className="text-[9.5px] font-medium truncate">
                {effect.name}
              </span>
            </div>

            <div className="flex items-center gap-1.5 flex-shrink-0 text-zinc-400">
              <button
                onClick={() => toggleEffect(effect.id)}
                className="hover:text-zinc-100 transition-colors p-0.5"
                title={effect.enabled ? "Disable Effect" : "Enable Effect"}
              >
                {effect.enabled ? (
                  <Eye className="w-3 h-3 text-zinc-300" />
                ) : (
                  <EyeOff className="w-3 h-3 text-zinc-600" />
                )}
              </button>
              <GripVertical className="w-3 h-3 text-zinc-600 cursor-grab" />
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}
