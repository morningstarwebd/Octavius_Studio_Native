import React from "react";
import { Checkbox } from "@/components/ui/checkbox";
import { RotateCcw } from "lucide-react";
import { ColorWheel, AmountSlider } from "../color-controls";
import type { SectionProps } from "./types";

export interface WheelsSectionProps extends SectionProps {
  resetColorWheels: () => void;
}

export const WheelsSection: React.FC<WheelsSectionProps> = ({
  getParam,
  updateParam,
  resetColorWheels,
}) => {
  const [shadowBase, setShadowBase] = React.useState<{ r: number; g: number; b: number }>({ r: 0, g: 0, b: 0 });
  const [midtoneBase, setMidtoneBase] = React.useState<{ r: number; g: number; b: number }>({ r: 0, g: 0, b: 0 });
  const [highlightBase, setHighlightBase] = React.useState<{ r: number; g: number; b: number }>({ r: 0, g: 0, b: 0 });

  return (
    <div className="border-b border-border/20">
      <div className="flex items-center gap-2 px-2 py-1.5">
        <Checkbox
          checked={getParam("colorWheelsAndMatch.enabled", true)}
          onCheckedChange={(c) => updateParam("colorWheelsAndMatch.enabled", !!c)}
          className="w-3.5 h-3.5"
        />
        <span className="text-[10px] font-medium flex-1">Color Wheels</span>
        <button onClick={resetColorWheels} className="text-muted-foreground hover:text-white">
          <RotateCcw className="w-3 h-3" />
        </button>
      </div>
      
      {getParam("colorWheelsAndMatch.enabled", true) && (
        <div className="px-3 pb-2 space-y-2">
          {/* Match controls */}
          <div className="text-[8px] text-muted-foreground font-medium mb-1">Match</div>
          <div className="flex flex-wrap items-center gap-2 mb-2">
            <label className="flex items-center gap-1.5 text-[9px] text-muted-foreground">
              <input
                type="checkbox"
                checked={getParam("colorWheelsAndMatch.comparisonView", false)}
                onChange={(e) => updateParam("colorWheelsAndMatch.comparisonView", e.target.checked)}
                className="w-3 h-3"
              />
              Comparison View
            </label>
            <label className="flex items-center gap-1.5 text-[9px] text-muted-foreground">
              <input
                type="checkbox"
                checked={getParam("colorWheelsAndMatch.faceDetection", false)}
                onChange={(e) => updateParam("colorWheelsAndMatch.faceDetection", e.target.checked)}
                className="w-3 h-3"
              />
              Face Detection
            </label>
          </div>
          <button className="text-[9px] px-3 py-1 bg-primary/80 text-white rounded hover:bg-primary mb-3">
            Apply Match
          </button>
          
          <div className="text-[8px] text-muted-foreground font-medium mt-2 mb-1">Color Wheels</div>
          <div className="space-y-3">
            {/* Shadows */}
            <div className="flex items-stretch justify-center gap-2">
              <div className="flex flex-col items-center">
                <span className="text-[8px] text-muted-foreground mb-1">Shadows</span>
                <ColorWheel
                  value={shadowBase}
                  onChange={(c) => {
                    setShadowBase(c);
                    const amt = getParam("colorWheelsAndMatch.shadowsAmount", 0);
                    const scale = amt / 100;
                    updateParam("colorWheelsAndMatch.shadows", {
                      r: Math.round(c.r * scale),
                      g: Math.round(c.g * scale),
                      b: Math.round(c.b * scale),
                    });
                  }}
                  size={80}
                  outerRing
                />
              </div>
              <div className="h-[80px] w-[20px]">
                <AmountSlider
                  value={getParam("colorWheelsAndMatch.shadowsAmount", 0)}
                  onChange={(v) => {
                    updateParam("colorWheelsAndMatch.shadowsAmount", v);
                    const scale = v / 100;
                    updateParam("colorWheelsAndMatch.shadows", {
                      r: Math.round(shadowBase.r * scale),
                      g: Math.round(shadowBase.g * scale),
                      b: Math.round(shadowBase.b * scale),
                    });
                  }}
                  ariaLabel="Shadows amount"
                  vertical
                />
              </div>
            </div>
            
            {/* Midtones */}
            <div className="flex items-stretch justify-center gap-2">
              <div className="flex flex-col items-center">
                <span className="text-[8px] text-muted-foreground mb-1">Midtones</span>
                <ColorWheel
                  value={midtoneBase}
                  onChange={(c) => {
                    setMidtoneBase(c);
                    const amt = getParam("colorWheelsAndMatch.midtonesAmount", 0);
                    const scale = amt / 100;
                    updateParam("colorWheelsAndMatch.midtones", {
                      r: Math.round(c.r * scale),
                      g: Math.round(c.g * scale),
                      b: Math.round(c.b * scale),
                    });
                  }}
                  size={80}
                  outerRing
                />
              </div>
              <div className="h-[80px] w-[20px]">
                <AmountSlider
                  value={getParam("colorWheelsAndMatch.midtonesAmount", 0)}
                  onChange={(v) => {
                    updateParam("colorWheelsAndMatch.midtonesAmount", v);
                    const scale = v / 100;
                    updateParam("colorWheelsAndMatch.midtones", {
                      r: Math.round(midtoneBase.r * scale),
                      g: Math.round(midtoneBase.g * scale),
                      b: Math.round(midtoneBase.b * scale),
                    });
                  }}
                  ariaLabel="Midtones amount"
                  vertical
                />
              </div>
            </div>

            {/* Highlights */}
            <div className="flex items-stretch justify-center gap-2">
              <div className="flex flex-col items-center">
                <span className="text-[8px] text-muted-foreground mb-1">Highlights</span>
                <ColorWheel
                  value={highlightBase}
                  onChange={(c) => {
                    setHighlightBase(c);
                    const amt = getParam("colorWheelsAndMatch.highlightsAmount", 0);
                    const scale = amt / 100;
                    updateParam("colorWheelsAndMatch.highlights", {
                      r: Math.round(c.r * scale),
                      g: Math.round(c.g * scale),
                      b: Math.round(c.b * scale),
                    });
                  }}
                  size={80}
                  outerRing
                />
              </div>
              <div className="h-[80px] w-[20px]">
                <AmountSlider
                  value={getParam("colorWheelsAndMatch.highlightsAmount", 0)}
                  onChange={(v) => {
                    updateParam("colorWheelsAndMatch.highlightsAmount", v);
                    const scale = v / 100;
                    updateParam("colorWheelsAndMatch.highlights", {
                      r: Math.round(highlightBase.r * scale),
                      g: Math.round(highlightBase.g * scale),
                      b: Math.round(highlightBase.b * scale),
                    });
                  }}
                  ariaLabel="Highlights amount"
                  vertical
                />
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
