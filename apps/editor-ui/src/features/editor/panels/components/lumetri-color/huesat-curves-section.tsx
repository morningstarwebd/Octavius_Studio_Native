import React from "react";
import { Checkbox } from "@/components/ui/checkbox";
import { RotateCcw, Pipette, Plus } from "lucide-react";
import { CurveGraph } from "./curve-graph";
import { HueSatCurveGraph } from "./huesat-curve-graph";
import { useCurveRafSync } from "./use-curve-raf-sync";
import {
  createThreePointKernel,
  insertKernel,
} from "@/lib/curves/monotone-cubic";
import {
  normalizeUIPoints,
  denormalizeToUI
} from "@/lib/curves/curve-lut";

export interface HueSatCurvesSectionProps {
  getParam: (key: string, fallback: any) => any;
  updateParam: (key: string, value: any) => void;
  curvesParam?: any;
}

export const HueSatCurvesSection: React.FC<HueSatCurvesSectionProps> = ({
  getParam,
  updateParam,
  curvesParam,
}) => {
  const [hueSatCurvePoints, setHueSatCurvePoints] = React.useState<Record<string, { x: number; y: number }[]>>({
    hueVsSat: [],
    hueVsHue: [],
    hueVsLuma: [],
    lumaVsSat: [],
    satVsSat: [],
  });

  const latestHueSatPointsRef = React.useRef<{ [key: string]: { x: number; y: number }[] }>({});
  const { queueDragPoint, endDragPoint, cancelRaf } = useCurveRafSync(updateParam);

  React.useEffect(() => {
    if (curvesParam?.hueSatCurves) {
      setHueSatCurvePoints(prev => {
        const newPoints = { ...prev };
        ["hueVsSat", "hueVsHue", "hueVsLuma", "lumaVsSat", "satVsSat"].forEach((key: string) => {
          const curveData = (curvesParam?.hueSatCurves as any)?.[key];
          const pts = curveData?.points;
          if (Array.isArray(pts) && pts.length > 0) {
            newPoints[key] = pts.map((p: { x: number; y: number }) => ({ ...p }));
          }
        });
        return newPoints;
      });
    }
  }, [curvesParam?.hueSatCurves]);

  const resetHueSatCurves = () => {
    cancelRaf();
    setHueSatCurvePoints({
      hueVsSat: [],
      hueVsHue: [],
      hueVsLuma: [],
      lumaVsSat: [],
      satVsSat: [],
    });
    updateParam("curves.hueSatCurves", {
      enabled: true,
      hueVsSat: { enabled: true, points: [] },
      hueVsHue: { enabled: true, points: [] },
      hueVsLuma: { enabled: true, points: [] },
      lumaVsSat: { enabled: true, points: [] },
      satVsSat: { enabled: true, points: [] },
    });
  };

  const enabled = getParam("curves.hueSatCurves.enabled", true);

  return (
    <div className="border border-border/30 rounded p-2">
      <div className="flex items-center gap-2 mb-2">
        <Checkbox 
          checked={enabled} 
          onCheckedChange={(c) => updateParam("curves.hueSatCurves.enabled", !!c)} 
          className="w-3 h-3" 
        />
        <span className="text-[9px] font-medium flex-1">Hue Saturation Curves</span>
        <button onClick={resetHueSatCurves} className="text-muted-foreground hover:text-white">
          <RotateCcw className="w-3 h-3" />
        </button>
      </div>
      
      {enabled && (
        <div className="space-y-2">
          {[
            { key: "hueVsSat", label: "Hue vs Sat", color: "#22c55e", isHueBased: true },
            { key: "hueVsHue", label: "Hue vs Hue", color: "#eab308", isHueBased: true },
            { key: "hueVsLuma", label: "Hue vs Luma", color: "#8b5cf6", isHueBased: true },
            { key: "lumaVsSat", label: "Luma vs Sat", color: "white", isHueBased: false },
            { key: "satVsSat", label: "Sat vs Sat", color: "white", isHueBased: false },
          ].map((curve) => (
            <div key={curve.key}>
              <div className="flex items-center justify-between mb-1">
                <div className="flex items-center gap-1">
                  <span className="text-[8px] text-muted-foreground">{curve.label}</span>
                  {curve.isHueBased && (
                    <button 
                      onClick={async () => {
                        if (!('EyeDropper' in window)) { alert('Use Chrome/Edge'); return; }
                        try {
                          const eyeDropper = new (window as any).EyeDropper();
                          const result = await eyeDropper.open();
                          const hex = (result.sRGBHex || '#ff0000').replace('#', '');
                          const r = parseInt(hex.slice(0, 2), 16);
                          const g = parseInt(hex.slice(2, 4), 16);
                          const b = parseInt(hex.slice(4, 6), 16);
                          const max = Math.max(r, g, b), min = Math.min(r, g, b);
                          let h = 0, s = 0, l = (max + min) / 2 / 255 * 100;
                          if (max !== min) {
                            const d = (max - min) / 255;
                            s = l > 50 ? d / (2 - max / 255 - min / 255) * 100 : d / (max + min) / 255 * 100;
                            if (max === r) h = ((g - b) / d + (g < b ? 6 : 0)) * 60;
                            else if (max === g) h = ((b - r) / d + 2) * 60;
                            else h = ((r - g) / d + 4) * 60;
                          }
                          const curveData = getParam(`curves.hueSatCurves.${curve.key}`, { enabled: true, points: [] }) as any;
                          const current = curveData?.points || [];
                          const newPoints = [...current, { x: Math.round((h / 360) * 255), y: 128 }].sort((a: any, b: any) => a.x - b.x);
                          updateParam(`curves.hueSatCurves.${curve.key}`, { enabled: true, points: newPoints });
                        } catch {}
                      }}
                      className="text-muted-foreground/50 hover:text-white"
                      title="Pick color from screen"
                    >
                      <Pipette className="w-2.5 h-2.5" />
                    </button>
                  )}
                  <button 
                    onClick={() => {
                      const updatedPoints = { ...hueSatCurvePoints, [curve.key]: [] };
                      setHueSatCurvePoints(updatedPoints);
                      updateParam(`curves.hueSatCurves.${curve.key}`, { enabled: true, points: [] });
                    }}
                    className="text-muted-foreground/50 hover:text-white"
                    title="Reset curve"
                  >
                    <RotateCcw className="w-2.5 h-2.5" />
                  </button>
                  {!curve.isHueBased && (
                    <button 
                      onClick={(e) => {
                        const rect = (e.target as HTMLElement).closest('.cursor-crosshair')?.getBoundingClientRect();
                        if (rect) {
                          const clickY = 1 - ((e.clientY - rect.top) / rect.height);
                          const centerY = Math.max(0, Math.min(1, clickY));
                          const curveData = getParam(`curves.hueSatCurves.${curve.key}`, { points: [] }) as any;
                          const currentPoints = curveData?.points || [];
                          const kernel = createThreePointKernel(centerY, 0.125, 0.5);
                          const normalized = normalizeUIPoints(currentPoints);
                          const merged = insertKernel(normalized, kernel);
                          const finalPoints = denormalizeToUI(merged);
                          updateParam(`curves.hueSatCurves.${curve.key}`, { enabled: true, points: finalPoints });
                        }
                      }}
                      className="text-muted-foreground/50 hover:text-white"
                      title="Add 3-point kernel (click on curve)"
                    >
                      <Plus className="w-2.5 h-2.5" />
                    </button>
                  )}
                </div>
                <div className="text-[6px] text-muted-foreground/50">
                  {curve.isHueBased 
                    ? "← Hue (0-360°) →" 
                    : curve.key === 'lumaVsSat' 
                      ? "← Luma →" 
                      : "← Input →"}
                </div>
              </div>
              {curve.isHueBased ? (
                <HueSatCurveGraph
                  curveType={curve.key as any}
                  points={hueSatCurvePoints[curve.key] || []}
                  strokeColor={curve.color}
                  onAddPoint={(x, y) => {
                    const current = hueSatCurvePoints[curve.key] || [];
                    const closePoint = current.find((p: any) => Math.abs(p.x - x) < 15 && Math.abs(p.y - y) < 15);
                    if (closePoint) return;
                    const isHueVsLuma = curve.key === 'hueVsLuma';
                    let newPoints;
                    if (!isHueVsLuma) {
                      const kernelWidth = 32;
                      const leftX = Math.max(0, x - kernelWidth);
                      const rightX = Math.min(255, x + kernelWidth);
                      newPoints = [...current, { x: leftX, y: 128 }, { x, y }, { x: rightX, y: 128 }];
                    } else {
                      newPoints = [...current, { x, y }];
                    }
                    const updatedPoints = { ...hueSatCurvePoints, [curve.key]: newPoints };
                    setHueSatCurvePoints(updatedPoints);
                    updateParam(`curves.hueSatCurves.${curve.key}`, { enabled: true, points: newPoints });
                  }}
                  onClear={() => {
                    const updatedPoints = { ...hueSatCurvePoints, [curve.key]: [] };
                    setHueSatCurvePoints(updatedPoints);
                    updateParam(`curves.hueSatCurves.${curve.key}.points`, []);
                  }}
                  onRemovePoint={(i) => {
                    const current = hueSatCurvePoints[curve.key] || [];
                    if (i >= 0 && i < current.length) {
                      const newPoints = current.filter((_: any, idx: number) => idx !== i);
                      const updatedPoints = { ...hueSatCurvePoints, [curve.key]: newPoints };
                      setHueSatCurvePoints(updatedPoints);
                      updateParam(`curves.hueSatCurves.${curve.key}.points`, newPoints);
                    }
                  }}
                  onMovePoint={(i, x, y) => {
                    const current = hueSatCurvePoints[curve.key] || [];
                    const newPoints = [...current];
                    newPoints[i] = { ...newPoints[i], x, y };
                    const updatedPoints = { ...hueSatCurvePoints, [curve.key]: newPoints };
                    setHueSatCurvePoints(updatedPoints);
                    latestHueSatPointsRef.current = { ...latestHueSatPointsRef.current, [curve.key]: newPoints };
                    queueDragPoint(`curves.hueSatCurves.${curve.key}.points`, newPoints);
                  }}
                  onDragEnd={() => {
                    const finalPoints = latestHueSatPointsRef.current[curve.key];
                    endDragPoint(`curves.hueSatCurves.${curve.key}.points`, finalPoints);
                  }}
                  height={200}
                />
              ) : (
                <CurveGraph
                  points={hueSatCurvePoints[curve.key] || []}
                  strokeColor={curve.color}
                  showCenterLine={true}
                  onAddPoint={(x, y) => {
                    const current = hueSatCurvePoints[curve.key] || [];
                    if (x <= 2 || x >= 253) {
                      const existingEdgePoint = current.find((p: any) => Math.abs(p.x - x) < 5);
                      if (existingEdgePoint) return;
                    } else {
                      const closePoint = current.find((p: any) => Math.abs(p.x - x) < 12 && Math.abs(p.y - y) < 12);
                      if (closePoint) return;
                    }
                    const kernelWidth = 32;
                    const leftX = Math.max(0, x - kernelWidth);
                    const rightX = Math.min(255, x + kernelWidth);
                    const newPoints = [...current, { x: leftX, y: 128 }, { x, y }, { x: rightX, y: 128 }];
                    const updatedPoints = { ...hueSatCurvePoints, [curve.key]: newPoints };
                    setHueSatCurvePoints(updatedPoints);
                    updateParam(`curves.hueSatCurves.${curve.key}`, { enabled: true, points: newPoints });
                  }}
                  onClear={() => {
                    const updatedPoints = { ...hueSatCurvePoints, [curve.key]: [] };
                    setHueSatCurvePoints(updatedPoints);
                    updateParam(`curves.hueSatCurves.${curve.key}.points`, []);
                  }}
                  onRemovePoint={(i) => {
                    const current = hueSatCurvePoints[curve.key] || [];
                    if (i >= 0 && i < current.length) {
                      const newPoints = current.filter((_: any, idx: number) => idx !== i);
                      const updatedPoints = { ...hueSatCurvePoints, [curve.key]: newPoints };
                      setHueSatCurvePoints(updatedPoints);
                      updateParam(`curves.hueSatCurves.${curve.key}.points`, newPoints);
                    }
                  }}
                  onMovePoint={(i, x, y) => {
                    const current = hueSatCurvePoints[curve.key] || [];
                    const newPoints = [...current];
                    newPoints[i] = { x, y };
                    const updatedPoints = { ...hueSatCurvePoints, [curve.key]: newPoints };
                    setHueSatCurvePoints(updatedPoints);
                    latestHueSatPointsRef.current = { ...latestHueSatPointsRef.current, [curve.key]: newPoints };
                    queueDragPoint(`curves.hueSatCurves.${curve.key}.points`, newPoints);
                  }}
                  onDragEnd={() => {
                    const finalPoints = latestHueSatPointsRef.current[curve.key];
                    endDragPoint(`curves.hueSatCurves.${curve.key}.points`, finalPoints);
                  }}
                  height={200}
                />
              )}
            </div>
          ))}
        </div>
      )}
    </div>
  );
};
