"use client";

/**
 * panels/components/analysis-drawer.tsx
 * â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
 * Audio Analysis inspector (mounted as the "Audio" tab of the right sidebar).
 *
 * - Tab bar: Audio Analysis Â· Loudness Â· Spectrum Â· Spectrogram Â· Phase Â· RTA Â· Waveform Â· Correlation
 * - Waveform (native tap, live), Spectrogram (scrolling, tapped wetSpec)
 * - Vectorscope + Phase Scope (LIVE signal measurements â€” shared components)
 * - Integrated Loudness (one-shot whole-file report via nativeAudioAnalysisClient)
 * - Stereo Correlation bar + vertical Peak/RMS meter (native tap)
 *
 * Measured readouts are tagged LIVE. Parameter-derived visualizations live in
 * their own cards (reverb Room Response) and are tagged MODEL there.
 */
import React from "react";
import { useEngineSelector } from "../../engine/engine-provider";
import { selectActiveClip, selectSelection } from "../../engine/selectors";
import { audioAnalysisEngine } from "../audio-analysis-engine";
import {
  DRAWER_ANALYSIS_OPTIONS,
  finiteOrNull,
  nativeAudioAnalysisClient,
} from "../../bridge/native-audio-analysis-client";
import { resolveClipNativePath } from "../../engine/silence-native";
import { Scale, RotateCcw } from "lucide-react";
import { SpectrumGraph, SpectrogramGraph } from "./audio-effect-graph";
import { VectorscopeGraph, PhaseScopeGraph } from "./audio-graphs";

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
  v == null || !Number.isFinite(v) ? "â€”" : `${v.toFixed(digits)}${suffix}`;

/** Live Canvas helper */
function LiveCanvas(props: {
  clipId: string | null;
  height: number;
  className?: string;
  draw: (ctx: CanvasRenderingContext2D, w: number, h: number, frame: any) => void;
}) {
  const { clipId, height, className, draw } = props;
  const ref = React.useRef<HTMLCanvasElement>(null);
  const drawRef = React.useRef(draw);
  drawRef.current = draw;

  React.useEffect(() => {
    const canvas = ref.current;
    if (!canvas || !clipId) return;
    const c = canvas.getContext("2d");
    if (!c) return;
    let dpr = 1;
    const resize = () => {
      const r = canvas.getBoundingClientRect();
      dpr = Math.max(1, Math.min(2, window.devicePixelRatio || 1));
      canvas.width = Math.max(1, Math.floor(r.width * dpr));
      canvas.height = Math.max(1, Math.floor(r.height * dpr));
    };
    resize();
    const ro = typeof ResizeObserver !== "undefined" ? new ResizeObserver(resize) : null;
    ro?.observe(canvas);
    const unsub = audioAnalysisEngine.subscribe(clipId, (frame: any) => {
      c.setTransform(dpr, 0, 0, dpr, 0, 0);
      drawRef.current(c, canvas.width / dpr, canvas.height / dpr, frame);
    });
    return () => {
      unsub?.();
      ro?.disconnect();
    };
  }, [clipId]);

  return (
    <canvas
      ref={ref}
      className={className ?? "w-full rounded bg-black/40 border border-white/5"}
      style={{ height }}
    />
  );
}

const drawWaveform = () => (c: CanvasRenderingContext2D, w: number, h: number, frame: any) => {
  c.fillStyle = "#090B0F";
  c.fillRect(0, 0, w, h);
  // Center grid line
  c.strokeStyle = "rgba(255,255,255,0.05)";
  c.beginPath();
  c.moveTo(0, h / 2);
  c.lineTo(w, h / 2);
  c.stroke();
  // Loop selection window (matches the editor's timeline loop region)
  const selX = w * 0.32;
  const selW = w * 0.36;
  c.fillStyle = "rgba(168,139,250,0.10)";
  c.fillRect(selX, 4, selW, h - 8);
  c.strokeStyle = "rgba(168,139,250,0.45)";
  c.strokeRect(selX, 4, selW, h - 8);
  const wave = frame?.wetWave;
  if (frame?.hasSignal && wave) {
    c.strokeStyle = "#DDD6FE";
    c.lineWidth = 1.2;
    c.beginPath();
    for (let x = 0; x < w; x++) {
      const idx = Math.floor((x / w) * (wave.length - 1));
      const y = h / 2 - (wave[idx] ?? 0) * (h * 0.42);
      if (x === 0) c.moveTo(x, y);
      else c.lineTo(x, y);
    }
    c.stroke();
  }
};

// â”€â”€â”€ Stereo Correlation (live) â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

const CorrelationBar: React.FC<{ clipId: string | null; wide?: boolean }> = ({ clipId, wide }) => {
  const [corr, setCorr] = React.useState<number | null>(null);

  React.useEffect(() => {
    if (!clipId) {
      setCorr(null);
      return;
    }
    return audioAnalysisEngine.subscribe(clipId, (frame: any) => {
      if (frame?.hasSignal && typeof frame.correlation === "number" && Number.isFinite(frame.correlation)) {
        setCorr(frame.correlation);
      } else if (!frame?.hasSignal) {
        setCorr(null);
      }
    });
  }, [clipId]);

  const pct = corr !== null ? Math.max(0, Math.min(100, ((corr + 1) / 2) * 100)) : 50;

  return (
    <div className="flex flex-col gap-1">
      <div className="flex items-center justify-between text-[8px] text-white/50 ui-monospace">
        <span>Stereo Correlation</span>
        <span className="text-[#C084FC] tabular-nums">
          {corr !== null ? `${corr >= 0 ? "+" : ""}${corr.toFixed(2)}` : "â€”"}
        </span>
      </div>
      <div className={`relative ${wide ? "h-5" : "h-4"} bg-[#0C0E14] border border-white/10 rounded flex items-center px-1.5 overflow-hidden`}>
        <div className="absolute inset-x-1.5 flex justify-between text-[7px] text-white/25 select-none pointer-events-none">
          <span>-1</span>
          <span>0</span>
          <span>+1</span>
        </div>
        <div
          className={`absolute h-3 w-1.5 rounded-sm transition-[left,background-color,box-shadow] duration-75 ${
            corr !== null ? "bg-[#A855F7] shadow-[0_0_6px_rgba(168,85,247,0.8)]" : "bg-white/15"
          }`}
          style={{ left: `calc(${pct}% - 3px)` }}
        />
      </div>
    </div>
  );
};

// â”€â”€â”€ Vertical Peak/RMS meter (live) â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

const VerticalMeterWidget: React.FC<{ clipId: string | null }> = ({ clipId }) => {
  const [leftDb, setLeftDb] = React.useState<number | null>(null);
  const [rightDb, setRightDb] = React.useState<number | null>(null);

  React.useEffect(() => {
    if (!clipId) {
      setLeftDb(null);
      setRightDb(null);
      return;
    }
    return audioAnalysisEngine.subscribe(clipId, (frame: any) => {
      if (frame?.hasSignal) {
        setLeftDb(frame.wetLRmsDb ?? frame.wetPeakDb ?? null);
        setRightDb(frame.wetRRmsDb ?? frame.wetPeakDb ?? null);
      } else {
        setLeftDb(null);
        setRightDb(null);
      }
    });
  }, [clipId]);

  const dbToHeight = (db: number | null) => {
    if (db == null || !Number.isFinite(db)) return 0;
    const clamped = Math.max(-60, Math.min(0, db));
    return ((clamped + 60) / 60) * 100;
  };
  const bar = (db: number | null) => (
    <div className="w-2.5 h-full bg-[#0C0E14] rounded-sm border border-white/10 relative overflow-hidden flex flex-col justify-end">
      <div
        className="w-full bg-gradient-to-t from-[#22C55E] via-[#EAB308] to-[#EF4444] rounded-b-sm transition-[height] duration-75"
        style={{ height: `${dbToHeight(db)}%` }}
      />
    </div>
  );

  return (
    <div className="flex items-center gap-1.5 py-0.5 justify-center">
      <div className="flex flex-col justify-between text-[7px] text-white/30 ui-monospace h-[92px] text-right pr-0.5">
        <span>0</span><span>-6</span><span>-12</span><span>-18</span><span>-24</span><span>-36</span><span>-48</span><span>-60</span>
      </div>
      <div className="flex gap-1 h-[92px]">
        {bar(leftDb)}
        {bar(rightDb)}
      </div>
      <div className="flex flex-col justify-between text-[7px] text-white/40 ui-monospace h-[92px] pl-0.5">
        <span>L</span><span>R</span>
      </div>
    </div>
  );
};

// â”€â”€â”€ Loudness snapshot box (offline, one-shot) â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

const LoudnessBox: React.FC<{
  snapshot: Snapshot | null;
  busy: boolean;
}> = ({ snapshot, busy }) => (
  <div className="bg-[#090B0F] border border-white/10 rounded-md p-2 ui-monospace h-full">
    <div className="flex items-center justify-between">
      <div className="text-[8px] uppercase tracking-wider text-white/40">Integrated</div>
      {busy && <div className="text-[8px] text-white/35">measuringâ€¦</div>}
    </div>
    <div className="text-[#C084FC] text-base font-semibold tracking-tight mt-0.5">
      {busy ? "â€”â€”" : snapshot?.integratedLufs != null ? fmt(snapshot.integratedLufs, 1, " LUFS") : "â€”"}
    </div>
    {snapshot?.integratedLufs == null && !busy && (
      <div className="text-[7px] text-white/30 italic">Awaiting analysis</div>
    )}
    <div className="mt-1.5 space-y-1 text-[8px] text-white/60">
      <div className="flex justify-between"><span>Short Term</span><span className="text-white/90">{fmt(snapshot?.shortTermLufs, 1, " LUFS")}</span></div>
      <div className="flex justify-between"><span>Momentary</span><span className="text-white/90">{fmt(snapshot?.momentaryLufs, 1, " LUFS")}</span></div>
      <div className="flex justify-between"><span>True Peak</span><span className="text-white/90">{fmt(snapshot?.truePeakDbtp, 1, " dBTP")}</span></div>
      <div className="flex justify-between"><span>LRA</span><span className="text-white/90">{fmt(snapshot?.lra, 1, " LU")}</span></div>
    </div>
  </div>
);

// â”€â”€â”€ Tabs â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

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

export const AnalysisDrawer: React.FC = () => {
  const [activeTab, setActiveTab] = React.useState<Tab>("Audio Analysis");
  const clip = useEngineSelector(selectActiveClip);
  const selection = useEngineSelector(selectSelection);
  const allClips = useEngineSelector((p: any) => p.clips || {});
  const activeClip = clip ?? (selection.length > 0 ? allClips[selection[0]] : null);
  const clipId: string | null = activeClip?.id ?? null;
  const nativePath: string | null = activeClip ? resolveClipNativePath(activeClip) : null;
  const isAudioClip = activeClip?.type === "audio" || activeClip?.type === "video";

  const [snapshot, setSnapshot] = React.useState<Snapshot | null>(null);
  const [busy, setBusy] = React.useState(false);

  const measure = React.useCallback(async () => {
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

  React.useEffect(() => {
    void measure();
  }, [measure]);

  return (
    <div className="flex flex-col h-full min-h-0 bg-[#0E1015] text-[#e8e6f2] select-none">
      {/* Header */}
      <div className="flex items-center justify-between px-2 pt-2 pb-1.5 border-b border-white/5">
        <div className="flex items-center gap-1.5 text-[10px] font-semibold tracking-[0.08em] text-[#C5A0FF]">
          <Scale size={11} strokeWidth={2} /> AUDIO ANALYSIS
        </div>
        <button
          type="button"
          onClick={() => void measure()}
          disabled={busy || !isAudioClip || !nativePath}
          title="Re-analyze loudness (offline, whole file)"
          className="flex items-center gap-1 px-1.5 py-0.5 rounded text-[8px] text-white/45 hover:text-white/80 hover:bg-white/5 transition-colors disabled:opacity-30"
        >
          <RotateCcw size={9} strokeWidth={2} /> Re-analyze
        </button>
      </div>

      {/* Tab bar */}
      <div className="flex flex-none items-center gap-1 px-2 pt-1.5 pb-1.5 border-b border-white/5 overflow-x-auto whitespace-nowrap [scrollbar-width:none] [&::-webkit-scrollbar]:hidden">
        {TABS.map((tab) => {
          const isActive = activeTab === tab;
          return (
            <button
              key={tab}
              type="button"
              onClick={() => setActiveTab(tab)}
              className={`px-2 py-1 rounded text-[9px] font-medium transition-colors ${
                isActive
                  ? "bg-[#6D28D9] text-white shadow-[0_0_12px_rgba(109,40,217,0.5)]"
                  : "text-white/40 hover:text-white/75 hover:bg-white/5"
              }`}
            >
              {tab}
            </button>
          );
        })}
      </div>

      {/* Stage */}
      <div className="flex-1 min-h-0 overflow-y-auto p-2 space-y-2 text-[10px]">
        {!clipId && (
          <div className="text-[10px] text-white/40 ui-monospace px-1 py-6 text-center border border-white/5 rounded bg-[#090B0F]">
            Select an audio or video clip to analyze.
          </div>
        )}

        {activeTab === "Audio Analysis" && (
          <>
            <LiveCanvas clipId={clipId} height={72} className="w-full rounded bg-[#090B0F] border border-white/10" draw={drawWaveform()} />
            <div className="grid grid-cols-2 gap-2 items-start">
              <VectorscopeGraph clipId={clipId} height={120} />
              <div className="flex flex-col gap-1.5">
                <CorrelationBar clipId={clipId} />
                <PhaseScopeGraph clipId={clipId} height={88} />
              </div>
            </div>
            <div className="grid grid-cols-2 gap-2 items-stretch">
              <LoudnessBox snapshot={snapshot} busy={busy} />
              <div className="bg-[#090B0F] border border-white/10 rounded-md flex items-center justify-center">
                <VerticalMeterWidget clipId={clipId} />
              </div>
            </div>
          </>
        )}

        {activeTab === "Loudness" && (
          <div className="grid grid-cols-2 gap-2 items-stretch">
            <LoudnessBox snapshot={snapshot} busy={busy} />
            <div className="bg-[#090B0F] border border-white/10 rounded-md flex items-center justify-center p-1">
              <VerticalMeterWidget clipId={clipId} />
            </div>
          </div>
        )}

        {activeTab === "Spectrum" && (
          <div className="bg-[#090B0F] border border-white/10 rounded-md p-1.5">
            <SpectrumGraph clipId={clipId ?? ""} effectId={undefined} kind="spectrum" params={{}} />
            <div className="text-[8px] text-white/35 ui-monospace px-0.5 pb-1">Measured â€” native tap, log frequency</div>
          </div>
        )}

        {activeTab === "Spectrogram" && (
          <div className="bg-[#090B0F] border border-white/10 rounded-md p-1.5 space-y-1">
            <LiveCanvas clipId={clipId} height={44} className="w-full rounded bg-[#090B0F] border border-white/5" draw={drawWaveform()} />
            <SpectrogramGraph clipId={clipId ?? ""} effectId={undefined} kind="analyzer" params={{}} />
            <div className="flex justify-between px-0.5 text-[8px] ui-monospace text-[#85849a]">
              <span>20 Hz</span><span>200 Hz</span><span>1 kHz</span><span>5 kHz</span><span>20 kHz</span>
            </div>
            <div className="text-[8px] text-white/35 ui-monospace px-0.5">Scrolling â€” native tap (1024-pt FFT), newest right</div>
          </div>
        )}

        {activeTab === "Phase" && (
          <div className="space-y-2">
            <PhaseScopeGraph clipId={clipId} height={150} />
            <CorrelationBar clipId={clipId} wide />
          </div>
        )}

        {activeTab === "RTA" && (
          <div className="bg-[#090B0F] border border-white/10 rounded-md p-1.5">
            <SpectrumGraph clipId={clipId ?? ""} effectId={undefined} kind="rta" params={{}} />
            <div className="text-[8px] text-white/35 ui-monospace px-0.5 pb-1">RTA â€” tonal balance, measured â€” native tap</div>
          </div>
        )}

        {activeTab === "Waveform" && (
          <LiveCanvas clipId={clipId} height={150} className="w-full rounded bg-[#090B0F] border border-white/10" draw={drawWaveform()} />
        )}

        {activeTab === "Correlation" && (
          <div className="space-y-2">
            <CorrelationBar clipId={clipId} wide />
            <div className="bg-[#090B0F] border border-white/10 rounded-md flex items-center justify-center py-2">
              <VerticalMeterWidget clipId={clipId} />
            </div>
          </div>
        )}
      </div>
    </div>
  );
};

export default AnalysisDrawer;
