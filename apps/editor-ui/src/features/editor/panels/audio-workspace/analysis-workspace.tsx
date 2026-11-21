"use client";

/**
 * analysis-workspace.tsx — bottom-right analysis dock.
 *
 * One large, readable instrument at a time — Waveform, Spectrogram,
 * Spectrum, 3D Analyzer, Loudness or Output — or a two-up split (Waveform +
 * Spectrum) for simultaneous monitoring. Every figure renders real data
 * (decoded PCM → STFT / offline BS.1770 / native post-master tap) and
 * carries its own live/offline badge inside the module.
 */

import React from "react";
import { TabStrip } from "@/components/ui/tab-strip";
import {
  Activity,
  AudioWaveform,
  Columns2,
  BarChart3,
  Rainbow,
  Box,
  Gauge,
  Sigma,
} from "lucide-react";
import { useAudioEditor, type AudioAnalysisTab } from "./audio-editor-store";
import { useWorkspaceTrack } from "./use-workspace-track";
import { WaveformModule } from "./analysis-waveform";
import { SpectrogramModule } from "./analysis-spectrogram";
import { SpectrumModule } from "./analysis-spectrum";
import { Analyzer3DModule } from "./analysis-3d-analyzer";
import { OutputModule } from "./analysis-output";
import { AnalysisDock } from "./analysis-dock";
import { WS_PANEL } from "./ws-theme";

const TABS: Array<{ id: AudioAnalysisTab; label: string; icon: React.ReactNode; title?: string }> = [
  { id: "waveform", label: "Waveform", icon: <AudioWaveform className="w-3.5 h-3.5" /> },
  { id: "spectrogram", label: "Spectrogram", icon: <Rainbow className="w-3.5 h-3.5" /> },
  { id: "spectrum", label: "Spectrum", icon: <BarChart3 className="w-3.5 h-3.5" /> },
  { id: "analyzer3d", label: "3D Analyzer", icon: <Box className="w-3.5 h-3.5" />, title: "Offline STFT surface of the decoded clip" },
  { id: "loudness", label: "Loudness", icon: <Gauge className="w-3.5 h-3.5" />, title: "Whole-file BS.1770 measurement" },
  { id: "output", label: "Output", icon: <Sigma className="w-3.5 h-3.5" />, title: "Post-master meters + whole-file stats (offline)" },
  { id: "split", label: "Split", icon: <Columns2 className="w-3.5 h-3.5" />, title: "Two instruments side by side: waveform + spectrum" },
];

export function AnalysisWorkspace() {
  const { state, store } = useAudioEditor();
  const { contextClip } = useWorkspaceTrack();
  const clip = contextClip; // audio-scoped selection (video-only ⇒ null ⇒ empty states)

  const tab = state.analysisTab;

  return (
    <section
      className={`h-full min-h-0 flex flex-col ${WS_PANEL} select-none`}
      role="region"
      aria-label="Analysis"
    >
      {/* Analysis toolbar — one large instrument, or a two-up split */}
      <div className="h-10 flex-none flex items-stretch gap-1 px-1 border-b border-[#20222D]">
        <div className="flex items-center gap-1.5 pl-1.5 pr-1 flex-none">
          <Activity className="w-3.5 h-3.5 text-[#858A99]" aria-hidden />
          <span className="text-[11px] font-medium text-[#E7E8EF] hidden lg:inline">Analysis</span>
        </div>
        <TabStrip
          tabs={TABS}
          value={tab}
          onChange={(id) => store.setAnalysisTab(id)}
          ariaLabel="Analysis modules"
          labelClassName="hidden md:inline"
        />
        <div className="flex-1" />
        {clip && (
          <div
            className="hidden xl:flex items-center pr-3 text-[9px] font-mono text-[#5C606E] truncate max-w-[180px]"
            title={clip.name}
            style={{ fontVariantNumeric: "tabular-nums" }}
          >
            {clip.name}
          </div>
        )}
      </div>

      {/* Body */}
      {tab === "split" && (
        <div className="flex-1 min-h-0 flex gap-2 p-2">
          <div className="flex-1 min-w-0 flex flex-col rounded-md border border-[#20222D] bg-[#0D0E14] overflow-hidden">
            <div className="h-7 flex-none flex items-center px-2 border-b border-[#20222D]">
              <span className="text-[9px] font-medium text-[#A9ACB9]">Waveform</span>
            </div>
            <div className="flex-1 min-h-0"><WaveformModule clipId={clip?.id ?? null} /></div>
          </div>
          <div className="flex-1 min-w-0 flex flex-col rounded-md border border-[#20222D] bg-[#0D0E14] overflow-hidden">
            <div className="h-7 flex-none flex items-center px-2 border-b border-[#20222D]">
              <span className="text-[9px] font-medium text-[#A9ACB9]">Spectrum</span>
            </div>
            <div className="flex-1 min-h-0"><SpectrumModule clip={clip} /></div>
          </div>
        </div>
      )}
      {tab === "waveform" && (
        <div className="flex-1 min-h-0"><WaveformModule clipId={clip?.id ?? null} /></div>
      )}
      {tab === "spectrogram" && (
        <div className="flex-1 min-h-0"><SpectrogramModule clipId={clip?.id ?? null} /></div>
      )}
      {tab === "spectrum" && (
        <div className="flex-1 min-h-0"><SpectrumModule clip={clip} /></div>
      )}
      {tab === "analyzer3d" && (
        <div className="flex-1 min-h-0"><Analyzer3DModule clipId={clip?.id ?? null} /></div>
      )}
      {tab === "loudness" && (
        <div className="flex-1 min-h-0"><AnalysisDock defaultTab="loudness" /></div>
      )}
      {tab === "output" && (
        <div className="flex-1 min-h-0"><OutputModule clip={clip} /></div>
      )}
    </section>
  );
}
