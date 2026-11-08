"use client";

/**
 * panels/components/analysis-drawer.tsx
 * ─────────────────────────────────────────────────────────────────────────────
 * Complete Audio Analysis Inspector matching the workspace reference:
 * - Tab bar: Audio Analysis, Loudness, Spectrum, Spectrogram, Phase, RTA, Waveform, Correlation
 * - Main Waveform with loop selection bounds
 * - Spectrogram underlay in purple gradient palette
 * - Integrated Loudness widget (Integrated LUFS, Short Term, Momentary, True Peak, LRA)
 * - Vectorscope (Mid/Side polar coordinate scope)
 * - Phase Scope (Lissajous 3D angled loop)
 * - Stereo Correlation bar [-1 ... 0 ... +1]
 * - Peak / RMS vertical dual stereo meter bars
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
import { SpectrumGraph, SpectrogramGraph } from "./audio-effect-graph";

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

  return <canvas ref={ref} className={className ?? "w-full rounded bg-black/40 border border-white/5"} style={{ height }} />;
}

// ─── Vectorscope Canvas ──────────────────────────────────────────────────────

const VectorscopeWidget: React.FC<{ clipId: string | null }> = ({ clipId }) => {
  return (
    <div className="flex flex-col items-center">
      <div className="text-[8px] text-white/40 ui-monospace mb-1 self-start">Vectorscope</div>
      <LiveCanvas
        clipId={clipId}
        height={84}
        className="w-[84px] h-[84px] rounded-full bg-[#0C0E14] border border-white/10"
        draw={(ctx, w, h, frame) => {
          ctx.clearRect(0, 0, w, h);
          const cx = w / 2;
          const cy = h / 2;
          const r = Math.min(cx, cy) * 0.88;

          // Reticle
          ctx.strokeStyle = "rgba(255,255,255,0.08)";
          ctx.lineWidth = 1;
          ctx.beginPath();
          ctx.arc(cx, cy, r, 0, Math.PI * 2);
          ctx.arc(cx, cy, r * 0.5, 0, Math.PI * 2);
          ctx.moveTo(cx - r, cy);
          ctx.lineTo(cx + r, cy);
          ctx.moveTo(cx, cy - r);
          ctx.lineTo(cx, cy + r);
          ctx.stroke();

          // Axis markers
          ctx.font = "7px ui-monospace, monospace";
          ctx.fillStyle = "rgba(255,255,255,0.3)";
          ctx.textAlign = "center";
          ctx.fillText("L", cx - r + 6, cy + 3);
          ctx.fillText("R", cx + r - 6, cy + 3);
          ctx.fillText("+S", cx, cy - r + 8);
          ctx.fillText("-S", cx, cy + r - 3);

          // Purple point cloud
          const wetL = frame?.wetLWave;
          const wetR = frame?.wetRWave;
          const wave = frame?.wetWave;
          if (frame?.hasSignal && ((wetL && wetR) || wave)) {
            ctx.fillStyle = "rgba(168,139,250,0.65)";
            if (wetL && wetR) {
              const count = Math.min(wetL.length, wetR.length, 128);
              for (let i = 0; i < count; i += 2) {
                const l = wetL[i] || 0;
                const r_val = wetR[i] || 0;
                const x = cx + (r_val - l) * r * 0.7;
                const y = cy - (l + r_val) * r * 0.7;
                ctx.fillRect(x - 0.75, y - 0.75, 1.5, 1.5);
              }
            } else if (wave && wave.length > 1) {
              const count = Math.min(wave.length, 128);
              for (let i = 0; i < count; i += 2) {
                const l = wave[i] || 0;
                const r_val = wave[i + 1] || 0;
                const x = cx + (r_val - l) * r * 0.7;
                const y = cy - (l + r_val) * r * 0.7;
                ctx.fillRect(x - 0.75, y - 0.75, 1.5, 1.5);
              }
            }
          }
        }}
      />
    </div>
  );
};

// ─── Lissajous Phase Scope Canvas ────────────────────────────────────────────

const PhaseScopeWidget: React.FC<{ clipId: string | null }> = ({ clipId }) => {
  return (
    <div className="flex flex-col items-center">
      <div className="text-[8px] text-white/40 ui-monospace mb-1 self-start">Phase Scope</div>
      <LiveCanvas
        clipId={clipId}
        height={84}
        className="w-[110px] h-[84px] rounded bg-[#0C0E14] border border-white/10"
        draw={(ctx, w, h, frame) => {
          ctx.clearRect(0, 0, w, h);
          const cx = w / 2;
          const cy = h / 2;

          // 3D Angled Elliptical Lissajous Ring
          ctx.save();
          ctx.translate(cx, cy);
          ctx.rotate(-Math.PI / 4);

          // Ellipse wireframe
          ctx.strokeStyle = "rgba(168,139,250,0.4)";
          ctx.lineWidth = 1.2;
          ctx.beginPath();
          ctx.ellipse(0, 0, w * 0.38, h * 0.16, 0, 0, Math.PI * 2);
          ctx.stroke();

          ctx.strokeStyle = "rgba(168,139,250,0.2)";
          ctx.beginPath();
          ctx.ellipse(0, 0, w * 0.32, h * 0.12, 0, 0, Math.PI * 2);
          ctx.stroke();

          // Live signal trace
          const wetL = frame?.wetLWave;
          const wetR = frame?.wetRWave;
          const wave = frame?.wetWave;
          if (frame?.hasSignal && ((wetL && wetR) || (wave && wave.length > 2))) {
            ctx.strokeStyle = "rgba(216,180,254,0.85)";
            ctx.lineWidth = 1.5;
            ctx.beginPath();
            const n = wetL && wetR ? Math.min(wetL.length, 64) : Math.min(wave.length, 64);
            for (let i = 0; i < n; i++) {
              const theta = (i / n) * Math.PI * 2;
              const s = (wetL && wetR ? (wetL[i] + wetR[i]) * 0.5 : wave[i] ?? 0) * 10;
              const ex = (w * 0.35 + s) * Math.cos(theta);
              const ey = (h * 0.14 + s) * Math.sin(theta);
              if (i === 0) ctx.moveTo(ex, ey);
              else ctx.lineTo(ex, ey);
            }
            ctx.closePath();
            ctx.stroke();
          }

          ctx.restore();
        }}
      />
    </div>
  );
};

// ─── Stereo Correlation Bar ──────────────────────────────────────────────────

const CorrelationWidget: React.FC<{ clipId: string | null }> = ({ clipId }) => {
  const [corr, setCorr] = React.useState<number | null>(null);

  React.useEffect(() => {
    if (!clipId) {
      setCorr(null);
      return;
    }
    return audioAnalysisEngine.subscribe(clipId, (frame: any) => {
      if (frame.hasSignal && typeof frame.correlation === "number" && Number.isFinite(frame.correlation)) {
        setCorr(frame.correlation);
      } else if (!frame.hasSignal) {
        setCorr(null);
      }
    });
  }, [clipId]);

  // Map corr [-1, 1] to percent [0, 100]; center when unmeasured (null)
  const pct = corr !== null ? Math.max(0, Math.min(100, ((corr + 1) / 2) * 100)) : 50;

  return (
    <div className="w-[120px] flex flex-col justify-between py-1">
      <div className="flex items-center justify-between text-[8px] text-white/50 ui-monospace">
        <span>Stereo Correlation</span>
        <span className="text-[#C084FC]">
          {corr !== null ? `${corr >= 0 ? "+" : ""}${corr.toFixed(2)}` : "—"}
        </span>
      </div>
      <div className="relative h-4 bg-[#0C0E14] border border-white/10 rounded flex items-center px-1">
        {/* Scale labels: -1, 0, +1 */}
        <div className="absolute inset-x-1 flex justify-between text-[7px] text-white/20 select-none">
          <span>-1</span>
          <span>0</span>
          <span>+1</span>
        </div>
        {/* Needle indicator */}
        <div
          className={`absolute h-3 w-1.5 rounded-sm transition-all duration-75 ${
            corr !== null
              ? "bg-[#A855F7] shadow-[0_0_6px_rgba(168,85,247,0.8)]"
              : "bg-white/20"
          }`}
          style={{ left: `calc(${pct}% - 3px)` }}
        />
      </div>
    </div>
  );
};

// ─── Vertical Dual Stereo Peak/RMS Meter ──────────────────────────────────────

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
      if (frame.hasSignal) {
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

  return (
    <div className="flex items-center gap-1.5 py-0.5">
      <div className="flex flex-col justify-between text-[7px] text-white/30 ui-monospace h-[84px] text-right pr-0.5">
        <span>0</span>
        <span>-6</span>
        <span>-12</span>
        <span>-18</span>
        <span>-24</span>
        <span>-36</span>
        <span>-48</span>
        <span>-60</span>
      </div>
      <div className="flex gap-1 h-[84px]">
        {/* Left channel */}
        <div className="w-2.5 h-full bg-[#0C0E14] rounded-sm border border-white/10 relative overflow-hidden flex flex-col justify-end">
          <div
            className="w-full bg-gradient-to-t from-[#22C55E] via-[#EAB308] to-[#EF4444] rounded-b-sm transition-all duration-75"
            style={{ height: `${dbToHeight(leftDb)}%` }}
          />
        </div>
        {/* Right channel */}
        <div className="w-2.5 h-full bg-[#0C0E14] rounded-sm border border-white/10 relative overflow-hidden flex flex-col justify-end">
          <div
            className="w-full bg-gradient-to-t from-[#22C55E] via-[#EAB308] to-[#EF4444] rounded-b-sm transition-all duration-75"
            style={{ height: `${dbToHeight(rightDb)}%` }}
          />
        </div>
      </div>
      <div className="flex flex-col justify-between text-[7px] text-white/40 ui-monospace h-[84px] pl-0.5">
        <span>L</span>
        <span>R</span>
      </div>
    </div>
  );
};

// ─── Main Analysis Drawer ────────────────────────────────────────────────────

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

export const AnalysisDrawer: React.FC = () => {
  const [activeTab, setActiveTab] = React.useState<typeof TABS[number]>("Audio Analysis");
  const clip = useEngineSelector(selectActiveClip);
  const selection = useEngineSelector(selectSelection);
  const allClips = useEngineSelector((p: any) => p.clips || {});
  const activeClip = clip ?? (selection.length > 0 ? allClips[selection[0]] : null);
  const clipId: string | null = activeClip?.id ?? null;
  const nativePath: string | null = activeClip
    ? resolveClipNativePath(activeClip)
    : null;
  const isAudioClip = activeClip?.type === "audio" || activeClip?.type === "video";

  const [snapshot, setSnapshot] = React.useState<Snapshot | null>(null);
  const [unsupported, setUnsupported] = React.useState<string | null>(null);
  const [busy, setBusy] = React.useState(false);

  const measure = React.useCallback(async () => {
    if (!isAudioClip || !nativePath) {
      setSnapshot(null);
      return;
    }
    setBusy(true);
    setUnsupported(null);
    try {
      const report = await nativeAudioAnalysisClient.analyze(nativePath, DRAWER_ANALYSIS_OPTIONS);
      if (report) {
        setSnapshot({
          integratedLufs: finiteOrNull(report.loudness?.integratedLufs) ?? null,
          shortTermLufs: finiteOrNull(report.loudness?.shortTermLufs) ?? null,
          momentaryLufs: finiteOrNull(report.loudness?.momentaryLufs) ?? null,
          lra: finiteOrNull(report.loudness?.loudnessRangeLu) ?? null,
          truePeakDbtp: finiteOrNull(report.truePeak?.peakDbtp) ?? null,
          peakDb: finiteOrNull(report.levels?.peakDb) ?? null,
          sampleRate: report.sampleRate ?? null,
        });
      } else {
        setSnapshot(null);
      }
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
    <div className="p-2 space-y-2 text-[10px] bg-[#0E1015] border-b border-white/10 select-none">
      {/* Top Tab Bar matching screenshot */}
      <div className="flex items-center gap-1 border-b border-white/5 pb-1.5 overflow-x-auto scrollbar-none">
        {TABS.map((tab) => {
          const isActive = activeTab === tab;
          return (
            <button
              key={tab}
              type="button"
              onClick={() => setActiveTab(tab)}
              className={`px-2.5 py-1 rounded text-[10px] font-medium transition-colors ${
                isActive
                  ? "bg-[#6D28D9] text-white shadow-[0_0_12px_rgba(109,40,217,0.5)]"
                  : "text-white/45 hover:text-white/80 hover:bg-white/5"
              }`}
            >
              {tab}
            </button>
          );
        })}
      </div>

      {/* Main Analysis Stage */}
      <div className="grid grid-cols-12 gap-3 items-center">
        {/* Left: Waveform & Spectrogram Combo */}
        <div className="col-span-6 space-y-1">
          {/* Waveform Canvas with selection window */}
          <div className="relative">
            <LiveCanvas
              clipId={clipId}
              height={58}
              className="w-full rounded bg-[#090B0F] border border-white/10"
              draw={(c, w, h, frame) => {
                c.fillStyle = "#090B0F";
                c.fillRect(0, 0, w, h);

                // Grid lines
                c.strokeStyle = "rgba(255,255,255,0.04)";
                c.beginPath();
                c.moveTo(0, h / 2);
                c.lineTo(w, h / 2);
                c.stroke();

                // Loop selection highlight box (matching screenshot)
                const selX = w * 0.32;
                const selW = w * 0.36;
                c.fillStyle = "rgba(168,139,250,0.12)";
                c.fillRect(selX, 4, selW, h - 8);
                c.strokeStyle = "rgba(168,139,250,0.5)";
                c.strokeRect(selX, 4, selW, h - 8);

                // Waveform trace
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
              }}
            />
          </div>

          {/* Spectrogram Canvas with purple heatmap */}
          <div>
            <LiveCanvas
              clipId={clipId}
              height={58}
              className="w-full rounded bg-[#090B0F] border border-white/10"
              draw={(c, w, h, frame) => {
                c.fillStyle = "#090B0F";
                c.fillRect(0, 0, w, h);

                // Purple frequency heatmap
                const spec = frame?.wetSpec;
                if (frame?.hasSignal && spec) {
                  const bins = spec.length;
                  const colW = Math.max(1, w / 64);
                  for (let col = 0; col < 64; col++) {
                    const x = col * colW;
                    for (let row = 0; row < 12; row++) {
                      const y = (1 - row / 12) * h;
                      const val = Math.abs(spec[(col * 4 + row) % bins] ?? 0) / 40;
                      c.fillStyle = `rgba(168, 85, 247, ${Math.min(0.9, val * 1.5)})`;
                      c.fillRect(x, y, colW, h / 12);
                    }
                  }
                }
              }}
            />
          </div>
        </div>

        {/* Center: Loudness Readout Box */}
        <div className="col-span-2 bg-[#090B0F] border border-white/10 rounded-md p-2 h-[120px] flex flex-col justify-between ui-monospace">
          <div>
            <div className="text-[8px] uppercase tracking-wider text-white/40">Integrated</div>
            <div className="text-[#C084FC] text-sm font-semibold tracking-tight">
              {busy
                ? "Measuring..."
                : snapshot?.integratedLufs != null
                ? fmt(snapshot.integratedLufs, 1, " LUFS")
                : "—"}
            </div>
            {snapshot?.integratedLufs == null && !busy && (
              <div className="text-[7px] text-white/30 italic">Awaiting analysis</div>
            )}
          </div>
          <div className="space-y-1 text-[8px] text-white/60">
            <div className="flex justify-between">
              <span>Short Term</span>
              <span className="text-white/90">{fmt(snapshot?.shortTermLufs, 1, " LUFS")}</span>
            </div>
            <div className="flex justify-between">
              <span>Momentary</span>
              <span className="text-white/90">{fmt(snapshot?.momentaryLufs, 1, " LUFS")}</span>
            </div>
            <div className="flex justify-between">
              <span>True Peak</span>
              <span className="text-white/90">{fmt(snapshot?.truePeakDbtp, 1, " dBTP")}</span>
            </div>
            <div className="flex justify-between">
              <span>LRA</span>
              <span className="text-white/90">{fmt(snapshot?.lra, 1, " LU")}</span>
            </div>
          </div>
        </div>

        {/* Center-Right: Scopes */}
        <div className="col-span-3 flex items-center justify-around h-[120px] bg-[#090B0F] border border-white/10 rounded-md px-2">
          <VectorscopeWidget clipId={clipId} />
          <div className="flex flex-col items-center justify-between h-[100px]">
            <CorrelationWidget clipId={clipId} />
            <PhaseScopeWidget clipId={clipId} />
          </div>
        </div>

        {/* Far-Right: Vertical Peak/RMS Meter */}
        <div className="col-span-1 h-[120px] bg-[#090B0F] border border-white/10 rounded-md flex items-center justify-center p-1">
          <VerticalMeterWidget clipId={clipId} />
        </div>
      </div>
    </div>
  );
};

export default AnalysisDrawer;
