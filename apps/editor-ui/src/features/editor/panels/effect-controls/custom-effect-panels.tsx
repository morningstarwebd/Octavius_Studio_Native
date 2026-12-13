import React from "react";
import { cn } from "@/lib/utils";
import type { AppliedEffect } from "../../data/video-effects";
import LumetriColorPanel from "../components/lumetri-color-panel";
import ASCCDLPanel from "../components/asccdl-panel";
import ColorBalancePanel from "../components/color-balance-panel";
import TintPanel from "../components/tint-panel";
import ExtractPanel from "../components/extract-panel";
import CameraBlurPanel from "../components/camera-blur-panel";
import GaussianBlurPanel from "../components/gaussian-blur-panel";
import DirectionalBlurPanel from "../components/directional-blur-panel";
import ReduceFlickerPanel from "../components/reduce-flicker-panel";
import UnsharpMaskPanel from "../components/unsharp-mask-panel";

interface CustomPanelProps {
  effect: AppliedEffect;
  clipId: string;
  onRemove: () => void;
  isMuted: boolean;
}

export function renderCustomEffectPanel({
  effect,
  clipId,
  onRemove,
  isMuted,
}: CustomPanelProps): React.ReactNode | null {
  const wrapperClass = cn(
    "border-b border-border/20 last:border-b-0",
    isMuted && "opacity-50"
  );

  switch (effect.kind) {
    case "ocx-color-grade":
      return (
        <div className={wrapperClass}>
          <LumetriColorPanel
            effect={effect}
            clipId={clipId}
            onRemove={onRemove}
          />
        </div>
      );
    case "asc-cdl":
      return (
        <div className={wrapperClass}>
          <ASCCDLPanel
            effect={effect}
            clipId={clipId}
            onRemove={onRemove}
          />
        </div>
      );
    case "color-balance":
      return (
        <div className={wrapperClass}>
          <ColorBalancePanel
            effect={effect}
            clipId={clipId}
            onRemove={onRemove}
          />
        </div>
      );
    case "tint":
      return (
        <div className={wrapperClass}>
          <TintPanel
            effect={effect}
            clipId={clipId}
            onRemove={onRemove}
          />
        </div>
      );
    case "extract":
      return (
        <div className={wrapperClass}>
          <ExtractPanel
            effect={effect}
            clipId={clipId}
            onRemove={onRemove}
          />
        </div>
      );
    case "camera-blur":
      return (
        <div className={wrapperClass}>
          <CameraBlurPanel
            effect={effect}
            clipId={clipId}
            onRemove={onRemove}
          />
        </div>
      );
    case "gaussian-blur":
      return (
        <div className={wrapperClass}>
          <GaussianBlurPanel
            effect={effect}
            clipId={clipId}
            onRemove={onRemove}
          />
        </div>
      );
    case "directional-blur":
      return (
        <div className={wrapperClass}>
          <DirectionalBlurPanel
            effect={effect}
            clipId={clipId}
            onRemove={onRemove}
          />
        </div>
      );
    case "reduce-interlace-flicker":
      return (
        <div className={wrapperClass}>
          <ReduceFlickerPanel
            effect={effect}
            clipId={clipId}
            onRemove={onRemove}
          />
        </div>
      );
    case "unsharp-mask":
      return (
        <div className={wrapperClass}>
          <UnsharpMaskPanel
            effect={effect}
            clipId={clipId}
            onRemove={onRemove}
          />
        </div>
      );
    default:
      return null;
  }
}
