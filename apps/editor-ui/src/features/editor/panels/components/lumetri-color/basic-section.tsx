import React from "react";
import { Checkbox } from "@/components/ui/checkbox";
import { RotateCcw } from "lucide-react";
import { ControlRow } from "../color-controls";
import type { SectionProps } from "./types";
import { INPUT_LUT_OPTIONS } from "../../../engine/lumetri-types/model";

export interface BasicSectionProps extends SectionProps {
  resetBasicCorrection: () => void;
}

export const BasicSection: React.FC<BasicSectionProps> = ({
  getParam,
  updateParam,
  setRefreshKey,
  resetBasicCorrection,
}) => {
  const storedLut = String(getParam("basicCorrection.inputLut", "none") ?? "none");
  const knownLut = storedLut === "none" || INPUT_LUT_OPTIONS.some((o) => o.value === storedLut);
  return (
    <div className="border-b border-border/20">
      <div className="flex items-center gap-2 px-2 py-1.5">
        <Checkbox
          checked={getParam("basicCorrection.enabled", true)}
          onCheckedChange={(c) => updateParam("basicCorrection.enabled", !!c)}
          className="w-3.5 h-3.5"
        />
        <span className="text-[10px] font-medium flex-1">Basic Correction</span>
        <button onClick={resetBasicCorrection} className="text-muted-foreground hover:text-white">
          <RotateCcw className="w-3 h-3" />
        </button>
      </div>
      
      {getParam("basicCorrection.enabled", true) && (
        <div className="px-3 pb-2 space-y-1.5">
          <div className="flex items-center gap-2">
            <span className="text-[9px] text-muted-foreground w-16">Input LUT</span>
            <select
              value={storedLut}
              onChange={(e) => updateParam("basicCorrection.inputLut", e.target.value)}
              className="flex-1 text-[9px] bg-background border border-border/40 rounded px-1 py-0.5"
              title={knownLut ? undefined : "Legacy Input LUT: no native transform available"}
            >
              <option value="none">None</option>
              {INPUT_LUT_OPTIONS.map((lut) => (
                <option key={lut.value} value={lut.value}>{lut.label}</option>
              ))}
              {!knownLut && (
                <option value={storedLut} disabled>
                  Legacy: {storedLut} (identity)
                </option>
              )}
            </select>
          </div>
          
          <div className="text-[8px] text-muted-foreground font-medium mt-2 mb-1">Color</div>
          <ControlRow
            label="Temperature"
            value={getParam("basicCorrection.whiteBalance.temperature", 0)}
            min={-100}
            max={100}
            onChange={(v) => updateParam("basicCorrection.whiteBalance.temperature", v)}
            onReset={() => { updateParam("basicCorrection.whiteBalance.temperature", 0); setRefreshKey(k => k + 1); }}
          />
          <ControlRow
            label="Tint"
            value={getParam("basicCorrection.whiteBalance.tint", 0)}
            min={-100}
            max={100}
            onChange={(v) => updateParam("basicCorrection.whiteBalance.tint", v)}
            onReset={() => { updateParam("basicCorrection.whiteBalance.tint", 0); setRefreshKey(k => k + 1); }}
          />
          <ControlRow
            label="Saturation"
            value={getParam("basicCorrection.whiteBalance.saturation", 100)}
            min={0}
            max={200}
            unit="%"
            onChange={(v) => updateParam("basicCorrection.whiteBalance.saturation", v)}
            onReset={() => { updateParam("basicCorrection.whiteBalance.saturation", 100); setRefreshKey(k => k + 1); }}
          />
          
          <div className="text-[8px] text-muted-foreground font-medium mt-2 mb-1">Light</div>
          <ControlRow
            label="Exposure"
            value={getParam("basicCorrection.light.exposure", 0)}
            min={-5}
            max={5}
            step={0.01}
            onChange={(v) => updateParam("basicCorrection.light.exposure", v)}
            onReset={() => { updateParam("basicCorrection.light.exposure", 0); setRefreshKey(k => k + 1); }}
          />
          <ControlRow
            label="Contrast"
            value={getParam("basicCorrection.light.contrast", 0)}
            min={-100}
            max={100}
            onChange={(v) => updateParam("basicCorrection.light.contrast", v)}
            onReset={() => { updateParam("basicCorrection.light.contrast", 0); setRefreshKey(k => k + 1); }}
          />
          <ControlRow
            label="Highlights"
            value={getParam("basicCorrection.light.highlights", 0)}
            min={-100}
            max={100}
            onChange={(v) => updateParam("basicCorrection.light.highlights", v)}
            onReset={() => { updateParam("basicCorrection.light.highlights", 0); setRefreshKey(k => k + 1); }}
          />
          <ControlRow
            label="Shadows"
            value={getParam("basicCorrection.light.shadows", 0)}
            min={-100}
            max={100}
            onChange={(v) => updateParam("basicCorrection.light.shadows", v)}
            onReset={() => { updateParam("basicCorrection.light.shadows", 0); setRefreshKey(k => k + 1); }}
          />
          <ControlRow
            label="Whites"
            value={getParam("basicCorrection.light.whites", 0)}
            min={-100}
            max={100}
            onChange={(v) => updateParam("basicCorrection.light.whites", v)}
            onReset={() => { updateParam("basicCorrection.light.whites", 0); setRefreshKey(k => k + 1); }}
          />
          <ControlRow
            label="Blacks"
            value={getParam("basicCorrection.light.blacks", 0)}
            min={-100}
            max={100}
            onChange={(v) => updateParam("basicCorrection.light.blacks", v)}
            onReset={() => { updateParam("basicCorrection.light.blacks", 0); setRefreshKey(k => k + 1); }}
          />
        </div>
      )}
    </div>
  );
};
