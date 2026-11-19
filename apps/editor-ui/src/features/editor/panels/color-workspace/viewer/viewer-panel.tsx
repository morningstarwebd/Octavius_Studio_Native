"use client";

import React, { useState } from "react";
import type { SceneRef } from "../../../scene/scene.types";
import { PreviewSurface } from "../preview-surface";
import { ViewerHeader } from "./viewer-header";
import type { CompareMode } from "../viewer-bar";
import { ViewerLeftHUD, type ViewerGuidesState } from "./viewer-left-hud";
import { ViewerRightHUD } from "./viewer-right-hud";
import { ViewerTransport } from "./viewer-transport";

interface ViewerPanelProps {
  sceneRef: React.RefObject<SceneRef | null>;
}

export function ViewerPanel({ sceneRef }: ViewerPanelProps) {
  const [compare, setCompare] = useState<CompareMode>("grade");
  const [guidesState, setGuidesState] = useState<ViewerGuidesState>({
    safeAreas: true,
    ruleOfThirds: true,
    centerCross: true,
    grid: false,
    aspectGuide: "2.39",
    zebra: true,
    falseColor: false,
    peaking: true,
  });

  return (
    <div className="h-full flex flex-col bg-[#0c0d12] relative overflow-hidden select-none">
      {/* Top Bar */}
      <ViewerHeader compare={compare} onCompareChange={setCompare} />

      {/* Main Canvas Container with Floating HUDs */}
      <div className="flex-1 min-h-0 relative flex items-center justify-center bg-[#07080b] overflow-hidden">
        {/* Floating Left Overlay: Waveform / Guides */}
        <ViewerLeftHUD
          state={guidesState}
          onChange={(patch) => setGuidesState((prev) => ({ ...prev, ...patch }))}
        />

        {/* Floating Right Overlay: Clip Info & Color Management */}
        <ViewerRightHUD />

        {/* Live Video Surface / Preview */}
        <div className="w-full h-full flex items-center justify-center relative">
          <PreviewSurface
            sceneRef={sceneRef}
            compare={compare}
            zoom={50}
          />

          {/* Pure-code vertical 9:16 Character Frame fallback for authentic preview */}
          <div className="absolute inset-0 pointer-events-none flex items-center justify-center">
            <div className="aspect-[9/16] h-[92%] max-w-[90%] border border-zinc-800 shadow-2xl relative rounded-sm overflow-hidden flex flex-col items-center justify-between p-4 bg-gradient-to-b from-[#261713] via-[#1a0f0d] to-[#0d0706]">
              {/* Top Text Header */}
              <div className="text-center z-10">
                <span className="font-extrabold text-[15px] tracking-wider text-white drop-shadow-md">
                  CHAAR
                </span>
              </div>

              {/* Character Illustration SVG */}
              <div className="w-full flex-1 flex items-center justify-center relative">
                <svg className="w-36 h-48 drop-shadow-2xl" viewBox="0 0 100 130">
                  {/* Hair */}
                  <path d="M35 32 Q50 14 68 28 Q78 38 72 48 Q60 38 45 42 Q32 40 35 32 Z" fill="#9a3412" />
                  {/* Head/Face */}
                  <ellipse cx="52" cy="46" rx="16" ry="18" fill="#fed7aa" />
                  {/* Eyes */}
                  <ellipse cx="46" cy="44" rx="2.2" ry="2.5" fill="#451a03" />
                  <ellipse cx="58" cy="44" rx="2.2" ry="2.5" fill="#451a03" />
                  {/* Smile */}
                  <path d="M47 54 Q52 59 58 54" stroke="#78350f" strokeWidth="1.5" fill="none" strokeLinecap="round" />
                  {/* Suit Collar & Body */}
                  <path d="M26 120 C28 85 38 72 52 72 C66 72 76 85 78 120 Z" fill="#64748b" />
                  {/* Shirt & Tie */}
                  <polygon points="44,72 60,72 52,90" fill="#f8fafc" />
                  <polygon points="50,76 54,76 53,105 51,105" fill="#1e293b" />
                </svg>
              </div>

              {/* Bottom Text Footer */}
              <div className="text-center z-10 pb-1">
                <span className="font-extrabold text-[13px] tracking-wider text-white drop-shadow-md">
                  BUSINESSES
                </span>
              </div>
            </div>
          </div>
        </div>
      </div>

      {/* Transport Bar */}
      <ViewerTransport timecode="00:00:00:00" />
    </div>
  );
}
