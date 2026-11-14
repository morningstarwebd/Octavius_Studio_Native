"use client";

import React, { useState, useEffect, useRef, useCallback } from "react";
import { cn } from "@/lib/utils";
import { useEngineDispatch, useEngineSelector, useEnginePlayhead, useEngineDuration } from "../../engine";
import { selectActiveClip, selectSelection, selectAllClips } from "../../engine/selectors";
import { setMarkIn, setMarkOut, setPlayhead } from "../../engine/commands";
import { audioAnalysisEngine } from "../audio-analysis-engine";
import {
  DRAWER_ANALYSIS_OPTIONS,
  finiteOrNull,
  nativeAudioAnalysisClient,
} from "../../bridge/native-audio-analysis-client";
import { resolveClipNativePath } from "../../engine/silence-native";
import { VectorscopeGraph, PhaseScopeGraph } from "../components/audio-graphs";
import { SpectrumGraph, SpectrogramGraph } from "../components/audio-effect-graph";
import { RotateCcw } from "lucide-react";

interface Snapshot {
  integratedLufs: number | null;
  shortTermLufs: number | null;
  momentaryLufs: number | null;
  lra: number | null;
  truePeakDbtp: number | null;
  peakDb: number | null;
  sampleRate: number | null;
}

const fmt = (v: number | null | undefined, digits = 1, suffix = ""): string =>
  v == null || !Number.isFinite(v) ? "—" : `${v.toFixed(digits)}${suffix}`;

const TABS = [
  "Audio Analysis",
  "Loudness",
  "Spectrum",
  "Spectrogram",
  "Phase",
  "RTA",
  "Waveform",
  "Correlation",
] as const;
type Tab = (typeof TABS)[number];

function useSelectedClip() {
  const rawClip = useEngineSelector(selectActiveClip);
  const selection = useEngineSelector(selectSelection);
  const allClips = useEngineSelector(selectAllClips);
  return (
    rawClip ??
    (selection.length > 0 ? allClips.find((c) => c.id === selection[0]) : undefined) ??
    allClips.find((c) => c.type === "audio" || (c.details as any)?.hasAudio) ??
    allClips[0] ??
    null
  );
}

function ClipWaveformCanvas({
  clipId,
  heightClass,
  onSeek,
}: {
  clipId: string | null;
  heightClass: string;
  onSeek: (ms: number) => void;
}) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const markIn = useEngineSelector((s: any) => s.ui?.markIn ?? null);
  const markOut = useEngineSelector((s: any) => s.ui?.markOut ?? null);
  const playhead = useEnginePlayhead();
  const rawDuration = useEngineDuration();
  const duration = Math.max(rawDuration || 10000, 10000);
  const dispatch = useEngineDispatch();
  const dragAnchorRef = useRef<number | null>(null);
  const [dragPreview, setDragPreview] = useState<{ from: number; to: number } | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    let dpr = Math.max(1, Math.min(2, window.devicePixelRatio || 1));

    const renderWave = (frame?: any) => {
      const w = canvas.width / dpr;
      const h = canvas.height / dpr;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.fillStyle = "#090B0F";
      ctx.fillRect(0, 0, w, h);

      ctx.strokeStyle = "rgba(255,255,255,0.06)";
      ctx.beginPath();
      ctx.moveTo(0, h / 2);
      ctx.lineTo(w, h / 2);
      ctx.stroke();

      const inPct = markIn != null ? Math.max(0, markIn / duration) : 0.25;
      const outPct = markOut != null ? Math.min(1, markOut / duration) : 0.75;
      const selX = w * inPct;
      const selW = Math.max(10, w * (outPct - inPct));

      ctx.fillStyle = "rgba(155,115,255,0.12)";
      ctx.fillRect(selX, 2, selW, h - 4);
      ctx.strokeStyle = "rgba(155,115,255,0.6)";
      ctx.strokeRect(selX, 2, selW, h - 4);
      ctx.fillStyle = "#A78BFA";
      ctx.fillRect(selX - 2, 2, 4, h - 4);
      ctx.fillRect(selX + selW - 2, 2, 4, h - 4);

      // Drag preview overrides the committed selection while dragging
      if (dragPreview) {
        const a = Math.max(0, Math.min(dragPreview.from, dragPreview.to));
        const b = Math.max(dragPreview.from, dragPreview.to);
        const ax = (a / duration) * w;
        const bw = ((b - a) / duration) * w;
        ctx.fillStyle = "rgba(155,115,255,0.22)";
        ctx.fillRect(ax, 2, Math.max(2, bw), h - 4);
      }

      const wave = frame?.wetWave ?? frame?.dryWave;
      if (wave && wave.length > 0) {
        ctx.strokeStyle = "#C084FC";
        ctx.lineWidth = 1.3;
        ctx.beginPath();
        for (let x = 0; x < w; x++) {
          const idx = Math.floor((x / w) * (wave.length - 1));
          const amp = wave[idx] ?? 0;
          const y = h / 2 - amp * (h * 0.42);
          if (x === 0) ctx.moveTo(x, y);
          else ctx.lineTo(x, y);
        }
        ctx.stroke();
      } else {
        ctx.fillStyle = "rgba(255,255,255,0.25)";
        ctx.font = "9px monospace";
        ctx.textAlign = "center";
        ctx.fillText(
          clipId ? "LIVE TAP · WAITING FOR PLAYBACK" : "NO CLIP SELECTED",
          w / 2,
          h / 2 + 3,
        );
      }

      const playPct = Math.max(0, Math.min(1, playhead / duration));
      ctx.strokeStyle = "#DDD6FE";
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      ctx.moveTo(w * playPct, 0);
      ctx.lineTo(w * playPct, h);
      ctx.stroke();
    };

    const resize = () => {
      const r = canvas.getBoundingClientRect();
      dpr = Math.max(1, Math.min(2, window.devicePixelRatio || 1));
      canvas.width = Math.max(1, Math.floor(r.width * dpr));
      canvas.height = Math.max(1, Math.floor(r.height * dpr));
      renderWave();
    };
    resize();
    const ro = new ResizeObserver(resize);
    ro.observe(canvas);

    const unsub = clipId
      ? audioAnalysisEngine.subscribe(clipId, (frame: any) => renderWave(frame))
      : null;

    return () => {
      ro.disconnect();
      unsub?.();
    };
  }, [clipId, playhead, duration, markIn, markOut, dragPreview]);

  const pctFromEvent = (e: React.MouseEvent<HTMLCanvasElement>) => {
    const rect = (e.currentTarget as HTMLCanvasElement).getBoundingClientRect();
    const pct = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
    return pct * duration;
  };

  const handleMouseDown = (e: React.MouseEvent<HTMLCanvasElement>) => {
    const t = pctFromEvent(e);
    dragAnchorRef.current = t;
    setDragPreview({ from: t, to: t });
    const onMove = (ev: MouseEvent) => {
      if (dragAnchorRef.current == null) return;
      const rect = canvasRef.current?.getBoundingClientRect();
      if (!rect) return;
      const pct = Math.max(0, Math.min(1, (ev.clientX - rect.left) / rect.width));
      setDragPreview({ from: dragAnchorRef.current, to: pct * duration });
    };
    const onUp = (ev: MouseEvent) => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
      const start = dragAnchorRef.current;
      dragAnchorRef.current = null;
      setDragPreview(null);
      if (start == null) return;
      const rect = canvasRef.current?.getBoundingClientRect();
      if (!rect) return;
      const pct = Math.max(0, Math.min(1, (ev.clientX - rect.left) / rect.width));
      const end = pct * duration;
      if (Math.abs(end - start) > 40) {
        // Real drag → set the loop region
        dispatch(setMarkIn(Math.min(start, end)));
        dispatch(setMarkOut(Math.max(start, end)));
      } else {
        // Click → seek
        onSeek(end);
      }
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  };

  return (
    <canvas
      ref={canvasRef}
      onMouseDown={handleMouseDown}
      className={cn("w-full block cursor-crosshair", heightClass)}
    />
  );
}

export function AudioAnalysisStrip() {
  const activeClip = useSelectedClip();
  const clipId: string | null = activeClip?.id ?? null;
  const nativePath: string | null = activeClip ? resolveClipNativePath(activeClip) : null;
  const isAudioClip = activeClip?.type === "audio" || (activeClip?.details as any)?.hasAudio;

  const dispatch = useEngineDispatch();
  const [activeTab, setActiveTab] = useState<Tab>("Audio Analysis");
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [busy, setBusy] = useState(false);
  const [corr, setCorr] = useState<number | null>(null);
  const [leftDb, setLeftDb] = useState<number | null>(null);
  const [rightDb, setRightDb] = useState<number | null>(null);
  const [hasSignal, setHasSignal] = useState(false);

  useEffect(() => {
    if (!clipId) {
      setCorr(null);
      setLeftDb(null);
      setRightDb(null);
      setHasSignal(false);
      return;
    }
    return audioAnalysisEngine.subscribe(clipId, (frame: any) => {
      if (frame?.hasSignal) {
        setHasSignal(true);
        if (typeof frame.correlation === "number" && Number.isFinite(frame.correlation)) {
          setCorr(frame.correlation);
        }
        setLeftDb(frame.wetLPeakDb ?? frame.wetPeakDb ?? null);
        setRightDb(frame.wetRPeakDb ?? frame.wetPeakDb ?? null);
      } else {
        setHasSignal(false);
        setCorr(null);
        setLeftDb(null);
        setRightDb(null);
      }
    });
  }, [clipId]);

  const measure = useCallback(async () => {
    if (!isAudioClip || !nativePath) {
      setSnapshot(null);
      return;
    }
    setBusy(true);
    try {
      const report = await nativeAudioAnalysisClient.analyze(nativePath, DRAWER_ANALYSIS_OPTIONS);
      setSnapshot(
        report
          ? {
              integratedLufs: finiteOrNull(report.loudness?.integratedLufs) ?? null,
              shortTermLufs: finiteOrNull(report.loudness?.shortTermLufs) ?? null,
              momentaryLufs: finiteOrNull(report.loudness?.momentaryLufs) ?? null,
              lra: finiteOrNull(report.loudness?.loudnessRangeLu) ?? null,
              truePeakDbtp: finiteOrNull(report.truePeak?.peakDbtp) ?? null,
              peakDb: finiteOrNull(report.levels?.peakDb) ?? null,
              sampleRate: report.sampleRate ?? null,
            }
          : null,
      );
    } catch {
      setSnapshot(null);
    } finally {
      setBusy(false);
    }
  }, [isAudioClip, nativePath]);

  useEffect(() => {
    if (nativePath) void measure();
  }, [nativePath, measure]);

  const dbToHeight = (db: number | null) => {
    if (db == null || !Number.isFinite(db)) return 0;
    const clamped = Math.max(-60, Math.min(0, db));
    return ((clamped + 60) / 60) * 100;
  };
  const corrPct = corr !== null ? Math.max(0, Math.min(100, ((corr + 1) / 2) * 100)) : 50;

  const seek = useCallback(
    (ms: number) => dispatch(setPlayhead(ms)),
    [dispatch],
  );

  const loudnessPanel = (
    <div className="flex-1 min-h-0 bg-[#090B0F] border border-white/10 rounded p-2 flex flex-col ui-monospace overflow-y-auto">
      <div className="flex items-center justify-between text-[8.5px] uppercase tracking-wider text-muted-foreground">
        <span>Integrated Loudness (BS.1770)</span>
        {busy && <span className="text-[#A78BFA] animate-pulse">measuring...</span>}
        {!busy && snapshot == null && (
          <button
            onClick={() => void measure()}
            className="text-[8px] text-muted-foreground/60 hover:text-foreground normal-case"
          >
            Click to analyze
          </button>
        )}
      </div>
      <div className="text-[#C084FC] text-2xl font-bold tracking-tight mt-2">
        {busy ? "——" : snapshot?.integratedLufs != null ? fmt(snapshot.integratedLufs, 1, " LUFS") : "—"}
      </div>
      <div className="grid grid-cols-2 gap-x-4 gap-y-1.5 text-[9px] text-muted-foreground/80 border-t border-white/5 pt-2 mt-3">
        <div className="flex justify-between"><span>Short Term</span><span className="text-foreground">{fmt(snapshot?.shortTermLufs, 1, " LUFS")}</span></div>
        <div className="flex justify-between"><span>Momentary</span><span className="text-foreground">{fmt(snapshot?.momentaryLufs, 1, " LUFS")}</span></div>
        <div className="flex justify-between"><span>True Peak</span><span className="text-foreground">{fmt(snapshot?.truePeakDbtp, 1, " dBTP")}</span></div>
        <div className="flex justify-between"><span>LRA</span><span className="text-foreground">{fmt(snapshot?.lra, 1, " LU")}</span></div>
        <div className="flex justify-between"><span>Peak</span><span className="text-foreground">{fmt(snapshot?.peakDb, 1, " dBFS")}</span></div>
        <div className="flex justify-between"><span>Sample Rate</span><span className="text-foreground">{fmt(snapshot?.sampleRate, 0, " Hz")}</span></div>
      </div>
    </div>
  );

  const meterPanel = (
    <div className="bg-[#090B0F] border border-white/10 rounded p-1.5 flex flex-col justify-between items-center ui-monospace min-h-0">
      <div className="text-[7.5px] text-muted-foreground font-mono w-full text-center">Peak / RMS</div>
      <div className="flex items-center gap-1.5 flex-1 py-1 min-h-0">
        <div className="flex flex-col justify-between text-[6.5px] text-white/30 h-full text-right pr-0.5">
          <span>0</span><span>-6</span><span>-12</span><span>-18</span><span>-24</span><span>-36</span><span>-48</span><span>-60</span>
        </div>
        <div className="flex gap-1 h-full items-end">
          {[leftDb, rightDb].map((db, i) => (
            <div key={i} className="w-2.5 h-full bg-[#07080B] rounded-sm border border-white/10 overflow-hidden flex flex-col justify-end">
              <div
                className="w-full bg-gradient-to-t from-[#22C55E] via-[#EAB308] to-[#EF4444] transition-[height] duration-75"
                style={{ height: `${dbToHeight(db)}%` }}
              />
            </div>
          ))}
        </div>
        <div className="flex flex-col justify-between text-[6.5px] text-white/40 h-full pl-0.5">
          <span>L</span><span>R</span>
        </div>
      </div>
    </div>
  );

  const corrPanel = (
    <div className="bg-[#090B0F] border border-white/10 rounded p-1.5 flex flex-col justify-between min-h-0 gap-1">
      <div className="flex items-center justify-between text-[7.5px] text-muted-foreground font-mono">
        <span>Stereo Corr</span>
        <span className="text-[#C084FC] tabular-nums font-semibold">
          {corr !== null ? `${corr >= 0 ? "+" : ""}${corr.toFixed(2)}` : "—"}
        </span>
      </div>
      <div className="relative h-3.5 bg-[#07080A] border border-white/10 rounded flex items-center px-1 overflow-hidden">
        <div className="absolute inset-x-1 flex justify-between text-[6.5px] text-white/20 select-none pointer-events-none">
          <span>-1</span><span>0</span><span>+1</span>
        </div>
        <div
          className={cn(
            "absolute h-3 w-1.5 rounded-sm transition-[left] duration-75",
            corr !== null ? "bg-[#A855F7] shadow-[0_0_6px_rgba(168,85,247,0.8)]" : "bg-white/10",
          )}
          style={{ left: `calc(${corrPct}% - 3px)` }}
        />
      </div>
    </div>
  );

  return (
    <div className="flex flex-col h-[150px] min-h-[140px] border-b border-border/40 bg-[#0C0E14] select-none shrink-0 overflow-hidden">
      {/* Tabs */}
      <div className="flex items-center justify-between border-b border-border/30 px-2 h-6 bg-[#0E1015] shrink-0 gap-1">
        <div className="flex items-center gap-0.5 overflow-x-auto scrollbar-none">
          {TABS.map((tab) => (
            <button
              key={tab}
              onClick={() => setActiveTab(tab)}
              className={cn(
                "px-2 py-0.5 text-[8.5px] font-medium rounded transition-colors whitespace-nowrap flex-none",
                activeTab === tab
                  ? "bg-[#A78BFA]/20 text-[#A78BFA] border border-[#A78BFA]/40 font-semibold"
                  : "text-muted-foreground hover:text-foreground",
              )}
            >
              {tab}
            </button>
          ))}
        </div>
        <button
          onClick={() => void measure()}
          title="Re-analyze audio loudness"
          className="p-1 rounded text-muted-foreground hover:text-foreground hover:bg-white/5 flex-none"
        >
          <RotateCcw className="w-2.5 h-2.5" />
        </button>
      </div>

      {/* Content */}
      <div className="flex-1 flex min-h-0 p-1.5 gap-1.5 overflow-hidden">
        {activeTab === "Audio Analysis" && (
          <>
            <div className="flex-[3.8] min-w-0 flex flex-col gap-1 h-full">
              <div className="flex-1 min-h-0 relative rounded border border-white/10 bg-[#090B0F] overflow-hidden">
                <div className="absolute top-1 left-2 text-[7.5px] text-[#A78BFA]/80 font-mono z-10 select-none pointer-events-none">
                  WAVEFORM {hasSignal ? "(LIVE)" : "(IDLE)"}
                </div>
                <ClipWaveformCanvas clipId={clipId} heightClass="h-full" onSeek={seek} />
              </div>
              <div className="flex-1 min-h-0 relative rounded border border-white/10 bg-[#07080B] overflow-hidden">
                <SpectrogramGraph clipId={clipId ?? ""} effectId="analysis-spec" kind="spectrum-analyzer" params={{}} />
              </div>
            </div>
            <div className="flex-[1.4] min-w-[110px] h-full">{loudnessPanel}</div>
            <div className="flex-[1.3] min-w-[105px] h-full flex gap-1">
              <div className="flex-1 bg-[#090B0F] border border-white/10 rounded p-1 flex flex-col items-center justify-center relative overflow-hidden min-w-0">
                <div className="absolute top-1 left-2 text-[7px] text-muted-foreground/70 font-mono select-none">Vector</div>
                <div className="w-full max-w-[100px] aspect-square rounded-full overflow-hidden border border-[#A78BFA]/20 bg-[#06070A] mt-1.5">
                  <VectorscopeGraph clipId={clipId} height={96} />
                </div>
              </div>
              <div className="flex-1 bg-[#090B0F] border border-white/10 rounded p-1 flex flex-col relative overflow-hidden min-w-0">
                <div className="text-[7px] text-muted-foreground/70 font-mono mb-0.5 select-none">Phase</div>
                <div className="flex-1 w-full rounded overflow-hidden">
                  <PhaseScopeGraph clipId={clipId} height={72} />
                </div>
              </div>
            </div>
            <div className="flex-[1.3] min-w-[110px] h-full flex flex-col gap-1">
              {corrPanel}
              {meterPanel}
            </div>
          </>
        )}

        {activeTab === "Loudness" && <div className="flex-1 min-w-0">{loudnessPanel}</div>}

        {activeTab === "Spectrum" && (
          <div className="flex-[3] min-w-0 h-full rounded border border-white/10 bg-[#07080B] overflow-hidden">
            <SpectrumGraph clipId={clipId ?? ""} effectId="analysis-spectrum" kind="noise-reduction" params={{}} />
          </div>
        )}

        {activeTab === "Spectrogram" && (
          <div className="flex-[3] min-w-0 h-full rounded border border-white/10 bg-[#07080B] overflow-hidden">
            <SpectrogramGraph clipId={clipId ?? ""} effectId="analysis-spectrogram" kind="spectrum-analyzer" params={{}} />
          </div>
        )}

        {activeTab === "Phase" && (
          <div className="flex-1 min-w-0 grid grid-cols-2 gap-1.5">
            <div className="bg-[#090B0F] border border-white/10 rounded flex flex-col items-center justify-center relative overflow-hidden">
              <div className="absolute top-1.5 left-2 text-[7.5px] text-muted-foreground/70 font-mono">Vectorscope</div>
              <div className="w-full max-w-[180px] aspect-square rounded-full overflow-hidden border border-[#A78BFA]/20 bg-[#06070A]">
                <VectorscopeGraph clipId={clipId} height={160} />
              </div>
            </div>
            <div className="bg-[#090B0F] border border-white/10 rounded flex flex-col p-1.5 relative overflow-hidden">
              <div className="text-[7.5px] text-muted-foreground/70 font-mono mb-1">Phase Scope</div>
              <div className="flex-1 rounded overflow-hidden">
                <PhaseScopeGraph clipId={clipId} height={140} />
              </div>
            </div>
          </div>
        )}

        {activeTab === "RTA" && (
          <div className="flex-[3] min-w-0 h-full rounded border border-white/10 bg-[#07080B] overflow-hidden flex flex-col">
            <div className="px-2 pt-1 text-[7px] text-muted-foreground/60 font-mono">RTA — same native tap data as Spectrum</div>
            <SpectrumGraph clipId={clipId ?? ""} effectId="analysis-rta" kind="noise-reduction" params={{}} />
          </div>
        )}

        {activeTab === "Waveform" && (
          <div className="flex-[3] min-w-0 h-full relative rounded border border-white/10 bg-[#090B0F] overflow-hidden">
            <ClipWaveformCanvas clipId={clipId} heightClass="h-full" onSeek={seek} />
          </div>
        )}

        {activeTab === "Correlation" && (
          <div className="flex-[2] min-w-0 h-full flex flex-col gap-2 p-2">
            <div className="text-[8px] text-muted-foreground/70 font-mono uppercase tracking-wider">Stereo Correlation</div>
            {corrPanel}
            <div className="text-[8px] text-muted-foreground/70 font-mono uppercase tracking-wider mt-2">Channel Meters</div>
            {meterPanel}
          </div>
        )}
      </div>
    </div>
  );
}
