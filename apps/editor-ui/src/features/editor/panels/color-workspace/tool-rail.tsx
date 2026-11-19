"use client";

import React from "react";
import {
  Sparkles,
  GitBranch,
  Disc,
  LineChart,
  Pipette,
  Circle,
  Crosshair,
  Move,
  Settings,
} from "lucide-react";
import { cn } from "@/lib/utils";

export type ColorToolId =
  | "primary"
  | "gallery"
  | "nodes"
  | "wheels"
  | "curves"
  | "hsl"
  | "qualifier"
  | "lut"
  | "asc-cdl"
  | "vignette"
  | "mask"
  | "tracker"
  | "sizing";

export interface ColorToolDef {
  id: ColorToolId;
  label: string;
  Icon: React.ComponentType<{ className?: string }>;
}

export const COLOR_TOOLS: ColorToolDef[] = [
  { id: "gallery", label: "Gallery", Icon: Sparkles },
  { id: "nodes", label: "Nodes", Icon: GitBranch },
  { id: "wheels", label: "Wheels", Icon: Disc },
  { id: "curves", label: "Curves", Icon: LineChart },
  { id: "qualifier", label: "Qualifier", Icon: Pipette },
  { id: "mask", label: "Mask", Icon: Circle },
  { id: "tracker", label: "Tracker", Icon: Crosshair },
  { id: "sizing", label: "Sizing", Icon: Move },
];

interface ToolRailProps {
  active: ColorToolId;
  onChange: (id: ColorToolId) => void;
}

export function ToolRail({ active, onChange }: ToolRailProps) {
  return (
    <div className="flex flex-col items-center justify-between py-2 w-10 bg-[#101116] border-r border-[#20222a] select-none h-full flex-shrink-0">
      <div className="flex flex-col items-center gap-1.5 w-full">
        {COLOR_TOOLS.map(({ id, label, Icon }) => {
          const isActive = id === active;
          return (
            <button
              key={id}
              onClick={() => onChange(id)}
              title={label}
              className={cn(
                "w-7 h-7 rounded flex items-center justify-center transition-all",
                isActive
                  ? "bg-[#9333ea] text-white shadow-md shadow-purple-900/40"
                  : "text-zinc-400 hover:text-zinc-200 hover:bg-[#1a1c24]"
              )}
            >
              <Icon className="w-4 h-4" />
            </button>
          );
        })}
      </div>

      <div className="flex flex-col items-center gap-1 w-full pt-2 border-t border-[#1c1d25]">
        <button
          type="button"
          title="Color Settings"
          className="w-7 h-7 rounded flex items-center justify-center text-zinc-500 hover:text-zinc-200 hover:bg-[#1a1c24] transition-colors"
        >
          <Settings className="w-4 h-4" />
        </button>
      </div>
    </div>
  );
}
