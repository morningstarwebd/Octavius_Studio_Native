"use client";

import React, { useState, useCallback, useRef, useEffect } from "react";
import {
  ChevronDown,
  ChevronRight,
  Trash2,
  MoreHorizontal,
} from "@/components/shared/premium-lucide";
import { cn } from "@/lib/utils";
import { useEngineDispatch, useEngineSelector } from "../../engine/engine-provider";
import { selectCanvasSize } from "../../engine/selectors";
import { useHSLEyedropper } from "../hsl-eyedropper-context";
import EffectMaskEditor from "./effect-mask-editor";

import {
  CurveGraph,
  MemoizedCurveGraph,
} from "./lumetri-color/curve-graph";
import {
  HueSatCurveGraph,
  MemoizedHueSatCurveGraph,
} from "./lumetri-color/huesat-curve-graph";
import { BasicSection } from "./lumetri-color/basic-section";
import { CreativeSection } from "./lumetri-color/creative-section";
import { CurvesSection } from "./lumetri-color/curves-section";
import { WheelsSection } from "./lumetri-color/wheels-section";
import { HslSection } from "./lumetri-color/hsl-section";
import { VignetteSection } from "./lumetri-color/vignette-section";
import type { LumetriColorPanelProps } from "./lumetri-color/types";

export { MemoizedCurveGraph as CurveGraph };
export { MemoizedHueSatCurveGraph as HueSatCurveGraph };
export type { LumetriColorPanelProps } from "./lumetri-color/types";

const LumetriColorPanel: React.FC<LumetriColorPanelProps> = ({
  effect,
  clipId,
  onRemove,
}) => {
  const engineDispatch = useEngineDispatch();
  const canvasSize = useEngineSelector(selectCanvasSize);
  const hslEyedropper = useHSLEyedropper();
  const params = effect.params as Record<string, any>;
  const isMuted = !!effect.params?.__muted;
  const [refreshKey, setRefreshKey] = useState(0);
  const [collapsed, setCollapsed] = useState(false);
  const [menuOpen, setMenuOpen] = useState(false);
  const menuRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!menuOpen) return;
    const handler = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        setMenuOpen(false);
      }
    };
    document.addEventListener("mousedown", handler);
    return () => document.removeEventListener("mousedown", handler);
  }, [menuOpen]);

  // One-shot: auto-enable HSL mask preview on first mount if disabled in stored project
  useEffect(() => {
    const showMask = (params?.hslSecondary?.correction as any)?.showMask;
    if (showMask === false) {
      updateParam("hslSecondary.correction.showMask", true);
    }
  }, []);

  const updateParam = useCallback((key: string, value: any) => {
    const buildDelta = (path: string, val: any): Record<string, any> => {
      const keys = path.split(".");
      if (keys.length === 1) return { [keys[0]]: val };
      const [head, ...tail] = keys;
      let curr = (params as any)?.[head];
      if (typeof curr !== "object" || curr === null) curr = {};
      return {
        [head]: {
          ...curr,
          ...buildDelta(tail.join("."), val),
        },
      };
    };
    const delta = buildDelta(key, value);
    engineDispatch({
      type: "UPDATE_EFFECT",
      payload: {
        clipId,
        effectId: effect.id,
        params: delta,
      },
    });
  }, [clipId, effect.id, engineDispatch, params]);

  const getParam = useCallback((key: string, fallback: any) => {
    const keys = key.split(".");
    let curr = params;
    for (const k of keys) {
      if (curr === undefined || curr === null) return fallback;
      curr = curr[k];
    }
    return curr !== undefined ? curr : fallback;
  }, [params]);

  const handleToggleMute = useCallback(() => {
    updateParam("__muted", !isMuted);
  }, [isMuted, updateParam]);

  // Arms the eyedropper for HSL Secondary: eyedropper.activate(...)
  const handleActivateEyedropper = useCallback(
    (mode: "set" | "add" | "remove") => {
      hslEyedropper.activate(mode, { clipId, effectId: (effect as any).id });
    },
    [hslEyedropper, clipId, effect],
  );

  const resetBasicCorrection = () => {
    updateParam("basicCorrection", {
      enabled: true,
      inputLut: "none",
      whiteBalance: { temperature: 0, tint: 0, saturation: 100 },
      light: { exposure: 0, contrast: 0, highlights: 0, shadows: 0, whites: 0, blacks: 0 }
    });
    setRefreshKey(k => k + 1);
  };

  const resetCreative = () => {
    updateParam("creative", {
      enabled: true,
      look: "none",
      intensity: 100,
      adjustments: { fadedFilm: 0, sharpen: 0, vibrance: 0, saturation: 0 },
      shadowTint: { r: 0, g: 0, b: 0 },
      highlightTint: { r: 0, g: 0, b: 0 },
      tintBalance: 0,
      colorSpace: "rec709",
    });
    setRefreshKey(k => k + 1);
  };

  const resetCurves = () => {
    updateParam("curves", {
      enabled: true,
      rgbCurves: { 
        master: { enabled: true, points: [] },
        red: { enabled: true, points: [] },
        green: { enabled: true, points: [] },
        blue: { enabled: true, points: [] }
      },
      hueSatCurves: {
        hueVsSat: { enabled: true, points: [] },
        hueVsHue: { enabled: true, points: [] },
        hueVsLuma: { enabled: true, points: [] },
        lumaVsSat: { enabled: true, points: [] },
        satVsSat: { enabled: true, points: [] },
      },
    });
    setRefreshKey(k => k + 1);
  };

  const resetColorWheels = () => {
    updateParam("colorWheelsAndMatch", {
      enabled: true,
      shadows: { r: 0, g: 0, b: 0 },
      midtones: { r: 0, g: 0, b: 0 },
      highlights: { r: 0, g: 0, b: 0 },
      shadowsAmount: 0,
      midtonesAmount: 0,
      highlightsAmount: 0,
      comparisonView: false,
      faceDetection: false
    });
    setRefreshKey(k => k + 1);
  };

  const resetHSLSecondary = () => {
    updateParam("hslSecondary", {
      enabled: true,
      selector: {
        hueRange: { min: 0, max: 360 },
        saturationRange: { min: 0, max: 100 },
        lumaRange: { min: 0, max: 100 }
      },
      refine: { denoise: 0, blur: 0, feather: 2 },
      correction: {
        color: { r: 0, g: 0, b: 0 },
        temperature: 0,
        tint: 0,
        contrast: 0,
        sharpen: 0,
        saturation: 0,
        showMask: true,
        colorOrGray: "gray",
        invertMask: false
      }
    });
    setRefreshKey(k => k + 1);
  };

  const resetVignette = () => {
    updateParam("vignette", {
      enabled: true,
      amount: 0,
      midpoint: 50,
      roundness: 0,
      feather: 50,
      invert: false,
    });
    setRefreshKey(k => k + 1);
  };

  return (
    <div className={cn("py-1", isMuted && "opacity-50")} key={refreshKey}>
      {/* Header */}
      <div className="flex items-center gap-1 px-1.5 py-1">
        <button
          onClick={() => setCollapsed(!collapsed)}
          title={collapsed ? "Expand effect" : "Collapse effect"}
          className="w-4 h-4 flex items-center justify-center rounded hover:bg-white/10 text-muted-foreground hover:text-foreground transition-colors shrink-0"
        >
          {collapsed ? (
            <ChevronRight className="w-3 h-3" />
          ) : (
            <ChevronDown className="w-3 h-3" />
          )}
        </button>

        {/* FX toggle */}
        <button
          onClick={handleToggleMute}
          className={cn(
            "text-[8px] font-bold px-1 py-0.5 rounded transition-colors shrink-0",
            isMuted
              ? "text-muted-foreground/40 line-through"
              : "text-foreground hover:text-white"
          )}
          title={isMuted ? "Enable Lumetri Color" : "Disable Lumetri Color"}
        >
          FX
        </button>

        <span className="text-[9px] font-medium flex-1 text-muted-foreground/90">Lumetri Color</span>

        {/* Menu (Remove) */}
        <div className="relative" ref={menuRef}>
          <button
            onClick={() => setMenuOpen(!menuOpen)}
            className="w-4 h-4 flex items-center justify-center text-muted-foreground/50 hover:text-white transition-colors shrink-0"
            title="Effect options"
          >
            <MoreHorizontal className="w-3 h-3" />
          </button>
          {menuOpen && (
            <div className="absolute right-0 top-5 z-50 bg-popover border border-border/40 rounded shadow-lg py-0.5 min-w-[100px]">
              <button
                onClick={() => { onRemove(); setMenuOpen(false); }}
                className="flex items-center gap-1.5 w-full px-2 py-1 text-[9px] text-red-400 hover:text-red-300 hover:bg-white/10 transition-colors"
              >
                <Trash2 className="w-2.5 h-2.5" /> Remove
              </button>
            </div>
          )}
        </div>
      </div>

      {!collapsed && (
        <>
          <BasicSection
            getParam={getParam}
            updateParam={updateParam}
            setRefreshKey={setRefreshKey}
            resetBasicCorrection={resetBasicCorrection}
          />
          <CreativeSection
            getParam={getParam}
            updateParam={updateParam}
            setRefreshKey={setRefreshKey}
            resetCreative={resetCreative}
          />
          <CurvesSection
            getParam={getParam}
            updateParam={updateParam}
            setRefreshKey={setRefreshKey}
            resetCurves={resetCurves}
            curvesParam={params?.curves}
          />
          <WheelsSection
            getParam={getParam}
            updateParam={updateParam}
            setRefreshKey={setRefreshKey}
            resetColorWheels={resetColorWheels}
          />
          <HslSection
            getParam={getParam}
            updateParam={updateParam}
            setRefreshKey={setRefreshKey}
            resetHSLSecondary={resetHSLSecondary}
            hslEyedropper={{ ...hslEyedropper, activate: handleActivateEyedropper }}
            clipId={clipId}
            effectId={(effect as any).id}
          />
          <VignetteSection
            getParam={getParam}
            updateParam={updateParam}
            setRefreshKey={setRefreshKey}
            resetVignette={resetVignette}
          />
          {/* Mask Section - Standard mask controls like all other effects */}
          <EffectMaskEditor
            effect={effect}
            clipId={clipId}
            canvasWidth={canvasSize?.width ?? 1920}
            canvasHeight={canvasSize?.height ?? 1080}
            onUpdate={updateParam}
            disabled={isMuted}
          />
        </>
      )}
    </div>
  );
};

export default LumetriColorPanel;
