"use client";

import React from "react";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { Slider } from "@/components/ui/slider";
import { Input } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import ColorPicker from "@/components/color-picker";
import { useEngineDispatch } from "../../engine/engine-provider";
import { updateDetails } from "../../engine/commands";

interface SubtitleBackgroundBoxProps {
  clipId: string;
  details: Record<string, any>;
}

export function SubtitleBackgroundBox({ clipId, details }: SubtitleBackgroundBoxProps) {
  const dispatch = useEngineDispatch();

  const enabled = details.boxBackgroundEnabled || false;
  const boxStyle = details.boxStyle || "rounded";
  const boxColor = details.boxColor || "#000000";
  const boxOpacity = details.boxOpacity !== undefined ? details.boxOpacity : 0.8;
  const boxPaddingX = details.boxPaddingX !== undefined ? details.boxPaddingX : 16;
  const boxPaddingY = details.boxPaddingY !== undefined ? details.boxPaddingY : 8;
  const boxRadius = details.boxRadius !== undefined ? details.boxRadius : 8;
  const boxBorderWidth = details.boxBorderWidth || 0;
  const boxBorderColor = details.boxBorderColor || "#ffffff";

  const handleChange = (updates: Record<string, any>) => {
    dispatch(updateDetails(clipId, updates));
  };

  return (
    <div className="flex flex-col gap-4 py-2 text-zinc-100">
      {/* Enable Toggle */}
      <div className="flex items-center justify-between pb-2 border-b border-zinc-800">
        <div className="flex flex-col gap-0.5">
          <Label className="text-sm font-semibold">Background Box</Label>
          <span className="text-[10px] text-zinc-500">Add a backplate behind the caption text</span>
        </div>
        <Switch
          checked={enabled}
          onCheckedChange={(val) => handleChange({ boxBackgroundEnabled: val })}
        />
      </div>

      {enabled && (
        <div className="space-y-4 pt-1 animate-in fade-in duration-200">
          {/* Style Selector */}
          <div className="flex items-center gap-4">
            <span className="text-xs font-semibold text-zinc-400 w-24">Box Style</span>
            <div className="flex-1">
              <Select
                value={boxStyle}
                onValueChange={(val) => handleChange({ boxStyle: val })}
              >
                <SelectTrigger className="h-8 bg-zinc-900 border-zinc-800">
                  <SelectValue placeholder="Style" />
                </SelectTrigger>
                <SelectContent className="bg-zinc-900 border-zinc-800 text-zinc-100">
                  <SelectItem value="rectangle">Rectangle</SelectItem>
                  <SelectItem value="rounded">Rounded</SelectItem>
                  <SelectItem value="pill">Pill</SelectItem>
                  <SelectItem value="glass">Glassmorphism</SelectItem>
                </SelectContent>
              </Select>
            </div>
          </div>

          {/* Background Color (not active for glass style) */}
          {boxStyle !== "glass" && (
            <div className="flex items-center gap-4">
              <span className="text-xs font-semibold text-zinc-400 w-24">Box Color</span>
              <div className="flex-1">
                <Popover>
                  <PopoverTrigger asChild>
                    <div className="relative cursor-pointer">
                      <div
                        style={{ backgroundColor: boxColor }}
                        className="absolute left-1 top-1.5 h-5 w-5 rounded-md border border-zinc-700"
                      />
                      <Input
                        className="pointer-events-none h-8 pl-8 bg-zinc-900 border-zinc-800 text-xs"
                        value={boxColor}
                        readOnly
                      />
                    </div>
                  </PopoverTrigger>
                  <PopoverContent side="bottom" align="end" className="z-[300] w-[280px] p-4 bg-zinc-950 border border-zinc-800">
                    <ColorPicker
                      value={boxColor}
                      format="hex"
                      solid={true}
                      gradient={false}
                      onChange={(val) => handleChange({ boxColor: val })}
                    />
                  </PopoverContent>
                </Popover>
              </div>
            </div>
          )}

          {/* Opacity */}
          <div className="flex flex-col gap-2">
            <div className="flex justify-between items-center text-xs font-semibold text-zinc-400">
              <span>Opacity</span>
              <span className="text-emerald-400">{Math.round(boxOpacity * 100)}%</span>
            </div>
            <Slider
              min={0}
              max={1}
              step={0.05}
              value={[boxOpacity]}
              onValueChange={(val) => handleChange({ boxOpacity: val[0] })}
            />
          </div>

          {/* Padding X */}
          <div className="flex flex-col gap-2">
            <div className="flex justify-between items-center text-xs font-semibold text-zinc-400">
              <span>Horizontal Padding (Padding X)</span>
              <span className="text-emerald-400">{boxPaddingX}px</span>
            </div>
            <Slider
              min={0}
              max={100}
              step={1}
              value={[boxPaddingX]}
              onValueChange={(val) => handleChange({ boxPaddingX: val[0] })}
            />
          </div>

          {/* Padding Y */}
          <div className="flex flex-col gap-2">
            <div className="flex justify-between items-center text-xs font-semibold text-zinc-400">
              <span>Vertical Padding (Padding Y)</span>
              <span className="text-emerald-400">{boxPaddingY}px</span>
            </div>
            <Slider
              min={0}
              max={50}
              step={1}
              value={[boxPaddingY]}
              onValueChange={(val) => handleChange({ boxPaddingY: val[0] })}
            />
          </div>

          {/* Corner Radius (if rounded) */}
          {boxStyle === "rounded" && (
            <div className="flex flex-col gap-2">
              <div className="flex justify-between items-center text-xs font-semibold text-zinc-400">
                <span>Corner Radius</span>
                <span className="text-emerald-400">{boxRadius}px</span>
              </div>
              <Slider
                min={0}
                max={40}
                step={1}
                value={[boxRadius]}
                onValueChange={(val) => handleChange({ boxRadius: val[0] })}
              />
            </div>
          )}

          {/* Border Settings */}
          <div className="flex flex-col gap-3 pt-2 border-t border-zinc-900">
            <Label className="text-xs font-semibold text-zinc-400">Border Settings</Label>
            
            {/* Border Width */}
            <div className="flex flex-col gap-2">
              <div className="flex justify-between items-center text-xs text-zinc-500">
                <span>Border Width</span>
                <span className="text-zinc-300">{boxBorderWidth}px</span>
              </div>
              <Slider
                min={0}
                max={10}
                step={1}
                value={[boxBorderWidth]}
                onValueChange={(val) => handleChange({ boxBorderWidth: val[0] })}
              />
            </div>

            {/* Border Color */}
            {boxBorderWidth > 0 && (
              <div className="flex items-center gap-4">
                <span className="text-xs text-zinc-500 w-24">Border Color</span>
                <div className="flex-1">
                  <Popover>
                    <PopoverTrigger asChild>
                      <div className="relative cursor-pointer">
                        <div
                          style={{ backgroundColor: boxBorderColor }}
                          className="absolute left-1 top-1.5 h-5 w-5 rounded-md border border-zinc-700"
                        />
                        <Input
                          className="pointer-events-none h-8 pl-8 bg-zinc-900 border-zinc-800 text-xs"
                          value={boxBorderColor}
                          readOnly
                        />
                      </div>
                    </PopoverTrigger>
                    <PopoverContent side="bottom" align="end" className="z-[300] w-[280px] p-4 bg-zinc-950 border border-zinc-800">
                      <ColorPicker
                        value={boxBorderColor}
                        format="hex"
                        solid={true}
                        gradient={false}
                        onChange={(val) => handleChange({ boxBorderColor: val })}
                      />
                    </PopoverContent>
                  </Popover>
                </div>
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
