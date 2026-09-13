/**
 * tool-rail.tsx
 *
 * Vertical icon rail on the left of the Color Workspace.
 * Each button represents a "mode" that changes the controls shown
 * in the right-hand inspector. The rails mirrors the reference image:
 * Primary | Wheels | Curves | HSL | Qualifier | LUT | ASC CDL | Vignette.
 * Every entry maps to an existing per-clip effect — the rail only
 * changes which effect controls are exposed, it never creates a second
 * color system.
 */
import {
  CircleDot,
  Disc,
  LineChart,
  Layers3,
  ScanSearch,
  FileImage,
  SlidersHorizontal,
  Aperture,
} from "lucide-react";
import { cn } from "@/lib/utils";

export type ColorToolId =
  | "primary"
  | "wheels"
  | "curves"
  | "hsl"
  | "qualifier"
  | "lut"
  | "asc-cdl"
  | "vignette";

export interface ColorToolDef {
  id: ColorToolId;
  label: string;
  Icon: React.ComponentType<{ className?: string }>;
}

export const COLOR_TOOLS: ColorToolDef[] = [
  { id: "primary", label: "Primary", Icon: CircleDot },
  { id: "wheels", label: "Wheels", Icon: Disc },
  { id: "curves", label: "Curves", Icon: LineChart },
  { id: "hsl", label: "HSL", Icon: Layers3 },
  { id: "qualifier", label: "Qualifier", Icon: ScanSearch },
  { id: "lut", label: "LUT", Icon: FileImage },
  { id: "asc-cdl", label: "ASC CDL", Icon: SlidersHorizontal },
  { id: "vignette", label: "Vignette", Icon: Aperture },
];

interface ToolRailProps {
  active: ColorToolId;
  onChange: (id: ColorToolId) => void;
}

export function ToolRail({ active, onChange }: ToolRailProps) {
  return (
    <div className="flex flex-col items-stretch py-2 gap-1 w-12 bg-card border-r border-border/60">
      {COLOR_TOOLS.map(({ id, label, Icon }) => {
        const isActive = id === active;
        return (
          <button
            key={id}
            onClick={() => onChange(id)}
            title={label}
            className={cn(
              "flex flex-col items-center justify-center gap-0.5 mx-1 px-1 py-1.5 rounded text-[9px] leading-none transition-colors",
              isActive
                ? "bg-primary/15 text-primary border border-primary/40"
                : "text-muted-foreground hover:text-foreground hover:bg-accent/40 border border-transparent"
            )}
          >
            <Icon className="w-4 h-4" />
            <span className="text-center leading-tight">{label}</span>
          </button>
        );
      })}
    </div>
  );
}
