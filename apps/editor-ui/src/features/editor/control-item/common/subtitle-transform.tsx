/**
 * common/subtitle-transform.tsx — Position, Scale, Rotation, Opacity, Anchor
 */

import React from "react";
import { Slider } from "@/components/ui/slider";

interface SubtitleTransformProps {
  clipId: string;
  details: Record<string, unknown>;
  onPropertyChange: (key: string, value: unknown) => void;
}

const ANCHOR_OPTIONS = [
  { label: "TL", value: "top-left", x: 0, y: 0 },
  { label: "TC", value: "top-center", x: 50, y: 0 },
  { label: "TR", value: "top-right", x: 100, y: 0 },
  { label: "CL", value: "center-left", x: 0, y: 50 },
  { label: "CC", value: "center", x: 50, y: 50 },
  { label: "CR", value: "center-right", x: 100, y: 50 },
  { label: "BL", value: "bottom-left", x: 0, y: 100 },
  { label: "BC", value: "bottom-center", x: 50, y: 100 },
  { label: "BR", value: "bottom-right", x: 100, y: 100 },
];

const SubtitleTransform: React.FC<SubtitleTransformProps> = ({
  clipId,
  details,
  onPropertyChange,
}) => {
  const xPos = (details.xPos as number) ?? 50;
  const yPos = (details.yPos as number) ?? 70;
  const scaleX = (details.scaleX as number) ?? 1;
  const scaleY = (details.scaleY as number) ?? 1;
  const rotation = (details.rotation as number) ?? 0;
  const opacity = (details.opacity as number) ?? 1;
  const anchor = (details.anchor as string) || "center";

  return (
    <div className="flex flex-col gap-3">
      {/* X Position */}
      <div className="flex flex-col gap-1.5">
        <div className="flex items-center justify-between">
          <span className="text-[10px] text-muted-foreground">X Position</span>
          <span className="text-[10px] text-zinc-400 font-mono">{xPos}%</span>
        </div>
        <Slider
          value={[xPos]}
          onValueChange={([v]) => onPropertyChange("xPos", v)}
          min={0}
          max={100}
          step={0.5}
          className="w-full"
        />
      </div>

      {/* Y Position */}
      <div className="flex flex-col gap-1.5">
        <div className="flex items-center justify-between">
          <span className="text-[10px] text-muted-foreground">Y Position</span>
          <span className="text-[10px] text-zinc-400 font-mono">{yPos}%</span>
        </div>
        <Slider
          value={[yPos]}
          onValueChange={([v]) => onPropertyChange("yPos", v)}
          min={0}
          max={100}
          step={0.5}
          className="w-full"
        />
      </div>

      {/* Scale */}
      <div className="flex flex-col gap-1.5">
        <div className="flex items-center justify-between">
          <span className="text-[10px] text-muted-foreground">Scale</span>
          <span className="text-[10px] text-zinc-400 font-mono">
            {scaleX.toFixed(2)}x
          </span>
        </div>
        <Slider
          value={[scaleX * 100]}
          onValueChange={([v]) => {
            const s = v / 100;
            onPropertyChange("scaleX", s);
            onPropertyChange("scaleY", s);
          }}
          min={10}
          max={300}
          step={1}
          className="w-full"
        />
      </div>

      {/* Rotation */}
      <div className="flex flex-col gap-1.5">
        <div className="flex items-center justify-between">
          <span className="text-[10px] text-muted-foreground">Rotation</span>
          <span className="text-[10px] text-zinc-400 font-mono">{rotation}°</span>
        </div>
        <Slider
          value={[rotation]}
          onValueChange={([v]) => onPropertyChange("rotation", v)}
          min={-180}
          max={180}
          step={1}
          className="w-full"
        />
      </div>

      {/* Opacity */}
      <div className="flex flex-col gap-1.5">
        <div className="flex items-center justify-between">
          <span className="text-[10px] text-muted-foreground">Opacity</span>
          <span className="text-[10px] text-zinc-400 font-mono">
            {Math.round(opacity * 100)}%
          </span>
        </div>
        <Slider
          value={[opacity * 100]}
          onValueChange={([v]) => onPropertyChange("opacity", v / 100)}
          min={0}
          max={100}
          step={1}
          className="w-full"
        />
      </div>

      {/* Anchor Point */}
      <div className="flex flex-col gap-1.5">
        <span className="text-[10px] text-muted-foreground uppercase tracking-wider">
          Anchor Point
        </span>
        <div className="grid grid-cols-3 gap-1">
          {ANCHOR_OPTIONS.map((opt) => (
            <button
              key={opt.value}
              onClick={() => onPropertyChange("anchor", opt.value)}
              className={`px-1 py-1 text-[9px] rounded border transition-colors ${
                anchor === opt.value
                  ? "bg-emerald-500/20 border-emerald-500/30 text-emerald-400"
                  : "bg-white/5 border-white/10 text-zinc-500 hover:bg-white/10"
              }`}
            >
              {opt.label}
            </button>
          ))}
        </div>
      </div>
    </div>
  );
};

export default SubtitleTransform;
