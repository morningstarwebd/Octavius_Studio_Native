"use client";

import React, { useState } from "react";
import { RotateCcw } from "lucide-react";
import { cn } from "@/lib/utils";
import { biasToWheelPosition, wheelPositionToBias } from "../../components/color-controls/part_01";

interface ColorWheelsCardProps {
  params: Record<string, unknown>;
  onUpdate: (path: string, value: unknown) => void;
}

type WheelName = "shadows" | "midtones" | "highlights";

export function ColorWheelsCard({ params, onUpdate }: ColorWheelsCardProps) {
  const [subTab, setSubTab] = useState<"Log" | "Offset" | "Classic">("Classic");
  // F-05: wheel state comes from the shared bridge params (canonical
  // colorWheelsAndMatch.{name}.{r,g,b} contract, same as color-wheels.tsx),
  // not local component state that reset on unmount and never persisted.
  const wheelsParam = (params.colorWheelsAndMatch || {}) as Record<string, Record<string, unknown>>;
  const getNum = (obj: Record<string, unknown> | undefined, key: string, fallback: number) =>
    typeof obj?.[key] === "number" ? (obj[key] as number) : fallback;
  const wheelPosition = (name: WheelName) => {
    const w = wheelsParam[name] || {};
    return biasToWheelPosition(getNum(w, "r", 0), getNum(w, "g", 0), getNum(w, "b", 0));
  };

  const handleWheelDrag = (
    name: WheelName,
    e: React.MouseEvent<HTMLDivElement>
  ) => {
    const rect = e.currentTarget.getBoundingClientRect();
    const cx = rect.width / 2;
    const cy = rect.height / 2;
    const nx = Math.max(-1, Math.min(1, (e.clientX - rect.left - cx) / (cx * 0.85)));
    const ny = Math.max(-1, Math.min(1, (e.clientY - rect.top - cy) / (cy * 0.85)));

    const rgb = wheelPositionToBias(nx, ny);
    onUpdate(`colorWheelsAndMatch.${name}.r`, rgb.r);
    onUpdate(`colorWheelsAndMatch.${name}.g`, rgb.g);
    onUpdate(`colorWheelsAndMatch.${name}.b`, rgb.b);
  };

  return (
    <div className="w-[245px] flex-shrink-0 flex flex-col bg-[#12131a] border border-[#232532] rounded p-1.5 text-[8.5px] select-none">
      {/* Header */}
      <div className="flex items-center justify-between pb-1 border-b border-[#20222e]">
        <span className="font-semibold text-zinc-200">Color Wheels (Log)</span>
        <div className="flex items-center gap-1">
          <div className="flex items-center bg-[#181a24] rounded p-0.5 border border-[#272938]">
            {(["Log", "Offset", "Classic"] as const).map((tab) => (
              <button
                key={tab}
                onClick={() => setSubTab(tab)}
                className={cn(
                  "px-1.5 py-0.2 rounded text-[7.5px] font-medium transition-colors",
                  subTab === tab ? "bg-[#9333ea] text-white" : "text-zinc-400 hover:text-zinc-200"
                )}
              >
                {tab}
              </button>
            ))}
          </div>
          <button
            onClick={() => onUpdate("colorWheelsAndMatch", {})}
            className="p-0.5 text-zinc-400 hover:text-zinc-200"
            title="Reset Wheels"
          >
            <RotateCcw className="w-2.5 h-2.5" />
          </button>
        </div>
      </div>

      {/* 3 Wheels: Shadows, Midtones, Highlights */}
      <div className="flex-1 flex items-center justify-between gap-1 pt-1.5">
        {(["shadows", "midtones", "highlights"] as const).map((name) => {
          const w = wheelPosition(name);
          const label = name.charAt(0).toUpperCase() + name.slice(1);
          return (
            <div key={name} className="flex-1 flex flex-col items-center">
              <span className="text-[8px] text-zinc-400 font-medium pb-0.5">{label}</span>

              {/* Color Wheel Circular Surface */}
              <div
                className="w-16 h-16 rounded-full relative cursor-crosshair border border-[#2b2d3d] shadow-inner flex items-center justify-center overflow-hidden"
                style={{
                  background:
                    "conic-gradient(from 0deg, red, yellow, lime, aqua, blue, magenta, red)",
                }}
                onClick={(e) => handleWheelDrag(name, e)}
              >
                {/* Center Dark Gradient Mask */}
                <div className="absolute inset-[3px] rounded-full bg-radial from-[#12131a]/80 via-[#12131a]/95 to-[#0b0c10]" />

                {/* Reticle lines */}
                <div className="absolute inset-0 flex items-center justify-center pointer-events-none">
                  <div className="w-full h-[0.5px] bg-white/20" />
                </div>
                <div className="absolute inset-0 flex items-center justify-center pointer-events-none">
                  <div className="h-full w-[0.5px] bg-white/20" />
                </div>

                {/* Draggable Color Reticle Point */}
                <div
                  className="w-2 h-2 rounded-full border border-white bg-[#9333ea] shadow-md absolute pointer-events-none"
                  style={{
                    transform: `translate(${w.x * 22}px, ${w.y * 22}px)`,
                  }}
                />
              </div>

              {/* Readout */}
              <div className="flex items-center gap-1 font-mono text-[7px] text-zinc-400 pt-1">
                <span>{w.x.toFixed(2)}</span>
                <span>{w.y.toFixed(2)}</span>
              </div>
            </div>
          );
        })}
      </div>

      {/* Numeric inputs below */}
      <div className="grid grid-cols-3 gap-1 pt-1 border-t border-[#1e202c] text-[7.5px] text-zinc-400 font-mono">
        <div className="flex flex-col items-center">
          <span>Lift</span>
          <span className="text-zinc-200">{getNum(wheelsParam, "shadowsAmount", 0).toFixed(3)}</span>
        </div>
        <div className="flex flex-col items-center">
          <span>Gamma</span>
          <span className="text-zinc-200">{getNum(wheelsParam, "midtonesAmount", 0).toFixed(3)}</span>
        </div>
        <div className="flex flex-col items-center">
          <span>Gain</span>
          <span className="text-zinc-200">{getNum(wheelsParam, "highlightsAmount", 0).toFixed(3)}</span>
        </div>
      </div>
    </div>
  );
}
