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
        </div>
      </div>

      {/* Transport Bar */}
      <ViewerTransport timecode="00:00:00:00" />
    </div>
  );
}
