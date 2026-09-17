/**
 * common/subtitle-animation.tsx — Unified animation picker for captions
 */

import React from "react";
import { Slider } from "@/components/ui/slider";

interface SubtitleAnimationProps {
  clipId: string;
  details: Record<string, unknown>;
  onPropertyChange: (key: string, value: unknown) => void;
}

const ANIMATION_TYPES = [
  { key: "none", label: "None" },
  { key: "fade-in-full", label: "Fade" },
  { key: "scale-up-0", label: "Zoom" },
  { key: "pop", label: "Pop" },
  { key: "typewriter-effect", label: "Typewriter" },
  { key: "handwriting", label: "Handwriting" },
  { key: "slide-left", label: "Slide L" },
  { key: "slide-right", label: "Slide R" },
  { key: "slide-up", label: "Slide U" },
  { key: "slide-down", label: "Slide D" },
  { key: "jump", label: "Bounce" },
  { key: "rotate", label: "Rotate" },
  { key: "shake", label: "Shake" },
] as const;

const SubtitleAnimation: React.FC<SubtitleAnimationProps> = ({
  clipId,
  details,
  onPropertyChange,
}) => {
  const currentAnimation = (details.animation as string) || "none";
  const animSpeed = (details.animSpeed as number) ?? 0.5;
  const animIntensity = (details.animIntensity as number) ?? 50;
  const animDelay = (details.animDelay as number) ?? 0;
  const animLoop = Boolean(details.animLoop);

  return (
    <div className="flex flex-col gap-3">
      {/* Animation Type Grid */}
      <div className="flex flex-col gap-1.5">
        <span className="text-[10px] text-muted-foreground uppercase tracking-wider">
          Animation Type
        </span>
        <div className="grid grid-cols-3 gap-1">
          {ANIMATION_TYPES.map((anim) => (
            <button
              key={anim.key}
              onClick={() => onPropertyChange("animation", anim.key)}
              className={`px-1.5 py-1.5 text-[9px] rounded border transition-colors ${
                currentAnimation === anim.key
                  ? "bg-emerald-500/20 border-emerald-500/30 text-emerald-400"
                  : "bg-white/5 border-white/10 text-zinc-500 hover:bg-white/10 hover:text-zinc-300"
              }`}
            >
              {anim.label}
            </button>
          ))}
        </div>
      </div>

      {/* Speed */}
      <div className="flex flex-col gap-1.5">
        <div className="flex items-center justify-between">
          <span className="text-[10px] text-muted-foreground">Speed</span>
          <span className="text-[10px] text-zinc-400 font-mono">{animSpeed}s</span>
        </div>
        <Slider
          value={[animSpeed * 10]}
          onValueChange={([v]) => onPropertyChange("animSpeed", v / 10)}
          min={1}
          max={50}
          step={1}
          className="w-full"
        />
      </div>

      {/* Intensity */}
      <div className="flex flex-col gap-1.5">
        <div className="flex items-center justify-between">
          <span className="text-[10px] text-muted-foreground">Intensity</span>
          <span className="text-[10px] text-zinc-400 font-mono">{animIntensity}</span>
        </div>
        <Slider
          value={[animIntensity]}
          onValueChange={([v]) => onPropertyChange("animIntensity", v)}
          min={0}
          max={100}
          step={1}
          className="w-full"
        />
      </div>

      {/* Delay */}
      <div className="flex flex-col gap-1.5">
        <div className="flex items-center justify-between">
          <span className="text-[10px] text-muted-foreground">Delay</span>
          <span className="text-[10px] text-zinc-400 font-mono">{animDelay}s</span>
        </div>
        <Slider
          value={[animDelay * 10]}
          onValueChange={([v]) => onPropertyChange("animDelay", v / 10)}
          min={0}
          max={50}
          step={1}
          className="w-full"
        />
      </div>

      {/* Loop */}
      <div className="flex items-center justify-between">
        <span className="text-[10px] text-muted-foreground">Loop</span>
        <button
          onClick={() => onPropertyChange("animLoop", !animLoop)}
          className={`relative inline-flex h-4 w-7 items-center rounded-full transition-colors ${
            animLoop ? "bg-emerald-500" : "bg-white/10"
          }`}
        >
          <span
            className={`inline-block h-3 w-3 transform rounded-full bg-white transition-transform ${
              animLoop ? "translate-x-3.5" : "translate-x-0.5"
            }`}
          />
        </button>
      </div>
    </div>
  );
};

export default SubtitleAnimation;
