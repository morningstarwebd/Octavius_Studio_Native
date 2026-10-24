import React from "react";
import { Checkbox } from "@/components/ui/checkbox";
import { RotateCcw } from "lucide-react";
import { ControlRow, ColorWheel } from "../color-controls";
import type { SectionProps } from "./types";

export interface CreativeSectionProps extends SectionProps {
  resetCreative: () => void;
}

export const CreativeSection: React.FC<CreativeSectionProps> = ({
  getParam,
  updateParam,
  setRefreshKey,
  resetCreative,
}) => {
  return (
    <div className="border-b border-border/20">
      <div className="flex items-center gap-2 px-2 py-1.5">
        <Checkbox
          checked={getParam("creative.enabled", true)}
          onCheckedChange={(c) => updateParam("creative.enabled", !!c)}
          className="w-3.5 h-3.5"
        />
        <span className="text-[10px] font-medium flex-1">Creative</span>
        <button onClick={resetCreative} className="text-muted-foreground hover:text-white">
          <RotateCcw className="w-3 h-3" />
        </button>
      </div>
      
      {getParam("creative.enabled", true) && (
        <div className="px-3 pb-2 space-y-1.5">
          <div className="flex items-center gap-2">
            <span className="text-[9px] text-muted-foreground w-16">Look</span>
            <select
              value={getParam("creative.look", "none")}
              onChange={(e) => updateParam("creative.look", e.target.value)}
              className="flex-1 text-[9px] bg-background border border-border/40 rounded px-1 py-0.5"
            >
              <option value="none">None</option>
              <option value="cinematic">Cinematic</option>
              <option value="vintage">Vintage</option>
              <option value="bw">B&W</option>
              <option value="vibrant">Vibrant</option>
              <option value="muted">Muted</option>
              <option value="film">Film</option>
              <option value="warm">Warm</option>
              <option value="cool">Cool</option>
              <option value="high-contrast">High Contrast</option>
              <option value="faded">Faded</option>
            </select>
          </div>
          
          <div className="flex items-center gap-2 mt-2">
            <span className="text-[9px] text-muted-foreground w-16">Color Space</span>
            <select
              value={getParam("creative.colorSpace", "rec709")}
              onChange={(e) => updateParam("creative.colorSpace", e.target.value)}
              className="flex-1 text-[9px] bg-background border border-border/40 rounded px-1 py-0.5"
            >
              <option value="rec709">Rec.709</option>
              <option value="rec2020">Rec.2020</option>
              <option value="p3-dci">P3 DCI</option>
              <option value="p3-d65">P3 D65</option>
              <option value="srgb">sRGB</option>
            </select>
          </div>
          
          <ControlRow
            label="Intensity"
            value={getParam("creative.intensity", 100)}
            min={0}
            max={100}
            unit="%"
            onChange={(v) => updateParam("creative.intensity", v)}
            onReset={() => { updateParam("creative.intensity", 100); setRefreshKey(k => k + 1); }}
          />
          
          <div className="text-[8px] text-muted-foreground font-medium mt-2 mb-1">Adjustments</div>
          <ControlRow
            label="Faded Film"
            value={getParam("creative.adjustments.fadedFilm", 0)}
            min={0}
            max={100}
            onChange={(v) => updateParam("creative.adjustments.fadedFilm", v)}
            onReset={() => { updateParam("creative.adjustments.fadedFilm", 0); setRefreshKey(k => k + 1); }}
          />
          <ControlRow
            label="Sharpen"
            value={getParam("creative.adjustments.sharpen", 0)}
            min={0}
            max={100}
            onChange={(v) => updateParam("creative.adjustments.sharpen", v)}
            onReset={() => { updateParam("creative.adjustments.sharpen", 0); setRefreshKey(k => k + 1); }}
          />
          <ControlRow
            label="Vibrance"
            value={getParam("creative.adjustments.vibrance", 0)}
            min={-100}
            max={100}
            onChange={(v) => updateParam("creative.adjustments.vibrance", v)}
            onReset={() => { updateParam("creative.adjustments.vibrance", 0); setRefreshKey(k => k + 1); }}
          />
          <ControlRow
            label="Saturation"
            value={getParam("creative.adjustments.saturation", 0)}
            min={-100}
            max={100}
            onChange={(v) => updateParam("creative.adjustments.saturation", v)}
            onReset={() => { updateParam("creative.adjustments.saturation", 0); setRefreshKey(k => k + 1); }}
          />
          
          <div className="text-[8px] text-muted-foreground font-medium mt-2 mb-1">Tint</div>
          <div className="flex items-center gap-2">
            <ColorWheel
              value={getParam("creative.shadowTint", { r: 0, g: 0, b: 0 })}
              onChange={(c) => updateParam("creative.shadowTint", c)}
              outerRing
              ringRotation={180}
            />
            <ColorWheel
              value={getParam("creative.highlightTint", { r: 0, g: 0, b: 0 })}
              onChange={(c) => updateParam("creative.highlightTint", c)}
              outerRing
              ringRotation={180}
            />
          </div>
          <ControlRow
            label="Tint Balance"
            value={getParam("creative.tintBalance", 0)}
            min={-100}
            max={100}
            onChange={(v) => updateParam("creative.tintBalance", v)}
            onReset={() => { updateParam("creative.tintBalance", 0); setRefreshKey(k => k + 1); }}
          />
        </div>
      )}
    </div>
  );
};
