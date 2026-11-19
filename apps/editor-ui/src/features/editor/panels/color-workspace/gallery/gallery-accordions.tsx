"use client";

import React, { useState } from "react";
import { Camera, ChevronRight, MoreHorizontal } from "lucide-react";
import { cn } from "@/lib/utils";
import { CameraProfileCards } from "./camera-profile-cards";

export function GalleryAccordions() {
  const [openPowerGrades, setOpenPowerGrades] = useState(false);
  const [openLooks, setOpenLooks] = useState(false);
  const [openFilm, setOpenFilm] = useState(false);
  const [openCamera, setOpenCamera] = useState(true);
  const [activeProfile, setActiveProfile] = useState("arri");

  return (
    <div className="flex-1 flex flex-col px-2 py-1 gap-1 text-[8.5px] text-zinc-300 overflow-y-auto no-scrollbar">
      {/* 1. PowerGrades (12) */}
      <div className="border border-[#222532] rounded bg-[#13141b] overflow-hidden">
        <button
          onClick={() => setOpenPowerGrades(!openPowerGrades)}
          className="w-full flex items-center justify-between px-2 py-1 hover:bg-[#1a1c26] transition-colors"
        >
          <div className="flex items-center gap-1.5 font-medium">
            <ChevronRight
              className={cn(
                "w-3 h-3 text-zinc-400 transition-transform",
                openPowerGrades && "rotate-90"
              )}
            />
            <span>PowerGrades (12)</span>
          </div>
          <MoreHorizontal className="w-3 h-3 text-zinc-500 hover:text-zinc-300" />
        </button>

        {openPowerGrades && (
          <div className="px-2 py-1 flex flex-col gap-0.5 border-t border-[#1d202b] bg-[#0e0f14]">
            {["Commercial Pop", "Film 2383 D60", "Bleach Bypass", "Vintage Kodachrome"].map((grade) => (
              <div
                key={grade}
                className="flex items-center justify-between py-0.5 px-1 rounded hover:bg-[#1c1e29] cursor-pointer text-zinc-400 hover:text-zinc-200"
              >
                <span>{grade}</span>
                <span className="text-[7px] font-mono text-zinc-600">.drx</span>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* 2. Looks Library (48) */}
      <div className="border border-[#222532] rounded bg-[#13141b] overflow-hidden">
        <button
          onClick={() => setOpenLooks(!openLooks)}
          className="w-full flex items-center justify-between px-2 py-1 hover:bg-[#1a1c26] transition-colors"
        >
          <div className="flex items-center gap-1.5 font-medium">
            <ChevronRight
              className={cn(
                "w-3 h-3 text-zinc-400 transition-transform",
                openLooks && "rotate-90"
              )}
            />
            <span>Looks Library (48)</span>
          </div>
          <MoreHorizontal className="w-3 h-3 text-zinc-500 hover:text-zinc-300" />
        </button>

        {openLooks && (
          <div className="px-2 py-1 flex flex-col gap-0.5 border-t border-[#1d202b] bg-[#0e0f14]">
            {["Golden Hour Warmth", "Nordic Crisp", "Cyberpunk Neon", "Documentary Clean"].map((look) => (
              <div
                key={look}
                className="flex items-center justify-between py-0.5 px-1 rounded hover:bg-[#1c1e29] cursor-pointer text-zinc-400 hover:text-zinc-200"
              >
                <span>{look}</span>
                <span className="text-[7px] font-mono text-zinc-600">3D LUT</span>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* 3. Film Emulation */}
      <div className="border border-[#222532] rounded bg-[#13141b] overflow-hidden">
        <button
          onClick={() => setOpenFilm(!openFilm)}
          className="w-full flex items-center justify-between px-2 py-1 hover:bg-[#1a1c26] transition-colors"
        >
          <div className="flex items-center gap-1.5 font-medium">
            <ChevronRight
              className={cn(
                "w-3 h-3 text-zinc-400 transition-transform",
                openFilm && "rotate-90"
              )}
            />
            <span>Film Emulation</span>
          </div>
        </button>

        {openFilm && (
          <div className="px-2 py-1 flex flex-col gap-0.5 border-t border-[#1d202b] bg-[#0e0f14]">
            {["Kodak Vision3 500T", "Fuji Eterna 250D", "Ilford HP5 B&W"].map((film) => (
              <div
                key={film}
                className="flex items-center justify-between py-0.5 px-1 rounded hover:bg-[#1c1e29] cursor-pointer text-zinc-400 hover:text-zinc-200"
              >
                <span>{film}</span>
                <span className="text-[7px] font-mono text-zinc-600">Preset</span>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* 4. Camera Profiles Header with Camera Icon */}
      <div className="border border-[#222532] rounded bg-[#13141b] overflow-hidden mt-0.5">
        <button
          onClick={() => setOpenCamera(!openCamera)}
          className="w-full flex items-center justify-between px-2 py-1 hover:bg-[#1a1c26] transition-colors"
        >
          <div className="flex items-center gap-1.5 font-medium">
            <ChevronRight
              className={cn(
                "w-3 h-3 text-zinc-400 transition-transform",
                openCamera && "rotate-90"
              )}
            />
            <span>Camera Profiles</span>
          </div>
          <Camera className="w-3 h-3 text-zinc-500 hover:text-zinc-300" />
        </button>
      </div>

      {/* 4 Camera Profile Cards matching reference */}
      {openCamera && (
        <CameraProfileCards
          activeProfile={activeProfile}
          onSelect={setActiveProfile}
        />
      )}
    </div>
  );
}
