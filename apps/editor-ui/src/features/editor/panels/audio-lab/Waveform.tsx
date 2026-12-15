import { useEffect, useRef, useState } from "react";

interface Props {
  peaks: [number, number, number][];
  origPeaks: [number, number, number][];
  spectrogram?: { cols: number; rows: number; data: number[] } | null;
  clicks?: number[];
  spectrum: number[];
  view: "wave" | "spec";
  zoom: number;
  playFrac: number;
  duration: number;
  grey: boolean;
  manualMode: boolean;
  regions: [number, number][]; // seconds
  onSeekFrac: (f: number) => void;
  onRegion: (r: [number, number]) => void;
  onRemoveRegion: (i: number) => void;
}

function fmtTime(s: number) {
  const m = Math.floor(s / 60);
  const sec = s - m * 60;
  return `${m}:${sec.toFixed(1).padStart(4, "0")}`;
}

export function Waveform(p: Props) {
  const ref = useRef<HTMLCanvasElement>(null);
  const [draft, setDraft] = useState<[number, number] | null>(null); // fracs
  const dragStart = useRef<number | null>(null);

  useEffect(() => {
    const cv = ref.current;
    if (!cv) return;
    const ctx = cv.getContext("2d");
    if (!ctx) return;
    const W = cv.width, H = cv.height;
    ctx.clearRect(0, 0, W, H);

    if (p.view === "spec" && p.spectrogram && p.spectrogram.data.length === p.spectrogram.cols * p.spectrogram.rows) {
      const { cols, rows, data } = p.spectrogram;
      const off = document.createElement("canvas");
      off.width = cols; off.height = rows;
      const octx = off.getContext("2d")!;
      const img = octx.createImageData(cols, rows);
      for (let c = 0; c < cols; c++) {
        for (let r = 0; r < rows; r++) {
          const db = data[c * rows + r];
          const t = Math.max(0, Math.min(1, (db + 72) / 72));
          const y = rows - 1 - r; // row 0 = lowest frequency at bottom
          const o = (y * cols + c) * 4;
          img.data[o] = Math.round(38 + t * 215);
          img.data[o + 1] = Math.round(22 + t * 165);
          img.data[o + 2] = Math.round(4 + t * 60);
          img.data[o + 3] = 255;
        }
      }
      octx.putImageData(img, 0, 0);
      ctx.imageSmoothingEnabled = true;
      ctx.drawImage(off, 0, 0, W, H);
      ctx.fillStyle = "rgba(255,240,200,.92)"; ctx.font = "600 12px ui-monospace, monospace";
      ctx.fillText("SPECTROGRAM", 10, H - 22);
      ctx.fillText("20 Hz", 10, H - 8); ctx.fillText("20 kHz", W - 64, H - 8);
      ctx.textAlign = "left";
      return;
    }
    if (p.view === "spec") {
      const g = ctx.createLinearGradient(0, 0, 0, H);
      g.addColorStop(0, p.grey ? "#9a958c" : "#e9c46a");
      g.addColorStop(1, p.grey ? "#6d675f" : "#b57e2c");
      ctx.fillStyle = g; ctx.fillRect(0, 0, W, H);
      const spec = p.spectrum.length ? p.spectrum : new Array(96).fill(-60);
      const bw = W / spec.length;
      spec.forEach((db, i) => {
        const h = Math.max(2, ((db + 72) / 72) * H * 0.92);
        ctx.fillStyle = "rgba(70,40,5,.85)";
        ctx.fillRect(i * bw, H - h, Math.max(1, bw - 1), h);
      });
      ctx.fillStyle = "rgba(42,23,4,.85)"; ctx.font = "600 13px ui-monospace, monospace";
      ctx.fillText("SPECTRUM", 12, 20);
      ctx.fillText("20 Hz", 12, H - 8); ctx.fillText("20 kHz", W - 64, H - 8);
      return;
    }

    // waveform LCD
    const g = ctx.createLinearGradient(0, 0, 0, H);
    if (p.grey) { g.addColorStop(0, "#b6b0a6"); g.addColorStop(1, "#8f887d"); }
    else { g.addColorStop(0, "#f2d38a"); g.addColorStop(1, "#e0a84b"); }
    ctx.fillStyle = g; ctx.fillRect(0, 0, W, H);
    ctx.strokeStyle = "rgba(90,55,10,.18)"; ctx.lineWidth = 1;
    ctx.font = "11px ui-monospace, monospace"; ctx.fillStyle = "rgba(60,35,5,.65)";
    [0, -6, -12, -6, 0].forEach((db, i) => {
      const y = (i / 4) * H;
      ctx.beginPath(); ctx.moveTo(0, y); ctx.lineTo(W, y); ctx.stroke();
      if (i === 2) ctx.fillText("-12 dB", 6, y - 6);
      if (i === 4) ctx.fillText("0 dB", 6, y - 6);
    });

    const span = 1 / Math.max(1, p.zoom);
    const w0 = Math.max(0, Math.min(1 - span, p.playFrac - span / 2));
    const drawPeaks = (arr: [number, number, number][], rmsStyle: string, peakStyle: string) => {
      if (!arr.length) return;
      for (let x = 0; x < W; x++) {
        const f = w0 + (x / W) * span;
        const idx = Math.min(arr.length - 1, Math.floor(f * arr.length));
        const [mn, mx, rms] = arr[idx];
        const y1 = H / 2 - mx * (H / 2 - 6);
        const y2 = H / 2 - mn * (H / 2 - 6);
        ctx.fillStyle = peakStyle;
        ctx.fillRect(x, y1, 1, Math.max(1, y2 - y1));
        // RMS envelope distinguishes quiet passages from loud ones even
        // where min/max peaks saturate the column.
        const rh = Math.max(1, (rms ?? 0) * (H - 12));
        ctx.fillStyle = rmsStyle;
        ctx.fillRect(x, H / 2 - rh / 2, 1, rh);
      }
    };
    drawPeaks(p.origPeaks, "rgba(95,60,10,.30)", "rgba(95,60,10,.16)");
    drawPeaks(p.peaks, p.grey ? "rgba(55,50,42,.92)" : "rgba(95,55,8,.95)", p.grey ? "rgba(55,50,42,.35)" : "rgba(95,55,8,.38)");

    // declick diagnostics markers (red ticks at detected click positions)
    if (p.clicks?.length) {
      ctx.fillStyle = "#b3351e";
      for (const sec of p.clicks) {
        const f = sec / Math.max(p.duration, 0.001);
        const x = ((f - w0) / span) * W;
        if (x < 0 || x > W) continue;
        ctx.beginPath(); ctx.moveTo(x - 4, 0); ctx.lineTo(x + 4, 0); ctx.lineTo(x, 8); ctx.closePath(); ctx.fill();
      }
    }

    const fracToX = (f: number) => ((f - w0) / span) * W;
    const allRegions = [...p.regions.map((r) => [r[0] / Math.max(p.duration, 0.001), r[1] / Math.max(p.duration, 0.001)] as [number, number]),
      ...(draft ? [draft] : [])];
    for (const [a, b] of allRegions) {
      const x1 = fracToX(a), x2 = fracToX(b);
      if (x2 < 0 || x1 > W) continue;
      ctx.fillStyle = "rgba(190,40,25,.32)"; ctx.fillRect(x1, 0, x2 - x1, H);
      ctx.strokeStyle = "rgba(160,30,15,.75)";
      for (let x = x1 - H; x < x2; x += 7) {
        ctx.beginPath(); ctx.moveTo(Math.max(x1, x), H); ctx.lineTo(Math.min(x2, x + H), 0); ctx.stroke();
      }
    }

    // playhead
    const px = fracToX(p.playFrac);
    ctx.strokeStyle = "#b3351e"; ctx.lineWidth = 1.6;
    ctx.beginPath(); ctx.moveTo(px, 0); ctx.lineTo(px, H); ctx.stroke();
    ctx.fillStyle = "#b3351e";
    ctx.beginPath(); ctx.moveTo(px - 5, 0); ctx.lineTo(px + 5, 0); ctx.lineTo(px, 8); ctx.closePath(); ctx.fill();

    ctx.fillStyle = "rgba(42,23,4,.9)"; ctx.font = "700 13px ui-monospace, monospace";
    ctx.fillText(p.grey ? "BEFORE · ORIGINAL" : "AFTER · CLEAN", 12, 20);
    ctx.textAlign = "right";
    ctx.fillText(`${fmtTime(p.playFrac * p.duration)} / ${fmtTime(p.duration)}`, W - 12, 20);
    ctx.textAlign = "left";
  }, [p.peaks, p.origPeaks, p.spectrum, p.spectrogram, p.clicks, p.view, p.zoom, p.playFrac, p.duration, p.grey, p.regions, draft]);

  const fracFromEvent = (e: React.PointerEvent) => {
    const rect = ref.current?.getBoundingClientRect();
    if (!rect) return 0;
    const span = 1 / Math.max(1, p.zoom);
    const w0 = Math.max(0, Math.min(1 - span, p.playFrac - span / 2));
    return Math.max(0, Math.min(1, w0 + ((e.clientX - rect.left) / rect.width) * span));
  };

  return (
    <canvas
      ref={ref} width={1100} height={260} className="wavecanvas" role="img"
      aria-label={p.view === "spec" ? "Spectrum view" : "Waveform. Click to move playhead."}
      style={{ cursor: p.manualMode ? "crosshair" : "pointer" }}
      onPointerDown={(e) => {
        (e.target as HTMLElement).setPointerCapture(e.pointerId);
        const f = fracFromEvent(e);
        if (p.manualMode) {
          // click on existing region removes it
          const dur = Math.max(p.duration, 0.001);
          const hit = p.regions.findIndex(([a, b]) => f * dur >= a && f * dur <= b);
          if (hit >= 0 && Math.abs(f - dragStart.current!) < 0.002) { /* handled on up */ }
          dragStart.current = f;
          setDraft([f, f]);
        } else {
          p.onSeekFrac(f);
        }
      }}
      onPointerMove={(e) => {
        if (dragStart.current !== null && p.manualMode) {
          const f = fracFromEvent(e);
          setDraft([Math.min(dragStart.current, f), Math.max(dragStart.current, f)]);
        }
      }}
      onPointerUp={(e) => {
        if (!p.manualMode || dragStart.current === null) return;
        const f = fracFromEvent(e);
        const a = Math.min(dragStart.current, f), b = Math.max(dragStart.current, f);
        dragStart.current = null;
        setDraft(null);
        if (b - a < 0.004) {
          const dur = Math.max(p.duration, 0.001);
          const hit = p.regions.findIndex(([ra, rb]) => f * dur >= ra && f * dur <= rb);
          if (hit >= 0) p.onRemoveRegion(hit);
          return;
        }
        p.onRegion([a * p.duration, b * p.duration]);
      }}
    />
  );
}
