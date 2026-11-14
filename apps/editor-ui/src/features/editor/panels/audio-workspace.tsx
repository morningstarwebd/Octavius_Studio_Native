"use client";

/**
 * audio-workspace.tsx — Octavius Studio Audio Workstation
 *
 * Dedicated audio analysis, multitrack audio timeline, effects rack and mixing presentation.
 * Operates on the EXACT SAME underlying project state, clip instances, native effect commands,
 * and keyframe automation as the Edit Workspace.
 *
 * 4-zone layout (matching reference image):
 *   A. Far-left navigation rail (workspace switcher, global actions)
 *   B. Left sidebar (Media browser with bins, Audio Tools, Meters & Monitoring, History)
 *   C. Central workspace (Audio Analysis, Audio-only Timeline & Transport, Effect Category Bar,
 *                          Applied Effect Cards, Automation & Envelopes)
 *   D. Right sidebar (Effects Stack, Library, Settings, Master Bus, Bus Routing)
 */

import React, { useState } from "react";
import {
  ResizableHandle,
  ResizablePanel,
  ResizablePanelGroup,
} from "@/components/ui/resizable";
import type { SceneRef } from "../scene/scene.types";

import { NavRail } from "./audio-workspace/nav-rail";
import { LeftSidebar } from "./audio-workspace/left-sidebar";
import { AudioAnalysisStrip } from "./audio-workspace/audio-analysis-strip";
import { AudioTransportStrip } from "./audio-workspace/audio-transport-strip";
import Timeline from "../timeline/timeline";
import { CategoryNav, type EffectCategoryFilter } from "./audio-workspace/category-nav";
import { AppliedCardsStrip } from "./audio-workspace/applied-cards-strip";
import { AutomationStrip } from "./audio-workspace/automation-strip";
import { RightSidebar } from "./audio-workspace/right-sidebar";

export default function AudioWorkspace({
  sceneRef,
}: {
  sceneRef?: React.RefObject<SceneRef | null>;
}) {
  const [activeCategory, setActiveCategory] = useState<EffectCategoryFilter>("All");

  return (
    <div className="flex-1 min-h-0 flex bg-[#0A0C10] text-foreground overflow-hidden font-sans select-none">
      {/* ── ZONE A: FAR-LEFT NAVIGATION RAIL ─────────────────────────────── */}
      <NavRail />

      {/* ── MAIN WORKSPACE RESIZABLE PANELS ─────────────────────────────── */}
      <ResizablePanelGroup direction="horizontal" className="flex-1 min-h-0">
        {/* ── ZONE B: LEFT SIDEBAR ──────────────────────────────────────── */}
        <ResizablePanel
          id="audio-left-sidebar"
          order={1}
          defaultSize={17}
          minSize={14}
          maxSize={25}
          className="min-w-[260px] max-w-[340px]"
        >
          <LeftSidebar />
        </ResizablePanel>

        <ResizableHandle className="bg-border/40 w-px hover:bg-[#A78BFA]/50 transition-colors" />

        {/* ── ZONE C: CENTRAL WORKSPACE ─────────────────────────────────── */}
        <ResizablePanel
          id="audio-center-area"
          order={2}
          defaultSize={63}
          minSize={45}
          className="min-w-[650px] flex flex-col min-h-0 overflow-hidden bg-[#0C0E14]"
        >
          <div className="flex-1 min-h-0 flex flex-col overflow-hidden">
            {/* 1. Audio Analysis Top Strip */}
            <AudioAnalysisStrip />

            {/* 2. Compact Transport Strip */}
            <AudioTransportStrip />

            {/* 3. Audio-only Timeline (real tracks, clips, waveforms, editing) */}
            <div className="flex-[2.2] min-h-[140px] max-h-[38%] border-b border-border/40 flex flex-col overflow-hidden">
              <Timeline audioOnly />
            </div>

            {/* 4. Effect Category Navigation Strip */}
            <CategoryNav
              activeCategory={activeCategory}
              onSelectCategory={setActiveCategory}
            />

            {/* 5. Applied Audio Effect Cards */}
            <AppliedCardsStrip activeCategory={activeCategory} />

            {/* 6. Automation & Envelopes Bottom Strip */}
            <AutomationStrip />
          </div>
        </ResizablePanel>

        <ResizableHandle className="bg-border/40 w-px hover:bg-[#A78BFA]/50 transition-colors" />

        {/* ── ZONE D: RIGHT SIDEBAR ─────────────────────────────────────── */}
        <ResizablePanel
          id="audio-right-sidebar"
          order={3}
          defaultSize={20}
          minSize={16}
          maxSize={30}
          className="min-w-[280px] max-w-[380px]"
        >
          <RightSidebar />
        </ResizablePanel>
      </ResizablePanelGroup>
    </div>
  );
}
