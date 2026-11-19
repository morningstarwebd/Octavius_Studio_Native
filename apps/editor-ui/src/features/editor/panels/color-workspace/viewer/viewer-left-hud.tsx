"use client";

import React from "react";
import { Check } from "lucide-react";
import { cn } from "@/lib/utils";

export interface ViewerGuidesState {
  safeAreas: boolean;
  ruleOfThirds: boolean;
  centerCross: boolean;
  grid: boolean;
  aspectGuide: string;
  zebra: boolean;
  falseColor: boolean;
  peaking: boolean;
}

interface ViewerLeftHUDProps {
  state: ViewerGuidesState;
  onChange: (patch: Partial<ViewerGuidesState>) => void;
}

export function ViewerLeftHUD({ state, onChange }: ViewerLeftHUDProps) {
  return (
    <div className="absolute top-2 left-2 z-20 w-[155px] bg-[#12131bf2] border border-[#2b2e3d] rounded backdrop-blur-md p-2 flex flex-col gap-1.5 shadow-2xl text-[9px] text-zinc-300 pointer-events-auto">
      {/* HUD Header */}
      <div className="flex items-center justify-between pb-1 border-b border-[#252836]">
        <span className="font-semibold text-zinc-200">Waveform Overlay</span>
        <span className="text-[7.5px] px-1 py-0.2 rounded bg-purple-900/60 text-purple-300 font-mono">
          HUD
        </span>
      </div>

      {/* Guide Checkboxes */}
      <div className="flex flex-col gap-1">
        {[
          { key: "safeAreas", label: "Safe Areas" },
          { key: "ruleOfThirds", label: "Rule of Thirds" },
          { key: "centerCross", label: "Center Cross" },
          { key: "grid", label: "Grid (16x9)" },
        ].map((item) => {
          const isChecked = Boolean(state[item.key as keyof ViewerGuidesState]);
          return (
            <label
              key={item.key}
              className="flex items-center gap-1.5 cursor-pointer hover:text-white transition-colors"
            >
              <button
                type="button"
                onClick={() => onChange({ [item.key]: !isChecked })}
                className={cn(
                  "w-3 h-3 rounded-[2px] flex items-center justify-center border transition-colors",
                  isChecked
                    ? "bg-[#9333ea] border-[#9333ea] text-white"
                    : "border-[#3b3e4f] bg-[#191b24]"
                )}
              >
                {isChecked && <Check className="w-2.5 h-2.5 stroke-[3]" />}
              </button>
              <span>{item.label}</span>
            </label>
          );
        })}
      </div>

      {/* Aspect Guides Dropdown */}
      <div className="flex flex-col gap-0.5 mt-0.5">
        <span className="text-[8px] text-zinc-400">Aspect Guides</span>
        <select
          value={state.aspectGuide}
          onChange={(e) => onChange({ aspectGuide: e.target.value })}
          className="bg-[#1a1c26] border border-[#2e3142] rounded px-1 py-0.5 text-[8.5px] text-zinc-200 outline-none"
        >
          <option value="2.39">Anamorphic (2.39:1)</option>
          <option value="16:9">16:9 Broadcast</option>
          <option value="9:16">9:16 Vertical Reel</option>
          <option value="1:1">1:1 Square</option>
        </select>
      </div>

      {/* Toggles: Zebra, False Color, Peaking */}
      <div className="flex flex-col gap-1 mt-0.5 pt-1 border-t border-[#252836]">
        {[
          { key: "zebra", label: "Zebra (≥ 95%)" },
          { key: "falseColor", label: "False Color" },
          { key: "peaking", label: "Peaking" },
        ].map((toggle) => {
          const isOn = Boolean(state[toggle.key as keyof ViewerGuidesState]);
          return (
            <div
              key={toggle.key}
              className="flex items-center justify-between cursor-pointer"
              onClick={() => onChange({ [toggle.key]: !isOn })}
            >
              <span className="text-zinc-300">{toggle.label}</span>
              <div
                className={cn(
                  "w-5 h-2.5 rounded-full transition-colors relative p-0.5",
                  isOn ? "bg-[#9333ea]" : "bg-[#252836]"
                )}
              >
                <div
                  className={cn(
                    "w-1.5 h-1.5 rounded-full bg-white transition-transform",
                    isOn ? "translate-x-2.5" : "translate-x-0"
                  )}
                />
              </div>
            </div>
          );
        })}
      </div>

      {/* Bottom Sparkline Waveform */}
      <div className="h-6 w-full flex items-end gap-0.5 pt-1 border-t border-[#252836]">
        {[18, 32, 45, 60, 48, 70, 85, 90, 65, 50, 75, 95, 60, 40, 30, 20].map(
          (val, i) => (
            <div
              key={i}
              className="flex-1 rounded-t-sm bg-gradient-to-t from-purple-600 via-indigo-500 to-cyan-400 opacity-80"
              style={{ height: `${val}%` }}
            />
          )
        )}
      </div>
    </div>
  );
}
