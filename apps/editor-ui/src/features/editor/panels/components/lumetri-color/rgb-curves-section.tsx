import React from "react";
import { Checkbox } from "@/components/ui/checkbox";
import { cn } from "@/lib/utils";
import { CurveGraph } from "./curve-graph";
import { useCurveRafSync } from "./use-curve-raf-sync";

export interface RgbCurvesSectionProps {
  getParam: (key: string, fallback: any) => any;
  updateParam: (key: string, value: any) => void;
  curvesParam?: any;
}

export const RgbCurvesSection: React.FC<RgbCurvesSectionProps> = ({
  getParam,
  updateParam,
  curvesParam,
}) => {
  const [activeChannel, setActiveChannel] = React.useState<string>(
    (curvesParam?.activeChannel as string) || "master"
  );
  
  const [rgbCurvePoints, setRgbCurvePoints] = React.useState<Record<string, { x: number; y: number }[]>>({
    master: [],
    red: [],
    green: [],
    blue: [],
  });

  const latestRgbPointsRef = React.useRef<{ [key: string]: { x: number; y: number }[] }>({});
  const { queueDragPoint, endDragPoint } = useCurveRafSync(updateParam);

  React.useEffect(() => {
    const channel = curvesParam?.activeChannel;
    if (channel && channel !== activeChannel) {
      setActiveChannel(channel);
    }
  }, [curvesParam?.activeChannel, activeChannel]);

  React.useEffect(() => {
    if (curvesParam?.rgbCurves) {
      setRgbCurvePoints(prev => {
        const newPoints = { ...prev };
        ["master", "red", "green", "blue"].forEach((ch: string) => {
          const pts = curvesParam?.rgbCurves?.[ch]?.points;
          if (Array.isArray(pts) && pts.length > 0) {
            newPoints[ch] = pts.map((p: { x: number; y: number }) => ({ ...p }));
          }
        });
        return newPoints;
      });
    }
  }, [curvesParam?.rgbCurves]);

  const enabled = getParam("curves.rgbCurves.enabled", true);

  return (
    <div className="border border-border/30 rounded p-2">
      <div className="flex items-center gap-2 mb-2">
        <Checkbox 
          checked={enabled} 
          onCheckedChange={(c) => updateParam("curves.rgbCurves.enabled", !!c)} 
          className="w-3 h-3" 
        />
        <span className="text-[9px] font-medium">RGB Curves</span>
      </div>
      
      {enabled && (
        <div>
          {/* Channel selector dots - Master, Red, Green, Blue */}
          <div className="flex items-center gap-2 mb-2">
            {["master", "red", "green", "blue"].map((channel) => (
              <button
                key={channel}
                onClick={() => {
                  setActiveChannel(channel);
                  updateParam("curves.activeChannel", channel);
                }}
                className={cn(
                  "w-5 h-5 rounded-full text-[8px] flex items-center justify-center transition-[color,background-color,border-color]",
                  activeChannel === channel
                    ? channel === "master" ? "bg-white text-black" : channel === "red" ? "bg-red-500 text-white" : channel === "green" ? "bg-green-500 text-white" : "bg-blue-500 text-white"
                    : "bg-muted/30 text-muted-foreground hover:bg-muted/50"
                )}
              >
                {channel === "master" ? "M" : channel[0].toUpperCase()}
              </button>
            ))}
          </div>
          
          {/* RGB Curve Graph */}
          <CurveGraph
            points={rgbCurvePoints[activeChannel] || []}
            strokeColor={activeChannel === "master" ? "white" : activeChannel}
            isIdentityDiagonal={true}
            showCenterLine={false}
            onAddPoint={(x, y) => {
              const current = rgbCurvePoints[activeChannel] || [];
              if (x <= 2 || x >= 253) {
                const existingEdgePoint = current.find((p: any) => Math.abs(p.x - x) < 5);
                if (existingEdgePoint) return;
              } else {
                const closePoint = current.find((p: any) => Math.abs(p.x - x) < 12 && Math.abs(p.y - y) < 12);
                if (closePoint) return;
              }
              const newPoints = [...current, { x, y }];
              const updatedPoints = { ...rgbCurvePoints, [activeChannel]: newPoints };
              setRgbCurvePoints(updatedPoints);
              updateParam(`curves.rgbCurves.${activeChannel}.points`, newPoints);
            }}
            onClear={() => {
              const updatedPoints = { ...rgbCurvePoints, [activeChannel]: [] };
              setRgbCurvePoints(updatedPoints);
              updateParam(`curves.rgbCurves.${activeChannel}.points`, []);
            }}
            onRemovePoint={(i) => {
              const current = rgbCurvePoints[activeChannel] || [];
              if (i >= 0 && i < current.length) {
                const newPoints = current.filter((_: any, idx: number) => idx !== i);
                const updatedPoints = { ...rgbCurvePoints, [activeChannel]: newPoints };
                setRgbCurvePoints(updatedPoints);
                updateParam(`curves.rgbCurves.${activeChannel}.points`, newPoints);
              }
            }}
            onMovePoint={(i, x, y) => {
              const current = rgbCurvePoints[activeChannel] || [];
              if (i < 0 || i >= current.length) return;
              const newPoints = [...current];
              newPoints[i] = { ...newPoints[i], x, y };
              const updatedPoints = { ...rgbCurvePoints, [activeChannel]: newPoints };
              setRgbCurvePoints(updatedPoints);
              
              latestRgbPointsRef.current = { ...latestRgbPointsRef.current, [activeChannel]: newPoints };
              queueDragPoint(`curves.rgbCurves.${activeChannel}.points`, newPoints);
            }}
            onDragEnd={() => {
              const finalPoints = latestRgbPointsRef.current[activeChannel];
              endDragPoint(`curves.rgbCurves.${activeChannel}.points`, finalPoints);
            }}
            height={200}
          />
        </div>
      )}
    </div>
  );
};
