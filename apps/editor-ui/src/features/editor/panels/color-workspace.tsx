"use client";

/**
 * color-workspace.tsx — Professional DaVinci Resolve-Style Color Workspace
 *
 * 100% faithful pure-code replica of NLE Color Page:
 *   - Far-Left: Slim vertical tool rail
 *   - Tier 1 (Top): Gallery, Center Viewer, 6-Up Live Scopes, Effects Stack
 *   - Tier 2 (Middle): Multi-track Mini Timeline (V2, V1 filmstrip, A1 waveform, playhead)
 *   - Tier 3 (Bottom): Tool category tabs, 7 Horizontal tool cards, Bottom Keyframe Spline Dock
 */

import React, { useState } from "react";
import {
  ResizableHandle,
  ResizablePanel,
  ResizablePanelGroup,
} from "@/components/ui/resizable";
import { cn } from "@/lib/utils";

import { useEngineSelector } from "../engine/engine-provider";
import { selectActiveClip, selectSelection } from "../engine/selectors";
import type { Clip } from "../engine/engine-core";
import type { SceneRef } from "../scene/scene.types";

import { ToolRail, type ColorToolId } from "./color-workspace/tool-rail";
import { GalleryPanel } from "./color-workspace/gallery/gallery-panel";
import { ViewerPanel } from "./color-workspace/viewer/viewer-panel";
import { ScopesGrid6Up } from "./color-workspace/scopes/scopes-grid-6up";
import { EffectsStackPanel } from "./color-workspace/effects/effects-stack-panel";
import { MiniTimeline } from "./color-workspace/timeline/mini-timeline";
import { HorizontalToolStrip } from "./color-workspace/tools/horizontal-tool-strip";
import { BottomKeyframeDock } from "./color-workspace/dock/bottom-keyframe-dock";
import { useLumetriBridge } from "./color-workspace/grading-bridge";

const COLOR_TABS = [
  "Primary",
  "Log",
  "Wheels",
  "Curves",
  "Color Match",
  "LUT",
  "Creative",
  "Qualifier",
  "Mask",
  "Window",
  "Tracking",
  "Stabilize",
  "Grain",
  "Lens",
  "Transform",
  "Color Space",
  "ACES",
  "Look Dev",
];

export default function ColorWorkspace({
  sceneRef,
}: {
  sceneRef: React.RefObject<SceneRef | null>;
}) {
  // Select only the active clip (never the whole `clips` map) so edits to
  // unrelated clips never re-render ColorWorkspace.
  const activeClip = useEngineSelector((s) => {
    const active = selectActiveClip(s);
    if (active) return active;
    const sel = selectSelection(s);
    const clips = (s as { clips?: Record<string, Clip> }).clips;
    return sel.length > 0 && clips ? (clips[sel[0]] ?? null) : null;
  });

  const [activeRailTool, setActiveRailTool] = useState<ColorToolId>("wheels");
  const [activeBottomTab, setActiveBottomTab] = useState<string>("Primary");

  const bridge = useLumetriBridge(activeClip?.id ?? null);

  return (
    <div className="flex-1 min-h-0 h-full w-full flex bg-[#0c0d12] text-zinc-300 font-sans select-none overflow-hidden">
      {/* ─────────────────────────────────────────────────────────────
          FAR-LEFT VERTICAL ICON DOCK
      ───────────────────────────────────────────────────────────── */}
      <ToolRail active={activeRailTool} onChange={setActiveRailTool} />

      {/* ─────────────────────────────────────────────────────────────
          MAIN WORKSPACE CANVAS (3 TIERS)
      ───────────────────────────────────────────────────────────── */}
      <div className="flex-1 flex flex-col min-w-0 h-full overflow-hidden">
        {/* =========================================================
            TIER 1: TOP 4 PANELS (Gallery, Viewer, Scopes, Effects)
        ========================================================= */}
        <div className="flex-1 min-h-0 flex overflow-hidden">
          <ResizablePanelGroup direction="horizontal" className="h-full w-full">
            {/* Column 1: Gallery / Stills / PowerGrades */}
            <ResizablePanel
              id="color-gallery"
              order={1}
              defaultSize={18}
              minSize={14}
              maxSize={26}
            >
              <GalleryPanel
                onApplyGrade={(patch) => {
                  Object.entries(patch).forEach(([k, v]) => bridge.onUpdate(k, v));
                }}
              />
            </ResizablePanel>

            <ResizableHandle className="bg-[#23252b] w-[1px]" withHandle />

            {/* Column 2: Center Viewer with Overlays & Transport */}
            <ResizablePanel
              id="color-viewer"
              order={2}
              defaultSize={42}
              minSize={28}
            >
              <ViewerPanel sceneRef={sceneRef} />
            </ResizablePanel>

            <ResizableHandle className="bg-[#23252b] w-[1px]" withHandle />

            {/* Column 3: 6-Up Video Scopes */}
            <ResizablePanel
              id="color-scopes"
              order={3}
              defaultSize={22}
              minSize={16}
            >
              <ScopesGrid6Up />
            </ResizablePanel>

            <ResizableHandle className="bg-[#23252b] w-[1px]" withHandle />

            {/* Column 4: Effects Stack & Layer Stack */}
            <ResizablePanel
              id="color-effects-stack"
              order={4}
              defaultSize={18}
              minSize={14}
              maxSize={26}
            >
              <EffectsStackPanel />
            </ResizablePanel>
          </ResizablePanelGroup>
        </div>

        {/* =========================================================
            TIER 2: MIDDLE MULTI-TRACK MINI TIMELINE
        ========================================================= */}
        <div className="h-[62px] flex-shrink-0">
          <MiniTimeline />
        </div>

        {/* =========================================================
            TIER 3: BOTTOM COLOR GRADING TOOLS & KEYFRAME DOCK
        ========================================================= */}
        <div className="flex-shrink-0 flex flex-col bg-[#101116] border-t border-[#23252b]">
          {/* Top Tool Navigation Tabs */}
          <div className="h-6 flex items-center px-2 bg-[#14151c] border-b border-[#20222a] gap-1 overflow-x-auto no-scrollbar">
            {COLOR_TABS.map((tab) => {
              const isActive = activeBottomTab === tab;
              return (
                <button
                  key={tab}
                  onClick={() => setActiveBottomTab(tab)}
                  className={cn(
                    "px-2 py-0.5 rounded text-[9px] font-medium whitespace-nowrap transition-colors",
                    isActive
                      ? "bg-[#9333ea] text-white font-semibold shadow-sm"
                      : "text-zinc-400 hover:text-zinc-200 hover:bg-[#1a1c24]"
                  )}
                >
                  {tab}
                </button>
              );
            })}
          </div>

          {/* 7 Horizontal Tool Cards */}
          <HorizontalToolStrip
            params={bridge.params}
            onUpdate={bridge.onUpdate}
            onResetAll={bridge.onResetAllFilters}
          />

          {/* Bottom-most Keyframes & Curve Editor Dock */}
          <BottomKeyframeDock />
        </div>
      </div>
    </div>
  );
}
