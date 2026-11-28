"use client";

import React, { useState } from "react";
import { Camera, ChevronRight, MoreHorizontal } from "@/components/shared/premium-lucide";
import { cn } from "@/lib/utils";
import { CameraProfileCards, CAMERA_PROFILES } from "./camera-profile-cards";

interface GalleryAccordionsProps {
  onApplyGrade?: (patch: Record<string, unknown>) => void;
}

export function GalleryAccordions({ onApplyGrade }: GalleryAccordionsProps) {
  const [openPowerGrades, setOpenPowerGrades] = useState(false);
  const [openLooks, setOpenLooks] = useState(false);
  const [openFilm, setOpenFilm] = useState(false);
  const [openCamera, setOpenCamera] = useState(true);
  const [activeProfile, setActiveProfile] = useState("arri");

  const handleSelectProfile = (id: string) => {
    setActiveProfile(id);
    if (!onApplyGrade) return;
    const profile = CAMERA_PROFILES.find((p) => p.id === id);
    if (!profile) return;
    const patches: Record<string, Record<string, unknown>> = {
      arri: { inputLUT: "ARRI LogC3 to Rec.709", contrast: 15, saturation: 105 },
      red: { inputLUT: "RED IPP2 Medium/Medium", contrast: 22, saturation: 112 },
      sony: { inputLUT: "Sony S-Log3 to Rec.709", contrast: 18, saturation: 108 },
      rec709: { inputLUT: "None (Standard Rec.709)", contrast: 0, saturation: 100 },
    };
    onApplyGrade(patches[id] || patches.rec709);
  };

  const handleApplyPowerGrade = (name: string) => {
    if (!onApplyGrade) return;
    const powerGrades: Record<string, Record<string, unknown>> = {
      "Commercial Pop": { contrast: 25, saturation: 120, highlights: 10, shadows: -10 },
      "Film 2383 D60": { inputLUT: "Film 2383 D60", temperature: 8, contrast: 20, saturation: 95 },
      "Bleach Bypass": { contrast: 42, saturation: 40, highlights: 15, shadows: -20 },
      "Vintage Kodachrome": { temperature: 15, tint: 5, contrast: 18, saturation: 110 },
    };
    onApplyGrade(powerGrades[name] || powerGrades["Commercial Pop"]);
  };

  const handleApplyLook = (name: string) => {
    if (!onApplyGrade) return;
    const looks: Record<string, Record<string, unknown>> = {
      "Golden Hour Warmth": { inputLUT: "Golden Hour Warmth", temperature: 28, tint: 6, saturation: 115 },
      "Nordic Crisp": { inputLUT: "Nordic Crisp", temperature: -16, contrast: 24, saturation: 92 },
      "Cyberpunk Neon": { inputLUT: "Cyberpunk Neon", temperature: -10, tint: 22, saturation: 140 },
      "Midnight Mystery": { contrast: 30, exposure: -0.6, saturation: 80, shadows: -15 },
      "Documentary Clean": { contrast: 8, saturation: 102, highlights: -5, shadows: 5 },
    };
    onApplyGrade(looks[name] || looks["Golden Hour Warmth"]);
  };

  const handleApplyFilm = (name: string) => {
    if (!onApplyGrade) return;
    const films: Record<string, Record<string, unknown>> = {
      "Kodak Vision3 500T": { inputLUT: "Kodak Vision3 500T", temperature: 6, contrast: 18, saturation: 104 },
      "Fuji Eterna 250D": { inputLUT: "Fuji Eterna 250D", temperature: -4, contrast: 12, saturation: 96 },
      "Ilford HP5 B&W": { saturation: 0, contrast: 36, highlights: 12, blacks: -18 },
    };
    onApplyGrade(films[name] || films["Kodak Vision3 500T"]);
  };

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
                onClick={() => handleApplyPowerGrade(grade)}
                className="flex items-center justify-between py-0.5 px-1 rounded hover:bg-[#1c1e29] cursor-pointer text-zinc-400 hover:text-zinc-200 transition-colors"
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
            {["Golden Hour Warmth", "Nordic Crisp", "Cyberpunk Neon", "Midnight Mystery", "Documentary Clean"].map((look) => (
              <div
                key={look}
                onClick={() => handleApplyLook(look)}
                className="flex items-center justify-between py-0.5 px-1 rounded hover:bg-[#1c1e29] cursor-pointer text-zinc-400 hover:text-zinc-200 transition-colors"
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
          <MoreHorizontal className="w-3 h-3 text-zinc-500 hover:text-zinc-300" />
        </button>

        {openFilm && (
          <div className="px-2 py-1 flex flex-col gap-0.5 border-t border-[#1d202b] bg-[#0e0f14]">
            {["Kodak Vision3 500T", "Fuji Eterna 250D", "Ilford HP5 B&W"].map((film) => (
              <div
                key={film}
                onClick={() => handleApplyFilm(film)}
                className="flex items-center justify-between py-0.5 px-1 rounded hover:bg-[#1c1e29] cursor-pointer text-zinc-400 hover:text-zinc-200 transition-colors"
              >
                <span>{film}</span>
                <span className="text-[7px] font-mono text-zinc-600">Preset</span>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* 4. Camera Profiles Header */}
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
          onSelect={handleSelectProfile}
        />
      )}
    </div>
  );
}
