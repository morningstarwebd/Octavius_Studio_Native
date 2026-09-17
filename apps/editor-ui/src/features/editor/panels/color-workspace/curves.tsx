/**
 * color-workspace/curves.tsx — Curves section
 * Uses the existing CurveGraph and HueSatCurveGraph from lumetri-color-panel.tsx
 * Uses shared SubSection from color-controls.tsx
 */

import { useState, useCallback } from "react";
import { SubSection } from "../components/color-controls";
import { CurveGraph, HueSatCurveGraph } from "../components/lumetri-color-panel";

interface CurvesProps {
  params: Record<string, unknown>;
  onUpdate: (path: string, value: unknown) => void;
}

// ─── RGB Curves ──────────────────────────────────────────────────────────────

const RGB_CHANNELS = [
  { key: "master", label: "Master", color: "#ffffff" },
  { key: "red", label: "Red", color: "#ff4444" },
  { key: "green", label: "Green", color: "#44ff44" },
  { key: "blue", label: "Blue", color: "#4488ff" },
];

function RGBCurveSection({
  params,
  onUpdate,
}: {
  params: Record<string, unknown>;
  onUpdate: (path: string, value: unknown) => void;
}) {
  const [activeChannel, setActiveChannel] = useState("master");
  const rgbCurves = (params.rgbCurves || {}) as Record<string, { x: number; y: number }[]>;

  const getPoints = useCallback(
    (channel: string): { x: number; y: number }[] => {
      const pts = rgbCurves[channel];
      if (pts && pts.length >= 2) return pts;
      // Default identity curve
      return [
        { x: 0, y: 0 },
        { x: 255, y: 255 },
      ];
    },
    [rgbCurves]
  );

  const handleAddPoint = useCallback(
    (x: number, y: number) => {
      const pts = [...getPoints(activeChannel), { x, y }].sort((a, b) => a.x - b.x);
      onUpdate(`rgbCurves.${activeChannel}`, pts);
    },
    [activeChannel, getPoints, onUpdate]
  );

  const handleRemovePoint = useCallback(
    (index: number) => {
      const pts = getPoints(activeChannel).filter((_, i) => i !== index);
      if (pts.length >= 2) onUpdate(`rgbCurves.${activeChannel}`, pts);
    },
    [activeChannel, getPoints, onUpdate]
  );

  const handleMovePoint = useCallback(
    (index: number, x: number, y: number) => {
      const pts = [...getPoints(activeChannel)];
      pts[index] = { x, y };
      onUpdate(`rgbCurves.${activeChannel}`, pts);
    },
    [activeChannel, getPoints, onUpdate]
  );

  const handleDragEnd = useCallback(
    (index: number, x: number, y: number) => {
      const pts = [...getPoints(activeChannel)];
      pts[index] = { x, y };
      onUpdate(`rgbCurves.${activeChannel}`, pts);
    },
    [activeChannel, getPoints, onUpdate]
  );

  const channelColor = RGB_CHANNELS.find((c) => c.key === activeChannel)?.color || "#ffffff";

  return (
    <div className="space-y-2">
      <div className="flex gap-1 mb-2">
        {RGB_CHANNELS.map((ch) => (
          <button
            key={ch.key}
            onClick={() => setActiveChannel(ch.key)}
            className={`px-2 py-0.5 text-[9px] rounded ${
              activeChannel === ch.key
                ? "bg-primary text-primary-foreground"
                : "text-muted-foreground hover:text-foreground"
            }`}
          >
            {ch.label}
          </button>
        ))}
      </div>
      <CurveGraph
        points={getPoints(activeChannel)}
        strokeColor={channelColor}
        onAddPoint={handleAddPoint}
        onRemovePoint={handleRemovePoint}
        onMovePoint={handleMovePoint}
        onDragEnd={handleDragEnd}
        height={150}
      />
    </div>
  );
}

// ─── Hue/Saturation Curves ───────────────────────────────────────────────────

const HUE_CURVES: { key: string; label: string; curveType: "hueVsSat" | "hueVsHue" | "hueVsLuma" | "lumaVsSat" | "satVsSat" }[] = [
  { key: "hueVsSat", label: "Hue vs Sat", curveType: "hueVsSat" },
  { key: "hueVsHue", label: "Hue vs Hue", curveType: "hueVsHue" },
  { key: "hueVsLuma", label: "Hue vs Luma", curveType: "hueVsLuma" },
  { key: "lumaVsSat", label: "Luma vs Sat", curveType: "lumaVsSat" },
  { key: "satVsSat", label: "Sat vs Sat", curveType: "satVsSat" },
];

function HueSatCurvesSection({
  params,
  onUpdate,
}: {
  params: Record<string, unknown>;
  onUpdate: (path: string, value: unknown) => void;
}) {
  const hueSatCurves = (params.hueSatCurves || {}) as Record<string, { x: number; y: number }[]>;

  const getPoints = useCallback(
    (key: string): { x: number; y: number }[] => {
      const pts = hueSatCurves[key];
      if (pts && pts.length >= 2) return pts;
      return [
        { x: 0, y: 128 },
        { x: 255, y: 128 },
      ];
    },
    [hueSatCurves]
  );

  return (
    <div className="space-y-3">
      {HUE_CURVES.map(({ key, label, curveType }) => {
        const handleAdd = (x: number, y: number) => {
          const pts = [...getPoints(key), { x, y }].sort((a, b) => a.x - b.x);
          onUpdate(`hueSatCurves.${key}`, pts);
        };
        const handleClear = () => {
          onUpdate(`hueSatCurves.${key}`, [
            { x: 0, y: 128 },
            { x: 255, y: 128 },
          ]);
        };
        const handleRemove = (index: number) => {
          const pts = getPoints(key).filter((_, i) => i !== index);
          if (pts.length >= 2) onUpdate(`hueSatCurves.${key}`, pts);
        };
        const handleMove = (index: number, x: number, y: number) => {
          const pts = [...getPoints(key)];
          pts[index] = { x, y };
          onUpdate(`hueSatCurves.${key}`, pts);
        };
        const handleDragEnd = (index: number, x: number, y: number) => {
          const pts = [...getPoints(key)];
          pts[index] = { x, y };
          onUpdate(`hueSatCurves.${key}`, pts);
        };

        return (
          <div key={key}>
            <span className="text-[8px] text-muted-foreground mb-1 block">{label}</span>
            <HueSatCurveGraph
              points={getPoints(key)}
              curveType={curveType}
              onAddPoint={handleAdd}
              onClear={handleClear}
              onRemovePoint={handleRemove}
              onMovePoint={handleMove}
              onDragEnd={handleDragEnd}
              height={80}
            />
          </div>
        );
      })}
    </div>
  );
}

// ─── Main Curves Component ───────────────────────────────────────────────────

export function Curves({ params, onUpdate }: CurvesProps) {
  const enabled = true;

  return (
    <div className="space-y-2">
      <SubSection
        title="RGB Curves"
        active={enabled}
        onActiveChange={(v) => onUpdate("enabled", v)}
        onReset={() => onUpdate("rgbCurves", {})}
      >
        <RGBCurveSection params={params} onUpdate={onUpdate} />
      </SubSection>

      <SubSection
        title="Hue/Saturation Curves"
        active={enabled}
        onActiveChange={(v) => onUpdate("enabled", v)}
        onReset={() => onUpdate("hueSatCurves", {})}
      >
        <HueSatCurvesSection params={params} onUpdate={onUpdate} />
      </SubSection>
    </div>
  );
}
