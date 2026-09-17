/**
 * common/subtitle-colors.tsx — Text color (solid/gradient) and opacity
 */

import React, { useState } from "react";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { Switch } from "@/components/ui/switch";
import { Slider } from "@/components/ui/slider";

interface SubtitleColorsProps {
  clipId: string;
  details: Record<string, unknown>;
  onPropertyChange: (key: string, value: unknown) => void;
}

const SubtitleColors: React.FC<SubtitleColorsProps> = ({
  clipId,
  details,
  onPropertyChange,
}) => {
  const color = (details.color as string) || "#FFFFFF";
  const opacity = (details.opacity as number) ?? 1;
  const gradientEnabled = Boolean(details.gradientEnabled);
  const gradientType = (details.gradientType as string) || "linear";
  const gradientAngle = (details.gradientAngle as number) || 90;
  const gradientStops = (details.gradientStops as Array<{ color: string; position: number }>) || [
    { color: "#ffffff", position: 0 },
    { color: "#c4b5fd", position: 100 },
  ];

  const [localHex, setLocalHex] = useState(color);

  const handleColorChange = (newColor: string) => {
    setLocalHex(newColor);
    onPropertyChange("color", newColor);
  };

  const handleHexInput = (val: string) => {
    setLocalHex(val);
    if (/^#[0-9A-Fa-f]{6}$/.test(val)) {
      onPropertyChange("color", val);
    }
  };

  return (
    <div className="flex flex-col gap-3">
      {/* Text Color */}
      <div className="flex flex-col gap-1.5">
        <span className="text-[10px] text-muted-foreground uppercase tracking-wider">
          Text Color
        </span>
        <div className="flex items-center gap-2">
          <Popover>
            <PopoverTrigger asChild>
              <button
                className="w-7 h-7 rounded border border-white/20 flex-none"
                style={{ backgroundColor: color }}
              />
            </PopoverTrigger>
            <PopoverContent className="w-64 p-2" side="left">
              <div className="flex flex-col gap-2">
                <input
                  type="color"
                  value={color}
                  onChange={(e) => handleColorChange(e.target.value)}
                  className="w-full h-32 cursor-pointer rounded"
                />
                <input
                  type="text"
                  value={localHex}
                  onChange={(e) => handleHexInput(e.target.value)}
                  className="bg-white/5 border border-white/10 rounded px-2 py-1 text-[10px] text-zinc-300 font-mono focus:outline-none focus:border-emerald-500/50"
                  maxLength={7}
                />
              </div>
            </PopoverContent>
          </Popover>
          <input
            type="text"
            value={color}
            onChange={(e) => handleHexInput(e.target.value)}
            className="flex-1 bg-white/5 border border-white/10 rounded px-2 py-1 text-[10px] text-zinc-300 font-mono focus:outline-none focus:border-emerald-500/50"
            maxLength={7}
          />
        </div>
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

      {/* Gradient Toggle */}
      <div className="flex items-center justify-between">
        <span className="text-[10px] text-muted-foreground">Gradient</span>
        <Switch
          checked={gradientEnabled}
          onCheckedChange={(checked) => onPropertyChange("gradientEnabled", checked)}
          className="scale-75 origin-right"
        />
      </div>

      {/* Gradient Controls */}
      {gradientEnabled && (
        <>
          {/* Gradient Type */}
          <div className="flex items-center gap-1">
            <button
              onClick={() => onPropertyChange("gradientType", "linear")}
              className={`flex-1 px-2 py-1 text-[10px] rounded border transition-colors ${
                gradientType === "linear"
                  ? "bg-emerald-500/20 border-emerald-500/30 text-emerald-400"
                  : "bg-white/5 border-white/10 text-zinc-400 hover:bg-white/10"
              }`}
            >
              Linear
            </button>
            <button
              onClick={() => onPropertyChange("gradientType", "radial")}
              className={`flex-1 px-2 py-1 text-[10px] rounded border transition-colors ${
                gradientType === "radial"
                  ? "bg-emerald-500/20 border-emerald-500/30 text-emerald-400"
                  : "bg-white/5 border-white/10 text-zinc-400 hover:bg-white/10"
              }`}
            >
              Radial
            </button>
          </div>

          {/* Gradient Angle (linear only) */}
          {gradientType === "linear" && (
            <div className="flex flex-col gap-1.5">
              <div className="flex items-center justify-between">
                <span className="text-[10px] text-muted-foreground">Angle</span>
                <span className="text-[10px] text-zinc-400 font-mono">
                  {gradientAngle}°
                </span>
              </div>
              <Slider
                value={[gradientAngle]}
                onValueChange={([v]) => onPropertyChange("gradientAngle", v)}
                min={0}
                max={360}
                step={1}
                className="w-full"
              />
            </div>
          )}

          {/* Color Stops */}
          <div className="flex flex-col gap-1.5">
            <span className="text-[10px] text-muted-foreground uppercase tracking-wider">
              Color Stops
            </span>
            {gradientStops.map((stop, idx) => (
              <div key={idx} className="flex items-center gap-2">
                <Popover>
                  <PopoverTrigger asChild>
                    <button
                      className="w-5 h-5 rounded border border-white/20 flex-none"
                      style={{ backgroundColor: stop.color }}
                    />
                  </PopoverTrigger>
                  <PopoverContent className="w-56 p-2" side="left">
                    <input
                      type="color"
                      value={stop.color}
                      onChange={(e) => {
                        const newStops = [...gradientStops];
                        newStops[idx] = { ...newStops[idx], color: e.target.value };
                        onPropertyChange("gradientStops", newStops);
                      }}
                      className="w-full h-24 cursor-pointer rounded"
                    />
                  </PopoverContent>
                </Popover>
                <input
                  type="text"
                  value={stop.color}
                  onChange={(e) => {
                    if (/^#[0-9A-Fa-f]{6}$/.test(e.target.value)) {
                      const newStops = [...gradientStops];
                      newStops[idx] = { ...newStops[idx], color: e.target.value };
                      onPropertyChange("gradientStops", newStops);
                    }
                  }}
                  className="w-20 bg-white/5 border border-white/10 rounded px-1.5 py-0.5 text-[9px] text-zinc-400 font-mono focus:outline-none"
                  maxLength={7}
                />
                <input
                  type="number"
                  value={stop.position}
                  onChange={(e) => {
                    const newStops = [...gradientStops];
                    newStops[idx] = { ...newStops[idx], position: Number(e.target.value) };
                    onPropertyChange("gradientStops", newStops);
                  }}
                  className="w-12 bg-white/5 border border-white/10 rounded px-1.5 py-0.5 text-[9px] text-zinc-400 font-mono focus:outline-none"
                  min={0}
                  max={100}
                />
                <span className="text-[9px] text-zinc-500">%</span>
              </div>
            ))}
          </div>
        </>
      )}
    </div>
  );
};

export default SubtitleColors;
