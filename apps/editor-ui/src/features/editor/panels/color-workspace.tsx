/**
 * color-workspace.tsx - DaVinci Resolve-style Color Workspace
 *
 * 5-zone layout:
 *   1. Left tool rail  (Primary | Wheels | Curves | HSL | Qualifier | LUT | ASC CDL | Limiter | Vignette)
 *   2. Center viewer   (ViewerBar + PreviewSurface + Transport)
 *   3. Scopes panel    (Waveform | RGB Parade | Vectorscope | Histogram)
 *   4. Right inspector (Drawer system: Basic / Wheels / Curves / HSL / Qualifier / LUT / ASC CDL / Limiter / Vignette)
 *                      + Node graph + Layer/Grade stack
 *   5. Mini timeline   (Clip filmstrip with adjustment layers and color mattes)
 *
 * This is a pure UI reorganization on top of the existing clip effect
 * system. The Edit Workspace, timeline engine, render pipeline and effect
 * logic are NOT modified. Every control here writes to the SAME per-clip
 * Lumetri / ASC-CDL effects you would edit by hand in the Effect Controls
 * panel — through the same engine commands — so preview, selection, undo,
 * save / reload and export stay in sync.
 */

import { useCallback, useState } from "react";
import {
  ResizableHandle,
  ResizablePanel,
  ResizablePanelGroup,
} from "@/components/ui/resizable";
import { Palette, RotateCcw, Power } from "lucide-react";
import { cn } from "@/lib/utils";

import { useEngineSelector } from "../engine/engine-provider";
import { dispatchEditorCommand } from "../bridge/dispatch-facade";
import { toggleEffect, updateEffectParams, removeEffect } from "../engine/commands";
import { selectActiveClip, selectSelection } from "../engine/selectors";
import type { Clip } from "../engine/engine-core";
import type { SceneRef } from "../scene/scene.types";

import { ToolRail, type ColorToolId } from "./color-workspace/tool-rail";
import { ViewerBar, type CompareMode } from "./color-workspace/viewer-bar";
import { PreviewSurface } from "./color-workspace/preview-surface";
import { Transport } from "./color-workspace/transport";
import { ScopesGrid } from "./color-workspace/scopes-grid";
import { Inspector } from "./color-workspace/inspector";
import { NodeGraph } from "./color-workspace/node-graph";
import { LayerGradeStack } from "./color-workspace/layer-grade-stack";
import { MiniTimeline } from "./color-workspace/mini-timeline";
import { useLumetriBridge } from "./color-workspace/grading-bridge";

// ----- Color Workspace -----

export default function ColorWorkspace({ sceneRef }: { sceneRef: React.RefObject<SceneRef | null> }) {
  // Same selection model as Edit — no second source of truth.
  // selectActiveClip returns null during multi-select; fall back to the
  // first selected clip so the workspace never goes blank.
  const clip = useEngineSelector(selectActiveClip);
  const selection = useEngineSelector(selectSelection);
  const allClips = useEngineSelector((s) => {
    const ss = s as { clips?: Record<string, Clip> };
    return ss.clips ?? {};
  });
  const activeClip: Clip | null =
    clip ?? (selection.length > 0 ? allClips[selection[0]] ?? null : null);

  const [activeTool, setActiveTool] = useState<ColorToolId>("primary");
  const [compare, setCompare] = useState<CompareMode>("grade");

  // Per-clip Lumetri bridge — every slider here edits the clip's Lumetri
  // effect instance. Changes made here and in Effect Controls are the same
  // object, so the two panels never diverge.
  const bridge = useLumetriBridge(activeClip?.id ?? null);
  const hasEffect = !!bridge.effect;

  const handleToggleEnabled = useCallback(() => {
    if (!activeClip || !bridge.effect) return;
    void dispatchEditorCommand(toggleEffect(activeClip.id, bridge.effect.id, !bridge.effect.enabled));
  }, [activeClip, bridge.effect]);

  const handleResetAll = useCallback(() => {
    bridge.onResetAll();
  }, [bridge]);

  const hasClip = !!activeClip;

  return (
    <div className="flex-1 min-h-0 flex flex-col bg-background">
      <ResizablePanelGroup direction="horizontal" className="flex-1 min-h-0">
        {/* ZONE 1 - Tool Rail */}
        <ResizablePanel
          id="color-tool-rail"
          order={1}
          defaultSize={5}
          minSize={3}
          maxSize={8}
          className="min-w-[72px]"
        >
          <ToolRail active={activeTool} onChange={setActiveTool} />
        </ResizablePanel>
        <ResizableHandle className="bg-border/60 w-px" />

        {/* ZONE 2 + 3 - Viewer + Scopes (stacked vertically) */}
        <ResizablePanel
          id="color-viewer-scopes"
          order={2}
          defaultSize={57}
          minSize={35}
        >
          <ResizablePanelGroup direction="vertical" className="h-full">
            <ResizablePanel
              id="color-viewer"
              order={1}
              defaultSize={70}
              minSize={35}
            >
              <div className="h-full flex flex-col bg-background min-h-0">
                <ViewerBar compare={compare} onCompareChange={setCompare} />
                <div className="flex-1 min-h-0 relative">
                  <PreviewSurface
                    sceneRef={sceneRef}
                    compare={compare}
                    zoom={50}
                  />
                </div>
                <Transport />
              </div>
            </ResizablePanel>
            <ResizableHandle className="bg-border/60 h-px" withHandle />
            <ResizablePanel
              id="color-scopes"
              order={2}
              defaultSize={30}
              minSize={15}
            >
              <ScopesGrid />
            </ResizablePanel>
          </ResizablePanelGroup>
        </ResizablePanel>
        <ResizableHandle className="bg-border/60 w-px" withHandle />

        {/* ZONE 4 - Inspector (drawers + node graph + layer/grade stack) */}
        <ResizablePanel
          id="color-inspector"
          order={3}
          defaultSize={38}
          minSize={25}
        >
          <div className="h-full flex flex-col bg-card min-h-0">
            <div className="flex items-center justify-between gap-2 px-2 py-1 border-b border-border/40 bg-card/60 flex-shrink-0">
              <div className="flex items-center gap-1.5">
                <Palette className="w-3.5 h-3.5 text-primary" />
                <span className="text-[10px] font-medium uppercase tracking-wide">
                  Color Grading
                </span>
              </div>
              <div className="flex items-center gap-1">
                <button
                  onClick={handleToggleEnabled}
                  disabled={!hasClip || !hasEffect}
                  className={cn(
                    "p-1 rounded",
                    hasEffect
                      ? bridge.effect?.enabled !== false
                        ? "text-primary"
                        : "text-muted-foreground"
                      : "text-muted-foreground/40",
                    "disabled:opacity-30"
                  )}
                  title={
                    !hasEffect
                      ? "No grading on this clip yet"
                      : bridge.effect?.enabled !== false
                        ? "Bypass grading for this clip"
                        : "Enable grading for this clip"
                  }
                >
                  <Power className="w-3.5 h-3.5" />
                </button>
                <button
                  onClick={handleResetAll}
                  disabled={!hasClip || !hasEffect}
                  className="p-1 rounded text-muted-foreground hover:text-foreground disabled:opacity-30"
                  title="Reset all grading on this clip"
                >
                  <RotateCcw className="w-3.5 h-3.5" />
                </button>
              </div>
            </div>
            <div className="flex-1 min-h-0 overflow-y-auto no-scrollbar">
              <div className={cn(!hasClip && "opacity-60 pointer-events-none")}>
                <Inspector
                  clipId={activeClip?.id ?? ""}
                  params={bridge.params}
                  onUpdate={bridge.onUpdate}
                  activeTool={activeTool}
                  onResetAll={handleResetAll}
                />
              </div>
              {!hasClip && (
                <div className="mx-2 mt-2 flex items-center gap-2 rounded border border-amber-500/20 bg-amber-500/10 px-2 py-1.5 text-[9px] text-amber-200/80">
                  <Palette className="w-3 h-3 flex-shrink-0" />
                  <span>Select a video clip from the timeline or strip below to grade. Controls stay visible but disabled until a clip is selected.</span>
                </div>
              )}
              <div className={cn("border-t border-border/40 bg-card/40", !hasClip && "opacity-60 pointer-events-none")}>
                <NodeGraph
                  active={activeTool}
                  onSelect={(id) => setActiveTool(id as ColorToolId)}
                />
              </div>
              <div className={cn(!hasClip && "opacity-60 pointer-events-none")}>
                <LayerGradeStack />
              </div>
            </div>
          </div>
        </ResizablePanel>
      </ResizablePanelGroup>

      {/* ZONE 5 - Mini timeline (clip strip) — always visible */}
      <div className="h-[210px] flex-shrink-0 border-t border-border/60 bg-card">
        <MiniTimeline />
      </div>
    </div>
  );
}
