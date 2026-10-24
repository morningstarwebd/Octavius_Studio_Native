import React from "react";
import { Checkbox } from "@/components/ui/checkbox";
import { RotateCcw } from "lucide-react";
import { RgbCurvesSection } from "./rgb-curves-section";
import { HueSatCurvesSection } from "./huesat-curves-section";
import type { SectionProps } from "./types";

export interface CurvesSectionProps extends SectionProps {
  resetCurves: () => void;
  curvesParam?: any;
}

export const CurvesSection: React.FC<CurvesSectionProps> = ({
  getParam,
  updateParam,
  resetCurves,
  curvesParam,
}) => {
  return (
    <div className="border-b border-border/20">
      <div className="flex items-center gap-2 px-2 py-1.5">
        <Checkbox
          checked={getParam("curves.enabled", true)}
          onCheckedChange={(c) => updateParam("curves.enabled", !!c)}
          className="w-3.5 h-3.5"
        />
        <span className="text-[10px] font-medium flex-1">Curves</span>
        <button onClick={resetCurves} className="text-muted-foreground hover:text-white">
          <RotateCcw className="w-3 h-3" />
        </button>
      </div>
      
      {getParam("curves.enabled", true) && (
        <div className="px-3 pb-2 space-y-2">
          <RgbCurvesSection
            getParam={getParam}
            updateParam={updateParam}
            curvesParam={curvesParam}
          />
          <HueSatCurvesSection
            getParam={getParam}
            updateParam={updateParam}
            curvesParam={curvesParam}
          />
        </div>
      )}
    </div>
  );
};
