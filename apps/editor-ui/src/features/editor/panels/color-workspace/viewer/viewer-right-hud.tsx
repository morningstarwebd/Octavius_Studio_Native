"use client";

import React, { useState } from "react";
import { Check } from "lucide-react";
import { cn } from "@/lib/utils";

const RIGHT_TABS = ["Clip", "Info", "Metadata", "Analysis"];

export function ViewerRightHUD() {
  const [activeTab, setActiveTab] = useState("Clip");
  const [inputCS, setInputCS] = useState("Rec.709");
  const [workingCS, setWorkingCS] = useState("ACEScg");
  const [outputCS, setOutputCS] = useState("Rec.709");
  const [gamutMapping, setGamutMapping] = useState(true);

  return (
    <div className="absolute top-2 right-2 z-20 w-[170px] bg-[#12131bf2] border border-[#2b2e3d] rounded backdrop-blur-md p-2 flex flex-col gap-1.5 shadow-2xl text-[9px] text-zinc-300 pointer-events-auto">
      {/* Top Segmented Tabs */}
      <div className="flex items-center justify-between bg-[#191a24] p-0.5 rounded border border-[#282a38]">
        {RIGHT_TABS.map((tab) => {
          const isActive = activeTab === tab;
          return (
            <button
              key={tab}
              onClick={() => setActiveTab(tab)}
              className={cn(
                "flex-1 py-0.5 text-center rounded-[2px] text-[8px] font-medium transition-colors",
                isActive
                  ? "bg-[#9333ea] text-white font-semibold shadow"
                  : "text-zinc-400 hover:text-zinc-200"
              )}
            >
              {tab}
            </button>
          );
        })}
      </div>

      {/* Clip Specifications */}
      <div className="flex flex-col gap-0.8 py-0.5 border-b border-[#252836] text-[8.5px]">
        {[
          { label: "Resolution", val: "1080 x 1920" },
          { label: "Frame Rate", val: "24.000 fps" },
          { label: "Duration", val: "00:00:09:00" },
          { label: "Codec", val: "H.264" },
          { label: "Color Space", val: "Rec.709" },
          { label: "Gamma", val: "2.4" },
          { label: "Bit Depth", val: "8-bit" },
        ].map((row) => (
          <div key={row.label} className="flex items-center justify-between">
            <span className="text-zinc-400">{row.label}</span>
            <span className="font-mono text-zinc-200">{row.val}</span>
          </div>
        ))}
      </div>

      {/* Color Management Section */}
      <div className="flex flex-col gap-1">
        <span className="text-[8px] font-semibold tracking-wider text-zinc-400 uppercase">
          Color Management
        </span>

        <div className="flex items-center justify-between text-[8px]">
          <span className="text-zinc-400">Input</span>
          <select
            value={inputCS}
            onChange={(e) => setInputCS(e.target.value)}
            className="bg-[#191a24] border border-[#2b2e3c] rounded px-1 py-0.2 text-[8px] text-zinc-200 outline-none"
          >
            <option value="Rec.709">Rec.709</option>
            <option value="ARRI LogC3">ARRI LogC3</option>
            <option value="RED LogFilm">RED LogFilm</option>
            <option value="Sony S-Log3">Sony S-Log3</option>
          </select>
        </div>

        <div className="flex items-center justify-between text-[8px]">
          <span className="text-zinc-400">Working</span>
          <select
            value={workingCS}
            onChange={(e) => setWorkingCS(e.target.value)}
            className="bg-[#191a24] border border-[#2b2e3c] rounded px-1 py-0.2 text-[8px] text-zinc-200 outline-none"
          >
            <option value="ACEScg">ACEScg</option>
            <option value="ACEScc">ACEScc</option>
            <option value="DaVinci Wide Gamut">DaVinci Wide Gamut</option>
            <option value="Rec.709">Rec.709</option>
          </select>
        </div>

        <div className="flex items-center justify-between text-[8px]">
          <span className="text-zinc-400">Output</span>
          <select
            value={outputCS}
            onChange={(e) => setOutputCS(e.target.value)}
            className="bg-[#191a24] border border-[#2b2e3c] rounded px-1 py-0.2 text-[8px] text-zinc-200 outline-none"
          >
            <option value="Rec.709">Rec.709</option>
            <option value="sRGB">sRGB</option>
            <option value="P3-D65">P3-D65</option>
            <option value="Rec.2020">Rec.2020</option>
          </select>
        </div>

        <div className="flex items-center justify-between pt-1">
          <label className="flex items-center gap-1.5 cursor-pointer">
            <button
              type="button"
              onClick={() => setGamutMapping(!gamutMapping)}
              className={cn(
                "w-3 h-3 rounded-[2px] flex items-center justify-center border transition-colors",
                gamutMapping
                  ? "bg-[#9333ea] border-[#9333ea] text-white"
                  : "border-[#3b3e4f] bg-[#191b24]"
              )}
            >
              {gamutMapping && <Check className="w-2.5 h-2.5 stroke-[3]" />}
            </button>
            <span className="text-[8px] text-zinc-300">Gamut Mapping</span>
          </label>

          <button className="px-1.5 py-0.5 rounded bg-[#1c1d28] border border-[#2c2f3f] text-[7.5px] font-mono text-zinc-300 hover:text-white">
            OCIO...
          </button>
        </div>
      </div>
    </div>
  );
}
