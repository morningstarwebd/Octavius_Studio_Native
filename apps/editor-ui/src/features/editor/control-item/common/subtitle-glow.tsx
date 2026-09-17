"use client";

import React from "react";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { Slider } from "@/components/ui/slider";
import { Input } from "@/components/ui/input";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import ColorPicker from "@/components/color-picker";
import { useEngineDispatch } from "../../engine/engine-provider";
import { updateDetails } from "../../engine/commands";

interface SubtitleGlowProps {
  clipId: string;
  details: Record<string, any>;
}

export function SubtitleGlow({ clipId, details }: SubtitleGlowProps) {
  const dispatch = useEngineDispatch();

  // Load from details.glow
  const glow = details.glow || { enabled: false, color: "#ffffff", blur: 14, opacity: 1 };
  
  const enabled = glow.enabled || false;
  const color = glow.color || "#ffffff";
  const blur = glow.blur !== undefined ? glow.blur : 14;
  const opacity = glow.opacity !== undefined ? glow.opacity : 1;

  const handleChange = (updates: Partial<typeof glow>) => {
    dispatch(
      updateDetails(clipId, {
        glow: {
          ...glow,
          ...updates,
        },
      })
    );
  };

  return (
    <div className="flex flex-col gap-4 py-2 text-zinc-100">
      {/* Enable Toggle */}
      <div className="flex items-center justify-between pb-2 border-b border-zinc-800">
        <div className="flex flex-col gap-0.5">
          <Label className="text-sm font-semibold">Glow Effect</Label>
          <span className="text-[10px] text-zinc-500">Apply a luminous outer glow to the text</span>
        </div>
        <Switch
          checked={enabled}
          onCheckedChange={(val) => handleChange({ enabled: val })}
        />
      </div>

      {enabled && (
        <div className="space-y-4 pt-1 animate-in fade-in duration-200">
          {/* Glow Color */}
          <div className="flex items-center gap-4">
            <span className="text-xs font-semibold text-zinc-400 w-24">Glow Color</span>
            <div className="flex-1">
              <Popover>
                <PopoverTrigger asChild>
                  <div className="relative cursor-pointer">
                    <div
                      style={{ backgroundColor: color }}
                      className="absolute left-1 top-1.5 h-5 w-5 rounded-md border border-zinc-700"
                    />
                    <Input
                      className="pointer-events-none h-8 pl-8 bg-zinc-900 border-zinc-800 text-xs"
                      value={color}
                      readOnly
                    />
                  </div>
                </PopoverTrigger>
                <PopoverContent side="bottom" align="end" className="z-[300] w-[280px] p-4 bg-zinc-950 border border-zinc-800">
                  <ColorPicker
                    value={color}
                    format="hex"
                    solid={true}
                    gradient={false}
                    onChange={(val) => handleChange({ color: val })}
                  />
                </PopoverContent>
              </Popover>
            </div>
          </div>

          {/* Glow Size / Blur */}
          <div className="flex flex-col gap-2">
            <div className="flex justify-between items-center text-xs font-semibold text-zinc-400">
              <span>Glow Size (Blur)</span>
              <span className="text-emerald-400">{blur}px</span>
            </div>
            <Slider
              min={0}
              max={50}
              step={1}
              value={[blur]}
              onValueChange={(val) => handleChange({ blur: val[0] })}
            />
          </div>

          {/* Glow Opacity */}
          <div className="flex flex-col gap-2">
            <div className="flex justify-between items-center text-xs font-semibold text-zinc-400">
              <span>Glow Opacity</span>
              <span className="text-emerald-400">{Math.round(opacity * 100)}%</span>
            </div>
            <Slider
              min={0}
              max={1}
              step={0.05}
              value={[opacity]}
              onValueChange={(val) => handleChange({ opacity: val[0] })}
            />
          </div>
        </div>
      )}
    </div>
  );
}
