"use client";

import React, { useEffect, useRef, useState } from "react";
import Draggable from "react-draggable";
import { X, GripVertical, Activity } from "@/components/shared/premium-lucide";
import { Button } from "@/components/ui/button";
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { type Project } from "../engine/engine-core";
import { useEngineDispatch, useEngineSelector } from "../engine/engine-provider";
import {
  selectAudioGraphPanelOpen,
  selectMonitoredAudioClip,
} from "../engine/selectors";
import {
  setAudioGraphPanelOpen,
  setAudioGraphPanelPosition,
} from "../engine/commands";
import { audioAnalysisEngine, AudioAnalysisFrame } from "./audio-analysis-engine";
import { AudioScope } from "./audio-scope";

interface PeakState {
  dry: number | null;
  wet: number | null;
  sr: number | null;
}

/**
 * Observational peak readout. Subscribes to the shared AudioAnalysisEngine
 * (no independent analyser reads) and surfaces the measured dry/wet peak dB.
 * Pure measurement of the real signal — never derived from parameters.
 */
function usePeakReadout(clipId?: string | null, active = true): PeakState {
  const [peaks, setPeaks] = useState<PeakState>({ dry: null, wet: null, sr: null });
  useEffect(() => {
    if (!active || !clipId) {
      setPeaks({ dry: null, wet: null, sr: null });
      return;
    }
    const unsub = audioAnalysisEngine.subscribe(clipId, (f: AudioAnalysisFrame) => {
      setPeaks({ dry: f.dryPeakDb ?? null, wet: f.wetPeakDb ?? null, sr: f.sampleRate ?? null });
    });
    return unsub;
  }, [clipId, active]);
  return peaks;
}

const Readout: React.FC<{ label: string; value: string; color: string }> = ({
  label,
  value,
  color,
}) => (
  <div className="rounded-md border border-border bg-muted/30 px-3 py-2 flex items-center justify-between">
    <span className="text-[10px] text-muted-foreground flex items-center gap-1.5">
      <span className="inline-block w-2 h-2 rounded-full" style={{ background: color }} />
      {label}
    </span>
    <span className="text-[12px] font-mono text-foreground tabular-nums">{value}</span>
  </div>
);

const AudioGraphPanel: React.FC = () => {
  const dispatch = useEngineDispatch();
  const open = useEngineSelector(selectAudioGraphPanelOpen);
  const savedPos = useEngineSelector((s: Project) => s.ui?.audioGraphPanelPosition);
  const clip = useEngineSelector(selectMonitoredAudioClip);
  const nodeRef = useRef<HTMLDivElement | null>(null);

  const close = () => dispatch(setAudioGraphPanelOpen(false));

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") close();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, dispatch]);

  const clipId = clip?.id ?? null;
  const peaks = usePeakReadout(clipId, open);

  if (!open) return null;

  const fmt = (v: number | null) =>
    v == null ? "—" : v === -Infinity ? "-∞ dB" : `${v.toFixed(1)} dB`;

  return (
    <Draggable
      handle=".audio-graph-panel-handle"
      nodeRef={nodeRef as React.RefObject<HTMLElement>}
      defaultPosition={savedPos || { x: 0, y: 0 }}
      onStop={(_, data) => dispatch(setAudioGraphPanelPosition(data.x, data.y))}
      bounds="parent"
    >
      <div
        ref={nodeRef}
        className="absolute top-6 right-6 z-50 w-[560px] max-w-[98vw] h-[560px] max-h-[92vh] overflow-hidden rounded-[7px] border border-border bg-card/95 text-card-foreground shadow-2xl backdrop-blur flex flex-col"
        style={{ pointerEvents: "auto" }}
      >
        <TooltipProvider delayDuration={250}>
          <div className="audio-graph-panel-handle flex items-center justify-between gap-2 px-4 py-2.5 border-b border-border cursor-move bg-muted/40 select-none">
            <div className="flex items-center gap-2">
              <GripVertical className="w-4 h-4 text-muted-foreground" />
              <Activity className="w-4 h-4 text-primary" />
              <span className="text-[12px] font-semibold tracking-wide text-foreground">Audio Graph</span>
            </div>
            <Tooltip>
              <TooltipTrigger asChild>
                <Button
                  size="icon"
                  variant="ghost"
                  onClick={close}
                  aria-label="Close audio graph panel"
                  className="h-7 w-7 text-muted-foreground hover:text-foreground hover:bg-muted"
                >
                  <X className="w-4 h-4" />
                </Button>
              </TooltipTrigger>
              <TooltipContent side="bottom">Close (Esc)</TooltipContent>
            </Tooltip>
          </div>

          <div className="flex flex-col gap-3 p-4 overflow-auto">
            <div className="flex items-center justify-between text-[11px] text-muted-foreground">
              <span className="truncate max-w-[70%]">
                {clip ? (clip.name ?? clip.id) : "No clip with live audio effects under playhead"}
              </span>
              <span className="font-mono">{peaks.sr ? `${(peaks.sr / 1000).toFixed(1)} kHz` : ""}</span>
            </div>

            <div className="rounded-md border border-border overflow-hidden">
              <div className="px-2 py-1 text-[10px] text-muted-foreground border-b border-border">Waveform</div>
              <div style={{ height: 90 }} className="bg-black/30">
                <AudioScope clipId={clipId} mode="waveform" showDry showWet />
              </div>
            </div>

            <div className="rounded-md border border-border overflow-hidden">
              <div className="px-2 py-1 text-[10px] text-muted-foreground border-b border-border">Spectrum (20 Hz – 20 kHz, log)</div>
              <div style={{ height: 180 }} className="bg-black/30">
                <AudioScope clipId={clipId} mode="spectrum" showDry showWet />
              </div>
            </div>

            <div className="grid grid-cols-2 gap-3">
              <Readout label="Dry Peak" value={fmt(peaks.dry)} color="rgba(148,163,184,0.9)" />
              <Readout label="Wet Peak" value={fmt(peaks.wet)} color="rgba(34,211,238,0.9)" />
            </div>

            <p className="text-[10px] text-muted-foreground/70 leading-relaxed">
              Dry = signal entering the effect rack; Wet = signal leaving it. The graph is passive — adjusting sliders updates it in real time without ever touching playback.
            </p>
          </div>
        </TooltipProvider>
      </div>
    </Draggable>
  );
};

export default AudioGraphPanel;
