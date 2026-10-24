import React from "react";
import { Checkbox } from "@/components/ui/checkbox";
import { RotateCcw } from "lucide-react";
import { ControlRow } from "../color-controls";
import type { SectionProps } from "./types";

export interface VignetteSectionProps extends SectionProps {
  resetVignette: () => void;
}

export const VignetteSection: React.FC<VignetteSectionProps> = ({
  getParam,
  updateParam,
  setRefreshKey,
  resetVignette,
}) => {
  return (
    <div className="border-b border-border/20">
      <div className="flex items-center gap-2 px-2 py-1.5">
        <Checkbox
          checked={getParam("vignette.enabled", true)}
          onCheckedChange={(c) => updateParam("vignette.enabled", !!c)}
          className="w-3.5 h-3.5"
        />
        <span className="text-[10px] font-medium flex-1">Vignette</span>
        <button onClick={resetVignette} className="text-muted-foreground hover:text-white">
          <RotateCcw className="w-3 h-3" />
        </button>
      </div>
      
      {getParam("vignette.enabled", true) && (
        <div className="px-3 pb-2 space-y-1.5">
          <ControlRow
            label="Amount"
            value={getParam("vignette.amount", 0)}
            min={-100}
            max={100}
            onChange={(v) => updateParam("vignette.amount", v)}
            onReset={() => { updateParam("vignette.amount", 0); setRefreshKey(k => k + 1); }}
          />
          <ControlRow
            label="Midpoint"
            value={getParam("vignette.midpoint", 50)}
            min={0}
            max={100}
            onChange={(v) => updateParam("vignette.midpoint", v)}
            onReset={() => { updateParam("vignette.midpoint", 50); setRefreshKey(k => k + 1); }}
          />
          <ControlRow
            label="Roundness"
            value={getParam("vignette.roundness", 0)}
            min={-100}
            max={100}
            onChange={(v) => updateParam("vignette.roundness", v)}
            onReset={() => { updateParam("vignette.roundness", 0); setRefreshKey(k => k + 1); }}
          />
          <ControlRow
            label="Feather"
            value={getParam("vignette.feather", 50)}
            min={0}
            max={100}
            onChange={(v) => updateParam("vignette.feather", v)}
            onReset={() => { updateParam("vignette.feather", 50); setRefreshKey(k => k + 1); }}
          />
          <div className="flex items-center gap-2 mt-1">
            <input 
              type="checkbox" 
              checked={getParam("vignette.invert", false)} 
              onChange={(e) => updateParam("vignette.invert", e.target.checked)}
              className="w-3.5 h-3.5 accent-primary cursor-pointer" 
            />
            <span className="text-[9px] text-muted-foreground">Invert</span>
          </div>
        </div>
      )}
    </div>
  );
};
