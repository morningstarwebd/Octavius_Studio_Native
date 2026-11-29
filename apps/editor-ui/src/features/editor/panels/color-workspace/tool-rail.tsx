"use client";

import React from "react";
import {
  AutoColorIcon,
  Image as ImageIcon,
  Box,
  Disc,
  LineChart,
  Pipette,
  CircleDot,
  Crosshair,
  Crop,
  GitBranch,
  Settings,
} from "@/components/shared/premium-lucide";
import { cn } from "@/lib/utils";

export type ColorToolId =
  | "primary"
  | "gallery"
  | "lut"
  | "wheels"
  | "curves"
  | "hsl"
  | "qualifier"
  | "asc-cdl"
  | "vignette"
  | "mask"
  | "tracker"
  | "sizing"
  | "nodes";

export interface ColorToolDef {
  id: ColorToolId;
  label: string;
  Icon: React.ComponentType<{ className?: string }>;
}

export const COLOR_TOOLS: ColorToolDef[] = [
  { id: "gallery", label: "Gallery & Stills", Icon: ImageIcon },
  { id: "lut", label: "3D LUTs", Icon: Box },
  { id: "wheels", label: "Color Wheels", Icon: Disc },
  { id: "curves", label: "RGB Curves", Icon: LineChart },
  { id: "qualifier", label: "HSL Qualifier", Icon: Pipette },
  { id: "mask", label: "Power Windows / Mask", Icon: CircleDot },
  { id: "tracker", label: "Window Tracker", Icon: Crosshair },
  { id: "sizing", label: "Input Sizing", Icon: Crop },
  { id: "nodes", label: "Node Tree", Icon: GitBranch },
];

interface ToolRailProps {
  active: ColorToolId;
  onChange: (id: ColorToolId) => void;
}

export function ToolRail({ active, onChange }: ToolRailProps) {
  return (
    <div className="flex flex-col items-center justify-between py-2 w-9 bg-[#0e0f14] border-r border-[#1e202a] select-none h-full flex-shrink-0 z-20">
      {/* Top action: Sparkles / AI Primary Color Engine matching reference image */}
      <div className="flex flex-col items-center gap-2 w-full">
        <button
          type="button"
          onClick={() => onChange("primary")}
          title="Auto Color / Primary Grade (Ctrl+Shift+A)"
          className={cn(
            "w-6.5 h-6.5 rounded-[4px] flex items-center justify-center transition-colors bg-[#9333ea] text-white shadow-md shadow-purple-900/50 ring-1 ring-purple-400/40 hover:bg-[#a855f7]"
          )}
        >
          <AutoColorIcon className="w-3.5 h-3.5" />
        </button>

        <div className="w-5 h-[1px] bg-[#1e202a]" />

        {/* Tool icons stack */}
        <div className="flex flex-col items-center gap-1.5 w-full">
          {COLOR_TOOLS.map(({ id, label, Icon }) => {
            const isActive = id === active;
            return (
              <button
                key={id}
                onClick={() => onChange(id)}
                title={label}
                className={cn(
                  "w-6.5 h-6.5 rounded-[4px] flex items-center justify-center transition-colors",
                  isActive
                    ? "bg-[#9333ea] text-white shadow-md shadow-purple-900/50 ring-1 ring-purple-400/40"
                    : "text-zinc-400 hover:text-zinc-200 hover:bg-[#181a24]"
                )}
              >
                <Icon className="w-3.5 h-3.5" />
              </button>
            );
          })}
        </div>
      </div>

      {/* Settings bottom icon */}
      <div className="flex flex-col items-center gap-1 w-full pt-1.5 border-t border-[#1a1c24]">
        <button
          type="button"
          title="Color Management & Scopes Settings"
          className="w-6.5 h-6.5 rounded flex items-center justify-center text-zinc-500 hover:text-zinc-200 hover:bg-[#181a24] transition-colors"
        >
          <Settings className="w-3.5 h-3.5" />
        </button>
      </div>
    </div>
  );
}
