/**
 * viewer-bar.tsx
 *
 * Top control bar of the central preview region in the Color Workspace.
 * Includes Viewer dropdown (Fit), View Options button, and a
 * Compare mode switcher (Original / Grade / Split / Side by Side / Wipe).
 */
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Button } from "@/components/ui/button";
import { Settings2 } from "lucide-react";
import { cn } from "@/lib/utils";

export type CompareMode = "original" | "grade" | "split" | "sbs" | "wipe";

const COMPARE_OPTIONS: { value: CompareMode; label: string }[] = [
  { value: "original", label: "Original" },
  { value: "grade", label: "Grade" },
  { value: "split", label: "Split" },
  { value: "sbs", label: "Side by Side" },
  { value: "wipe", label: "Wipe" },
];

interface ViewerBarProps {
  compare: CompareMode;
  onCompareChange: (c: CompareMode) => void;
}

export function ViewerBar({ compare, onCompareChange }: ViewerBarProps) {
  return (
    <div className="flex items-center justify-between gap-2 px-2 py-1 border-b border-border/40 bg-card/40 text-[10px]">
      {/* Left: Viewer controls */}
      <div className="flex items-center gap-1.5">
        <span className="text-muted-foreground">Viewer</span>
        <Select defaultValue="fit">
          <SelectTrigger className="h-5 w-[80px] text-[10px]">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="fit" className="text-[10px]">Fit</SelectItem>
            <SelectItem value="fill" className="text-[10px]">Fill</SelectItem>
            <SelectItem value="50" className="text-[10px]">50%</SelectItem>
            <SelectItem value="100" className="text-[10px]">100%</SelectItem>
            <SelectItem value="200" className="text-[10px]">200%</SelectItem>
          </SelectContent>
        </Select>
        <Button variant="ghost" size="icon" className="h-5 w-5" title="View options">
          <Settings2 className="w-3.5 h-3.5" />
        </Button>
      </div>

      {/* Right: Compare mode switcher */}
      <div className="flex items-center gap-1">
        {COMPARE_OPTIONS.map((opt) => {
          const isActive = compare === opt.value;
          return (
            <button
              key={opt.value}
              onClick={() => onCompareChange(opt.value)}
              className={cn(
                "px-2 py-0.5 rounded text-[10px] border",
                isActive
                  ? "bg-primary text-primary-foreground border-primary"
                  : "border-border/60 text-muted-foreground hover:text-foreground"
              )}
            >
              {opt.label}
            </button>
          );
        })}
      </div>
    </div>
  );
}
