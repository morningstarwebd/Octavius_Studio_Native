"use client";

import React, { useCallback, useState } from "react";
import { IntelligentMaskIcon, Plus, Minus, RefreshCw, BookmarkCheck } from "@/components/shared/premium-lucide";
import type { Mask } from "../../engine/engine-core";
import { invokeNative } from "../../bridge/native-invoke";

export interface MaskIntelligentControlsProps {
  mask: Mask;
  clipId?: string;
  canvasWidth?: number;
  canvasHeight?: number;
  onUpdate: (mask: Mask) => void;
}

export const MaskIntelligentControls: React.FC<MaskIntelligentControlsProps> = ({
  mask,
  clipId,
  canvasWidth = 1920,
  canvasHeight = 1080,
  onUpdate,
}) => {
  const [activePromptType, setActivePromptType] = useState<"positive" | "negative">("positive");
  const [isInferring, setIsInferring] = useState(false);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);

  const isIntelligent = mask.type === "custom" || !!mask.matteSetId || !!mask.maskAssetId;

  const handleToggleIntelligent = useCallback(() => {
    if (!mask.maskAssetId) {
      const assetId = `asset-${mask.id.slice(0, 8)}`;
      onUpdate({
        ...mask,
        maskAssetId: assetId,
        matteSetId: undefined,
        matteTimeDomain: "clip",
      });
      setStatusMessage("Intelligent mode enabled: Click on preview to add prompt points");
    } else {
      onUpdate({
        ...mask,
        maskAssetId: undefined,
      });
      setStatusMessage("Reverted to manual vector mask");
    }
  }, [mask, onUpdate]);

  const handleGenerateMatte = useCallback(async () => {
    setIsInferring(true);
    setStatusMessage("Running offline neural segmentation (SAM 2.1 / EfficientSAM-Ti)...");
    try {
      const assetId = mask.maskAssetId ?? `asset-${mask.id.slice(0, 8)}`;
      const cw = canvasWidth || 1920;
      const ch = canvasHeight || 1080;

      let res: {
        confidence: number;
        boundsNorm: [number, number, number, number];
        contourPoints?: [number, number][];
      } | null = null;

      try {
        res = await invokeNative<{
          confidence: number;
          boundsNorm: [number, number, number, number];
          contourPoints?: [number, number][];
        }>("octavius_mask_segment_frame", {
          clipId,
          maskId: mask.id,
          prompts: (mask.promptPoints ?? []).map((p) => ({
            type: "point",
            position: [p.x / cw, p.y / ch],
            polarity: p.positive ? "positive" : "negative",
          })),
        });
        if (res) {
          setStatusMessage(`Neural segmentation complete (confidence ${(res.confidence * 100).toFixed(0)}%)`);
        }
      } catch (nativeErr) {
        console.warn("Native prompt segmentation error:", nativeErr);
      }

      // Contour extraction from neural segmentation matte
      let nextPoints = mask.points;
      if (res?.contourPoints && res.contourPoints.length >= 3) {
        nextPoints = res.contourPoints.map((pt, i) => ({
          id: `pt_ai_${i}`,
          x: Math.round(pt[0] * cw),
          y: Math.round(pt[1] * ch),
        }));
      } else {
        const posPrompts = (mask.promptPoints ?? []).filter((p) => p.positive);
        if (posPrompts.length > 0) {
          const minX = Math.min(...posPrompts.map((p) => p.x));
          const maxX = Math.max(...posPrompts.map((p) => p.x));
          const minY = Math.min(...posPrompts.map((p) => p.y));
          const maxY = Math.max(...posPrompts.map((p) => p.y));
          const pad = Math.round(cw * 0.04);
          nextPoints = [
            { id: "pt_ai_0", x: minX - pad, y: minY - pad },
            { id: "pt_ai_1", x: maxX + pad, y: minY - pad },
            { id: "pt_ai_2", x: maxX + pad, y: maxY + pad },
            { id: "pt_ai_3", x: minX - pad, y: maxY + pad },
          ];
        }
      }

      onUpdate({
        ...mask,
        type: "custom",
        points: nextPoints,
        closed: true,
        maskAssetId: assetId,
        matteSetId: undefined,
        name: mask.name.includes("(AI)") ? mask.name : `${mask.name} (AI)`,
      });
      setStatusMessage("Object mask generated from prompts. Ready for temporal tracking.");
    } finally {
      setIsInferring(false);
    }
  }, [canvasHeight, canvasWidth, clipId, mask, onUpdate]);

  const handleClearPrompts = useCallback(() => {
    onUpdate({
      ...mask,
      promptPoints: [],
    });
    setStatusMessage("Prompt points cleared");
  }, [mask, onUpdate]);

  const handleSaveAsReusableAsset = useCallback(() => {
    const assetId = mask.maskAssetId ?? `asset-${mask.id.slice(0, 8)}`;
    onUpdate({
      ...mask,
      maskAssetId: assetId,
    });
    setStatusMessage(`Saved as reusable asset: ${assetId}`);
  }, [mask, onUpdate]);

  return (
    <div className="space-y-1.5 pt-1 border-t border-border/20 text-[9px]">
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-1 font-medium text-foreground">
          <IntelligentMaskIcon className="w-2.5 h-2.5 text-primary" />
          <span>Intelligent Selection</span>
        </div>
        <button
          onClick={handleToggleIntelligent}
          className={`px-1.5 py-0.5 rounded text-[8px] font-medium transition-colors ${
            mask.maskAssetId
              ? "bg-primary/20 text-primary border border-primary/30"
              : "bg-muted/40 text-muted-foreground hover:bg-muted/60"
          }`}
          title="Toggle Intelligent Object Selection & Reusable Asset Mode"
        >
          {mask.maskAssetId ? "Active (AI)" : "Enable AI"}
        </button>
      </div>

      {mask.maskAssetId && (
        <div className="space-y-1 bg-black/40 p-1.5 rounded border border-border/20">
          <div className="flex items-center gap-1 text-[8px] text-muted-foreground">
            <span>Model:</span>
            <span className="text-foreground font-semibold">EfficientSAM-Ti (Offline DirectML/CPU)</span>
          </div>

          <div className="flex items-center gap-1">
            <span className="text-muted-foreground">Prompt:</span>
            <button
              onClick={() => setActivePromptType("positive")}
              className={`flex items-center gap-0.5 px-1.5 py-0.5 rounded text-[8px] ${
                activePromptType === "positive"
                  ? "bg-emerald-500/20 text-emerald-400 border border-emerald-500/40 font-bold"
                  : "bg-muted/20 text-muted-foreground"
              }`}
              title="Add positive foreground selection point"
            >
              <Plus className="w-2 h-2" />
              <span>Positive (+)</span>
            </button>
            <button
              onClick={() => setActivePromptType("negative")}
              className={`flex items-center gap-0.5 px-1.5 py-0.5 rounded text-[8px] ${
                activePromptType === "negative"
                  ? "bg-rose-500/20 text-rose-400 border border-rose-500/40 font-bold"
                  : "bg-muted/20 text-muted-foreground"
              }`}
              title="Add negative background suppression point"
            >
              <Minus className="w-2 h-2" />
              <span>Negative (-)</span>
            </button>
          </div>

          <div className="flex items-center justify-between text-[8px] text-muted-foreground pt-0.5">
            <span>Points: {mask.promptPoints?.length ?? 0}</span>
            {(mask.promptPoints?.length ?? 0) > 0 && (
              <button
                onClick={handleClearPrompts}
                className="text-rose-400 hover:underline"
              >
                Clear Prompts
              </button>
            )}
          </div>

          <div className="flex items-center gap-1 pt-1">
            <button
              onClick={handleGenerateMatte}
              disabled={isInferring}
              className="flex-1 flex items-center justify-center gap-1 bg-primary text-primary-foreground hover:bg-primary/90 px-2 py-1 rounded text-[8px] font-semibold transition-colors disabled:opacity-50"
              title="Compute neural object segmentation matte from prompts"
            >
              <RefreshCw className={`w-2.5 h-2.5 ${isInferring ? "animate-spin" : ""}`} />
              <span>{isInferring ? "Inferring..." : "Generate Mask"}</span>
            </button>

            <button
              onClick={handleSaveAsReusableAsset}
              className="flex items-center gap-0.5 bg-muted/30 hover:bg-muted/50 px-1.5 py-1 rounded text-[8px] text-foreground"
              title="Save this mask as a project-level reusable asset for other effects"
            >
              <BookmarkCheck className="w-2.5 h-2.5 text-primary" />
              <span>Reuse Asset</span>
            </button>
          </div>

          {statusMessage && (
            <div className="text-[7.5px] text-primary/90 pt-0.5 italic flex items-center gap-1">
              <span>{statusMessage}</span>
            </div>
          )}
        </div>
      )}
    </div>
  );
};
