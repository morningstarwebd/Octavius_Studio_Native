/**
 * panels/components/analysis-drawer.tsx
 * ─────────────────────────────────────────────────────────────────────────────
 * Phase B — the GLOBAL Analysis Drawer (Audacity model, reviewer §18):
 * waveform / spectrum / spectrogram / loudness / true-peak / correlation live
 * at the TRACK level, NOT duplicated inside every effect card. Effect cards
 * keep only their four shared graph families (effect-visualization.ts).
 *
 * Measurement policy (honest numbers):
 *  - Waveform/Spectrum render from the live analysis taps (AudioAnalysisEngine
 *    — the same meters the timeline uses), exactly like every other panel.
 *  - LUFS / True Peak are SNAPSHOT measurements of the decoded asset via
 *    measureSource() (cached per URL, BS.1770-5 true peak) — real analyzed
 *    numbers with the asset name and sample rate, not fake instantaneous
 *    meters. Correlation is the live stereo tap.
 */
import React from "react";
import { useEngineSelector } from "../../engine/engine-provider";
import { selectActiveClip, selectSelection } from "../../engine/selectors";
import { audioAnalysisEngine } from "../audio-analysis-engine";
import { measureSource } from "../../audio/measure/source-measure";
import { previewAudioMixer } from "../../audio/preview-mixer";
import { SpectrumGraph, SpectrogramGraph } from "./audio-effect-graph";

interface Snapshot {
  lufs: number | null;
  truePeakDbtp: number | null;
  peakDb: number | null;
  sampleRate: number | null;
  src: string | null;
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
  const src: string | null = activeClip?.details?.src ?? null;
  const isAudioClip = activeClip?.type === "audio" || activeClip?.type === "video";

  const [snapshot, setSnapshot] = React.useState<Snapshot | null>(null);
  const [busy, setBusy] = React.useState(false);

  // Snapshot analysis (decode + measure, cached per URL). Runs when the clip
  // changes or the user asks for a re-measure — never on a timer.
  const measure = React.useCallback(async () => {
    if (!src || !isAudioClip) {
      setSnapshot(null);
      return;
    }
    setBusy(true);
    try {
      const ctx = previewAudioMixer.getContext();
      const m = ctx ? await measureSource(ctx, src) : {};
      setSnapshot({
        lufs: m.lufs ?? null,
        truePeakDbtp: m.truePeakDbtp ?? null,
        peakDb: m.peakDb ?? null,
        sampleRate: ctx?.sampleRate ?? null,
        src,
      });
    } catch {
      setSnapshot(null);
    } finally {
      setBusy(false);
    }
  }, [src, isAudioClip]);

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
              <div className="text-muted-foreground/60 py-1">
                {busy ? "Analyzing asset…" : "No measurement available for this asset."}
              </div>
            )}
          </div>

          {/* Waveform — live dry/wet taps. */}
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
                plot(frame.dryWave, 0, h, "rgba(148,163,184,0.75)", 1);
                plot(frame.wetWave, 0, h, "rgba(34,211,238,0.95)", 1.5);
                c.fillStyle = "rgba(255,255,255,0.4)";
                c.font = "9px ui-monospace, monospace";
                c.textAlign = "right";
                c.fillText("wet = full rack", w - 4, 10);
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
