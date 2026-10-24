import React from "react";
import { Checkbox } from "@/components/ui/checkbox";
import { RotateCcw, Pipette } from "lucide-react";
import { cn } from "@/lib/utils";
import { ColorWheel, RangeSlider, ControlRow } from "../color-controls";
import type { SectionProps } from "./types";

export interface HslSectionProps extends SectionProps {
  resetHSLSecondary: () => void;
  hslEyedropper: any;
  clipId: string;
  effectId: string;
}

export const HslSection: React.FC<HslSectionProps> = ({
  getParam,
  updateParam,
  setRefreshKey,
  resetHSLSecondary,
  hslEyedropper,
  clipId,
  effectId,
}) => {
  return (
    <div className="border-b border-border/20">
      <div className="flex items-center gap-2 px-2 py-1.5">
        <Checkbox
          checked={getParam("hslSecondary.enabled", true)}
          onCheckedChange={(c) => updateParam("hslSecondary.enabled", !!c)}
          className="w-3.5 h-3.5"
        />
        <span className="text-[10px] font-medium flex-1">HSL Secondary</span>
        <button onClick={resetHSLSecondary} className="text-muted-foreground hover:text-white">
          <RotateCcw className="w-3 h-3" />
        </button>
      </div>
      
      {getParam("hslSecondary.enabled", true) && (
        <div className="px-3 pb-2 space-y-2">
          {/* Key - Set/Add/Remove eyedropper buttons */}
          <div className="text-[8px] text-muted-foreground font-medium mb-1">Key</div>
          <div className="flex gap-1 mb-2">
            <button
              onClick={() => {
                if (hslEyedropper.active && hslEyedropper.mode === "set") {
                  hslEyedropper.cancel();
                  return;
                }
                hslEyedropper.activate("set", { clipId, effectId });
              }}
              className={cn(
                "flex items-center gap-1 px-2 py-1 rounded text-[8px] hover:bg-muted/50",
                hslEyedropper.active && hslEyedropper.mode === "set"
                  ? "bg-primary text-white"
                  : "bg-muted/30",
              )}
              title="Click then click the preview to sample a color and replace the key"
            >
              <Pipette className="w-3 h-3" /> Set
            </button>
            <button
              onClick={() => {
                if (hslEyedropper.active && hslEyedropper.mode === "add") {
                  hslEyedropper.cancel();
                  return;
                }
                hslEyedropper.activate("add", { clipId, effectId });
              }}
              className={cn(
                "px-2 py-1 rounded text-[8px] hover:bg-muted/50",
                hslEyedropper.active && hslEyedropper.mode === "add"
                  ? "bg-emerald-500 text-white"
                  : "bg-muted/30",
              )}
              title="Click then click the preview to widen the key to include this color"
            >
              Add
            </button>
            <button
              onClick={() => {
                if (hslEyedropper.active && hslEyedropper.mode === "remove") {
                  hslEyedropper.cancel();
                  return;
                }
                hslEyedropper.activate("remove", { clipId, effectId });
              }}
              className={cn(
                "px-2 py-1 rounded text-[8px] hover:bg-muted/50",
                hslEyedropper.active && hslEyedropper.mode === "remove"
                  ? "bg-rose-500 text-white"
                  : "bg-muted/30",
              )}
              title="Click then click the preview to exclude this color from the key"
            >
              Remove
            </button>
          </div>
          {hslEyedropper.active && (
            <div className="text-[8px] text-amber-400 mb-1.5">
              Click the preview to {hslEyedropper.mode === "set" ? "set" : hslEyedropper.mode === "add" ? "add to" : "remove from"} the key. Press Esc to cancel.
            </div>
          )}
          
          {/* H/S/L Range bars */}
          <div className="flex items-center gap-2 mt-2 mb-1">
            <span className="text-[8px] text-muted-foreground font-medium flex-1">HSL Range</span>
            {(() => {
              const showMask = getParam("hslSecondary.correction.showMask", true);
              const mode = getParam("hslSecondary.correction.colorOrGray", "gray");
              const invert = getParam("hslSecondary.correction.invertMask", false);
              const enabled = getParam("hslSecondary.enabled", true);
              if (!enabled) return null;
              const modeLabel = mode === "colored" ? "Colored" : mode === "color" ? "Color" : "Gray";
              const bg = showMask ? "bg-emerald-600" : "bg-zinc-600";
              return (
                <span
                  className={`text-[8px] px-1.5 py-0.5 rounded ${bg} text-white font-medium`}
                  title={showMask
                    ? "Mask preview visible. Invert is " + (invert ? "ON." : "off.")
                    : "Mask preview hidden. Tick 'Show Mask' to see isolation."}
                >
                  {showMask ? `Mask: ${modeLabel}${invert ? " (inverted)" : ""}` : "Mask: hidden"}
                </span>
              );
            })()}
            {(() => {
              const setColor = getParam("hslSecondary.key.setColor", null);
              const addColors: string[] = getParam("hslSecondary.key.addColors", []) || [];
              const swatch = setColor ?? addColors[addColors.length - 1] ?? null;
              if (!swatch) return null;
              return (
                <div className="flex items-center gap-1">
                  <div
                    style={{
                      width: 12,
                      height: 12,
                      borderRadius: 2,
                      border: "1px solid rgba(255,255,255,0.4)",
                      background: swatch,
                    }}
                    title={`Current key color: ${swatch}`}
                  />
                  <span className="text-[8px] text-muted-foreground font-mono">{swatch}</span>
                </div>
              );
            })()}
          </div>
          <RangeSlider
            label="H"
            min={0}
            max={360}
            valueMin={getParam("hslSecondary.selector.hueRange.min", 0)}
            valueMax={getParam("hslSecondary.selector.hueRange.max", 360)}
            onChange={(min, max) => updateParam("hslSecondary.selector.hueRange", { min, max })}
            gradient="hue"
            onDoubleClickReset={() => updateParam("hslSecondary.selector.hueRange", { min: 0, max: 360 })}
          />
          <RangeSlider
            label="S"
            min={0}
            max={100}
            valueMin={getParam("hslSecondary.selector.saturationRange.min", 0)}
            valueMax={getParam("hslSecondary.selector.saturationRange.max", 100)}
            onChange={(min, max) => updateParam("hslSecondary.selector.saturationRange", { min, max })}
            gradient="saturation"
            saturationHue={getParam("hslSecondary.selector.hueRange.min", 0)}
            onDoubleClickReset={() => updateParam("hslSecondary.selector.saturationRange", { min: 0, max: 100 })}
          />
          <RangeSlider
            label="L"
            min={0}
            max={100}
            valueMin={getParam("hslSecondary.selector.lumaRange.min", 0)}
            valueMax={getParam("hslSecondary.selector.lumaRange.max", 100)}
            onChange={(min, max) => updateParam("hslSecondary.selector.lumaRange", { min, max })}
            gradient="luma"
            onDoubleClickReset={() => updateParam("hslSecondary.selector.lumaRange", { min: 0, max: 100 })}
          />
          
          {/* Mask preview controls */}
          <div className="flex flex-wrap items-center gap-2 mt-2">
            <label className="flex items-center gap-1.5 text-[9px] text-muted-foreground">
              <input
                type="checkbox"
                checked={getParam("hslSecondary.correction.showMask", true)}
                onChange={(e) => updateParam("hslSecondary.correction.showMask", e.target.checked)}
                className="w-3 h-3"
              />
              Show Mask
            </label>
            <select
              value={getParam("hslSecondary.correction.colorOrGray", "gray")}
              onChange={(e) => updateParam("hslSecondary.correction.colorOrGray", e.target.value)}
              className="text-[9px] bg-background border border-border/40 rounded px-1 py-0.5"
            >
              <option value="color">Color</option>
              <option value="gray">Gray</option>
              <option value="colored">Colored</option>
            </select>
            <label className="flex items-center gap-1.5 text-[9px] text-muted-foreground">
              <input
                type="checkbox"
                checked={getParam("hslSecondary.correction.invertMask", false)}
                onChange={(e) => updateParam("hslSecondary.correction.invertMask", e.target.checked)}
                className="w-3 h-3"
              />
              Invert
            </label>
            <button onClick={resetHSLSecondary} className="text-[8px] text-muted-foreground hover:text-white">
              Reset
            </button>
          </div>
          
          {/* Refine */}
          <div className="text-[8px] text-muted-foreground font-medium mt-2 mb-1">Refine</div>
          <ControlRow
            label="Denoise"
            value={getParam("hslSecondary.refine.denoise", 0)}
            min={0}
            max={100}
            onChange={(v) => updateParam("hslSecondary.refine.denoise", v)}
            onReset={() => { updateParam("hslSecondary.refine.denoise", 0); setRefreshKey(k => k + 1); }}
          />
          <ControlRow
            label="Blur"
            value={getParam("hslSecondary.refine.blur", 0)}
            min={0}
            max={100}
            onChange={(v) => updateParam("hslSecondary.refine.blur", v)}
            onReset={() => { updateParam("hslSecondary.refine.blur", 0); setRefreshKey(k => k + 1); }}
          />
          <ControlRow
            label="Feather"
            value={getParam("hslSecondary.refine.feather", 2)}
            min={0}
            max={100}
            onChange={(v) => updateParam("hslSecondary.refine.feather", v)}
            onReset={() => { updateParam("hslSecondary.refine.feather", 2); setRefreshKey(k => k + 1); }}
          />
          
          {/* Correction */}
          <div className="text-[8px] text-muted-foreground font-medium mt-2 mb-1">Correction</div>
          <div className="flex items-center gap-2 mb-2">
            <ColorWheel
              value={getParam("hslSecondary.correction.color", { r: 0, g: 0, b: 0 })}
              onChange={(c) => updateParam("hslSecondary.correction.color", c)}
              size={60}
            />
          </div>
          <ControlRow
            label="Temperature"
            value={getParam("hslSecondary.correction.temperature", 0)}
            min={-100}
            max={100}
            onChange={(v) => updateParam("hslSecondary.correction.temperature", v)}
            onReset={() => { updateParam("hslSecondary.correction.temperature", 0); setRefreshKey(k => k + 1); }}
          />
          <ControlRow
            label="Tint"
            value={getParam("hslSecondary.correction.tint", 0)}
            min={-100}
            max={100}
            onChange={(v) => updateParam("hslSecondary.correction.tint", v)}
            onReset={() => { updateParam("hslSecondary.correction.tint", 0); setRefreshKey(k => k + 1); }}
          />
          <ControlRow
            label="Contrast"
            value={getParam("hslSecondary.correction.contrast", 0)}
            min={-100}
            max={100}
            onChange={(v) => updateParam("hslSecondary.correction.contrast", v)}
            onReset={() => { updateParam("hslSecondary.correction.contrast", 0); setRefreshKey(k => k + 1); }}
          />
          <ControlRow
            label="Sharpen"
            value={getParam("hslSecondary.correction.sharpen", 0)}
            min={0}
            max={100}
            onChange={(v) => updateParam("hslSecondary.correction.sharpen", v)}
            onReset={() => { updateParam("hslSecondary.correction.sharpen", 0); setRefreshKey(k => k + 1); }}
          />
          <ControlRow
            label="Saturation"
            value={getParam("hslSecondary.correction.saturation", 0)}
            min={-100}
            max={100}
            onChange={(v) => updateParam("hslSecondary.correction.saturation", v)}
            onReset={() => { updateParam("hslSecondary.correction.saturation", 0); setRefreshKey(k => k + 1); }}
          />
          <p className="text-[8px] text-muted-foreground/80 italic mt-1.5 leading-snug">
            Tip: untick <span className="font-semibold not-italic">Show Mask</span> above to preview the actual color correction on the selected pixels.
          </p>
        </div>
      )}
    </div>
  );
};
