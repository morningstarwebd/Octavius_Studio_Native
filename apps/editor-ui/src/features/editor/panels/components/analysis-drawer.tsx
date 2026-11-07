/**
 * panels/components/analysis-drawer.tsx
 * ─────────────────────────────────────────────────────────────────────────────
 * Phase B — the GLOBAL Analysis Drawer (Audacity model, reviewer §18):
 * waveform / spectrum / spectrogram / loudness / true-peak / correlation live
 * at the TRACK level, NOT duplicated inside every effect card. Effect cards
 * keep only their four shared graph families (effect-visualization.ts).
 *
 * Measurement policy (honest numbers, native-only):
 *  - Waveform/Spectrum render from the live analysis taps (AudioAnalysisEngine
 *    — the same native session taps the timeline uses).
 *  - LUFS / True Peak / sample peak are SNAPSHOT measurements from Rust
 *    (`octavius_audio_analyze` — BS.1770-4 K-weighting, gated integrated
 *    loudness and a 4× oversampled true peak), which is authoritative.
 *  - There is NO browser decode fallback. When the clip has no native-stored
 *    asset (or the shell has no session), the drawer reports that explicitly
 *    instead of measuring different samples with Web Audio.
 *  - Correlation is the live native stereo tap.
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
  lufs: number | null;
  truePeakDbtp: number | null;
  peakDb: number | null;
  sampleRate: number | null;
}

const fmt = (v: number | null | undefined, digits = 1, suffix = ""): string =>
  v == null || !Number.isFinite(v) ? "—" : `${v.toFixed(digits)}${suffix}`;

/** Canvas that redraws from the live analysis frame at a stable rate. */
function LiveCanvas(props: {
  clipId: string | null;
  height: number;
  draw: (ctx: CanvasRenderingContext2D, w: number, h: number, frame: any) => void;
}) {
  const { clipId, height, draw } = props;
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

  return <canvas ref={ref} className="w-full rounded bg-black/40 border border-border/30" style={{ height }} />;
}

export const AnalysisDrawer: React.FC = () => {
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

  // Snapshot analysis. Runs when the clip changes or the user asks for a
  // re-measure — never on a timer.
  //
  // Native-only: the shell must resolve the stored asset and analyse it in
  // Rust. A missing path, missing session or native failure is surfaced as an
  // explicit unsupported state — never a browser decode fallback.
  const measure = React.useCallback(async () => {
    if (!isAudioClip) {
      setSnapshot(null);
      setUnsupported(null);
      return;
    }
    if (!nativePath) {
      setSnapshot(null);
      setUnsupported(
        "This clip has no native-stored asset to measure. Import it into the project so the native audio engine can analyse it."
      );
      return;
    }
    setBusy(true);
    setUnsupported(null);
    try {
      const report = await nativeAudioAnalysisClient.analyze(
        nativePath,
        DRAWER_ANALYSIS_OPTIONS
      );
      if (!report) {
        setSnapshot(null);
        setUnsupported(
          "Native audio analysis is unavailable in this build. Run the desktop app so Rust can measure the asset."
        );
        return;
      }
      setSnapshot({
        lufs: finiteOrNull(report.loudness?.integratedLufs),
        truePeakDbtp: finiteOrNull(report.truePeak?.peakDbtp),
        peakDb: finiteOrNull(report.levels?.peakDb),
        sampleRate: report.sampleRate ?? null,
      });
    } catch (error) {
      setSnapshot(null);
      setUnsupported(
        error instanceof Error
          ? `Native audio analysis failed: ${error.message}`
          : "Native audio analysis failed."
      );
    } finally {
      setBusy(false);
    }
  }, [isAudioClip, nativePath]);

  React.useEffect(() => {
    void measure();
  }, [measure]);

  return (
    <div className="p-2 space-y-2 text-[10px]">
      {!isAudioClip || !clipId ? (
        <div className="text-muted-foreground/70 px-1 py-2">
          Select an audio or video clip to see its waveform, spectrum and loudness analysis.
        </div>
      ) : (
        <>
          {/* Loudness / True Peak — snapshot numbers (real measurements). */}
          <div className="rounded bg-black/30 border border-border/30 px-2 py-1.5">
            <div className="flex items-center justify-between mb-1">
              <span className="text-[9px] uppercase tracking-wide text-muted-foreground/60">Loudness (snapshot)</span>
              <button
                type="button"
                onClick={() => void measure()}
                disabled={busy}
                className="text-[8px] px-1.5 py-0.5 rounded border border-border/40 text-muted-foreground hover:text-white/80 disabled:opacity-50"
              >
                {busy ? "Measuring…" : "Re-measure"}
              </button>
            </div>
            {snapshot ? (
              <div className="grid grid-cols-3 gap-1 ui-monospace">
                <div>
                  <div className="text-white/40 text-[8px]">INTEGRATED</div>
                  <div className="text-cyan-300">{fmt(snapshot.lufs, 1, " LUFS")}</div>
                </div>
                <div>
                  <div className="text-white/40 text-[8px]">TRUE PEAK</div>
                  <div className="text-cyan-300">{fmt(snapshot.truePeakDbtp, 1, " dBTP")}</div>
                </div>
                <div>
                  <div className="text-white/40 text-[8px]">SAMPLE PEAK</div>
                  <div className="text-cyan-300">{fmt(snapshot.peakDb, 1, " dBFS")}</div>
                </div>
              </div>
            ) : (
              <div className={`py-1 ${unsupported ? "text-amber-300/80" : "text-muted-foreground/60"}`}>
                {busy ? "Analyzing asset..." : unsupported ?? "No measurement available for this asset."}
              </div>
            )}
          </div>

          {/* Waveform — live native session tap. */}
          <div>
            <div className="text-[8px] uppercase tracking-wide text-muted-foreground/60 mb-0.5 px-0.5">Waveform</div>
            <LiveCanvas
              clipId={clipId}
              height={72}
              draw={(c, w, h, frame) => {
                c.fillStyle = "rgba(0,0,0,0.42)";
                c.fillRect(0, 0, w, h);
                const plot = (data: Float32Array | null, top: number, hh: number, color: string, lw: number) => {
                  if (!data) return;
                  const n = data.length;
                  const mid = top + hh / 2;
                  c.beginPath();
                  for (let x = 0; x <= w; x++) {
                    const i = Math.min(n - 1, Math.floor((x / w) * (n - 1)));
                    const y = mid - data[i] * (hh / 2);
                    if (x === 0) c.moveTo(x, y);
                    else c.lineTo(x, y);
                  }
                  c.strokeStyle = color;
                  c.lineWidth = lw;
                  c.stroke();
                };
                // The native session tap is the MIX (post-rack); it has no dry
                // branch, so only the wet envelope is drawn.
                plot(frame.wetWave, 0, h, "rgba(34,211,238,0.95)", 1.5);
                c.fillStyle = "rgba(255,255,255,0.4)";
                c.font = "9px ui-monospace, monospace";
                c.textAlign = "right";
                c.fillText("native session mix (post-rack)", w - 4, 10);
              }}
            />
          </div>

          {/* Spectrum — the shared component (measured signal). */}
          <div>
            <div className="text-[8px] uppercase tracking-wide text-muted-foreground/60 mb-0.5 px-0.5">Spectrum</div>
            <SpectrumGraph clipId={clipId} effectId={undefined} kind="spectrum-analyzer" params={{}} />
          </div>

          {/* Spectrogram — collapsed: available without dominating the drawer. */}
          <details className="px-0.5">
            <summary className="cursor-pointer text-[9px] text-white/40 ui-monospace select-none">Spectrogram</summary>
            <SpectrogramGraph clipId={clipId} effectId={undefined} kind="spectrum-analyzer" params={{}} />
          </details>

          {/* Stereo correlation — live, measured. */}
          <div className="flex items-center justify-between rounded bg-black/30 border border-border/30 px-2 py-1 ui-monospace">
            <span className="text-white/40 text-[8px] uppercase tracking-wide">Stereo Correlation</span>
            <CorrelationValue clipId={clipId} />
          </div>
        </>
      )}
    </div>
  );
};

const CorrelationValue: React.FC<{ clipId: string | null }> = ({ clipId }) => {
  const [corr, setCorr] = React.useState<number | null>(null);
  React.useEffect(() => {
    if (!clipId) return;
    return audioAnalysisEngine.subscribe(clipId, (frame: any) => {
      setCorr(frame.correlation ?? null);
    });
  }, [clipId]);
  return <span className="text-cyan-300">{corr == null || !Number.isFinite(corr) ? "—" : corr >= 0 ? `+${corr.toFixed(2)}` : corr.toFixed(2)}</span>;
};

export default AnalysisDrawer;
