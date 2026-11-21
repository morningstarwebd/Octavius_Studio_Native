"use client";

import React, { useState, useEffect } from "react";
import { Grid, Maximize2 } from "lucide-react";
import {
  captureFrameForScopes,
  computeScopes,
  type ScopeData,
} from "../../video-scopes/compute-scopes";
import { fetchNativeScopes } from "./native-scopes-client";
import { generateSyntheticScopeData } from "./scope-synth";
import { useScopeCapture } from "@/hooks/animation/use-scope-capture";
import { WaveformScope } from "./waveform-scope";
import { ParadeScope } from "./parade-scope";
import { VectorscopeScope } from "./vectorscope-scope";
import { HistogramScope } from "./histogram-scope";
import { CIEGamutScope } from "./cie-gamut-scope";
import { FalseColorScope } from "./false-color-scope";

export function ScopesGrid6Up() {
  const [scopeLayout, setScopeLayout] = useState<string>("Parade");
  const [scopeData, setScopeData] = useState<ScopeData>(() => generateSyntheticScopeData());

  // Native-first scope sampling with image-capture fallback. The shared hook
  // owns the rAF loop, in-flight guard, stale-sequence rejection and cleanup.
  useScopeCapture<ScopeData | null>({
    mode: "raf",
    sample: async () => {
      const native = await fetchNativeScopes();
      if (native.data) {
        return { value: native.data, sequence: native.sequence };
      }
      const { image, sequence } = await captureFrameForScopes();
      if (!image) return { value: null, sequence, valid: false };
      return { value: computeScopes(image), sequence };
    },
    onFrame: (data) => {
      if (data) setScopeData(data);
    },
  });

  return (
    <div className="h-full flex flex-col bg-[#101115] border-r border-[#23252b] text-[10px] select-none overflow-hidden">
      {/* Header bar matching reference image */}
      <div className="flex items-center justify-between px-2 py-1 border-b border-[#23252b] bg-[#14151b] flex-shrink-0">
        <div className="flex items-center gap-2">
          <span className="font-semibold text-zinc-200 text-[10.5px]">Scopes</span>
          <select
            value={scopeLayout}
            onChange={(e) => setScopeLayout(e.target.value)}
            className="h-4.5 bg-[#1b1d24] border border-[#2e313d] rounded px-1.5 text-[9px] text-zinc-300 outline-none cursor-pointer"
          >
            <option value="Parade">Parade</option>
            <option value="6 Up">6 Up</option>
            <option value="Waveform">Waveform</option>
            <option value="Vectorscope">Vectorscope</option>
            <option value="Histogram">Histogram</option>
          </select>
        </div>

        <div className="flex items-center gap-1.5">
          <button className="p-0.5 text-zinc-400 hover:text-zinc-200 transition-colors" title="Grid Toggle">
            <Grid className="w-3.5 h-3.5" />
          </button>
          <button className="p-0.5 text-zinc-400 hover:text-zinc-200 transition-colors" title="Expand Scopes">
            <Maximize2 className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>

      {/* 6-Grid Scopes Container (2 columns x 3 rows) */}
      <div className="flex-1 grid grid-cols-2 grid-rows-3 gap-[1px] bg-[#1d1f28] p-[1px] overflow-hidden">
        <WaveformScope data={scopeData} />
        <ParadeScope data={scopeData} />
        <VectorscopeScope data={scopeData} />
        <HistogramScope data={scopeData} />
        <CIEGamutScope />
        <FalseColorScope />
      </div>
    </div>
  );
}
