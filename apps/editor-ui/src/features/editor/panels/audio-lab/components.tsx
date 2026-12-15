import { useEffect, useRef } from "react";
import type { PresetDef } from "./types";

// ---------- LED toggle (GFXMentor effect label = switch) ----------
export function LedToggle({ label, on, onChange, title }: {
  label: string; on: boolean; onChange: (v: boolean) => void; title?: string;
}) {
  return (
    <button
      type="button" role="switch" aria-checked={on} title={title ?? `Click to turn ${label.toLowerCase()} on or off`}
      className={`ledtoggle${on ? " on" : ""}`} onClick={() => onChange(!on)}
    >
      <span className="leddot" aria-hidden="true" />
      <span className="ledlab">{label}</span>
    </button>
  );
}

// ---------- Segmented control ----------
export function Segmented<T extends string | number>({ options, value, onChange, ariaLabel }: {
  options: { label: string; sub?: string; value: T }[]; value: T;
  onChange: (v: T) => void; ariaLabel: string;
}) {
  return (
    <div className="seg" role="group" aria-label={ariaLabel}>
      {options.map((o) => (
        <button key={String(o.value)} type="button" aria-pressed={value === o.value}
          className="segbtn" onClick={() => onChange(o.value)}>
          {o.label}{o.sub ? <small>{o.sub}</small> : null}
        </button>
      ))}
    </div>
  );
}

// ---------- Rotary knob (drag vertically, double-click resets) ----------
export function Knob({ label, value, min, max, def, format, onChange, onCommit, small }: {
  label: string; value: number; min: number; max: number; def: number;
  format?: (v: number) => string; onChange: (v: number) => void;
  onCommit?: () => void; small?: boolean;
}) {
  const drag = useRef<{ y: number; v: number } | null>(null);
  const fmt = format ?? ((v: number) => String(Math.round(v)));
  const norm = (value - min) / (max - min || 1);
  const angle = -135 + norm * 270;
  const step = (max - min) / 100;
  return (
    <div className="knobwrap">
      <div
        className={`knobouter${small ? " sm" : ""}`} role="slider" tabIndex={0}
        aria-label={label} aria-valuemin={min} aria-valuemax={max} aria-valuenow={Math.round(value * 10) / 10}
        onPointerDown={(e) => { (e.target as HTMLElement).setPointerCapture(e.pointerId); drag.current = { y: e.clientY, v: value }; }}
        onPointerMove={(e) => {
          if (!drag.current) return;
          const span = max - min;
          const v = Math.min(max, Math.max(min, drag.current.v + ((drag.current.y - e.clientY) / 150) * span));
          onChange(v);
        }}
        onPointerUp={() => { if (drag.current) { drag.current = null; onCommit?.(); } }}
        onDoubleClick={() => { onChange(def); onCommit?.(); }}
        onKeyDown={(e) => {
          if (e.key === "ArrowUp" || e.key === "ArrowRight") { onChange(Math.min(max, value + step)); e.preventDefault(); }
          if (e.key === "ArrowDown" || e.key === "ArrowLeft") { onChange(Math.max(min, value - step)); e.preventDefault(); }
        }}
      >
        {Array.from({ length: 11 }).map((_, i) => (
          <span key={i} className="knobtick" style={{ transform: `rotate(${-135 + i * 27}deg)` }} />
        ))}
        <div className="knob" style={{ transform: `rotate(${angle}deg)` }}>
          <span className="knobline" />
        </div>
      </div>
      <div className="knoblab">{label}</div>
      <div className="knobval">{fmt(value)}</div>
    </div>
  );
}

// ---------- Preset dropdown: gold display + invisible native select ----------
export function PresetSelect({ presets, value, onChange }: {
  presets: PresetDef[]; value: string; onChange: (v: string) => void;
}) {
  const enabled = presets;
  const idx = enabled.findIndex((p) => p.value === value);
  const current = idx >= 0 ? enabled[idx] : null;
  const cycle = (d: number) => {
    if (!enabled.length) return;
    const base = idx < 0 ? (d > 0 ? -1 : 0) : idx;
    const next = enabled[(base + d + enabled.length) % enabled.length];
    onChange(next.value);
  };
  return (
    <div className="pstrip">
      <button type="button" className="key psk" aria-label="Previous preset" onClick={() => cycle(-1)}>◀</button>
      <div className="pscr">
        <span className="pname">{current ? current.name.toUpperCase() : "CUSTOM"}</span>
        <small className="pidx">{idx < 0 ? "--" : String(idx + 1).padStart(2, "0")}/{String(enabled.length).padStart(2, "0")}</small>
        <i aria-hidden="true">▼</i>
        <select aria-label="EQ preset" value={value} onChange={(e) => onChange(e.target.value)}>
          {presets.map((p) => <option key={p.value} value={p.value}>{p.name}</option>)}
          {idx < 0 ? <option value="custom" disabled>Custom</option> : null}
        </select>
      </div>
      <button type="button" className="key psk" aria-label="Next preset" onClick={() => cycle(1)}>▶</button>
    </div>
  );
}

// ---------- Vertical EQ slider ----------
export function EqSlider({ freq, value, onChange, onCommit }: {
  freq: string; value: number; onChange: (v: number) => void; onCommit?: () => void;
}) {
  const track = useRef<HTMLDivElement>(null);
  const dragging = useRef(false);
  const setFromY = (clientY: number) => {
    const rect = track.current?.getBoundingClientRect();
    if (!rect) return;
    const t = 1 - (clientY - rect.top) / rect.height;
    const v = Math.round((t * 24 - 12) * 2) / 2;
    onChange(Math.max(-12, Math.min(12, v)));
  };
  const pct = ((value + 12) / 24) * 100;
  return (
    <div className="eqcell">
      <div className="eqval">{value > 0 ? `+${value}` : value}</div>
      <div
        ref={track} className="eqtrack" role="slider" tabIndex={0}
        aria-label={`${freq} Hz band gain`} aria-valuemin={-12} aria-valuemax={12} aria-valuenow={value}
        onPointerDown={(e) => { (e.target as HTMLElement).setPointerCapture(e.pointerId); dragging.current = true; setFromY(e.clientY); }}
        onPointerMove={(e) => { if (dragging.current) setFromY(e.clientY); }}
        onPointerUp={() => { if (dragging.current) { dragging.current = false; onCommit?.(); } }}
        onDoubleClick={() => { onChange(0); onCommit?.(); }}
        onKeyDown={(e) => {
          if (e.key === "ArrowUp") { onChange(Math.min(12, value + 0.5)); e.preventDefault(); }
          if (e.key === "ArrowDown") { onChange(Math.max(-12, value - 0.5)); e.preventDefault(); }
        }}
      >
        <span className="eqrail" />
        <span className="eqthumb" style={{ bottom: `calc(${pct}% - 7px)` }} />
      </div>
      <div className="eqfreq">{freq}</div>
    </div>
  );
}

// ---------- Analog VU meter (canvas, needle from levelRef 0..1) ----------
export function VuMeter({ levelRef }: { levelRef: React.MutableRefObject<number> }) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    let raf = 0;
    const draw = () => {
      const cv = ref.current;
      if (cv) {
        const ctx = cv.getContext("2d");
        if (ctx) {
          const w = cv.width, h = cv.height;
          ctx.clearRect(0, 0, w, h);
          const cx = w / 2, cy = h * 0.99, r = h * 0.94;
          const angOf = (dbv: number) => ((-52 + ((dbv + 20) / 23) * 104) * Math.PI) / 180;
          ctx.strokeStyle = "rgba(60,40,10,.75)"; ctx.fillStyle = "rgba(60,40,10,.8)";
          ctx.font = `${Math.round(h * 0.095)}px ui-monospace, monospace`; ctx.textAlign = "center";
          for (let db = -20; db <= 3; db += 5) {
            const a = angOf(db);
            const x1 = cx + Math.sin(a) * r, y1 = cy - Math.cos(a) * r;
            const x2 = cx + Math.sin(a) * r * 0.88, y2 = cy - Math.cos(a) * r * 0.88;
            ctx.beginPath(); ctx.moveTo(x1, y1); ctx.lineTo(x2, y2);
            ctx.strokeStyle = db >= 0 ? "#b3351e" : "rgba(60,40,10,.75)"; ctx.stroke();
            ctx.fillText(String(db), cx + Math.sin(a) * r * 0.7, cy - Math.cos(a) * r * 0.7 + 4);
          }
          ctx.fillStyle = "rgba(60,40,10,.8)"; ctx.fillText("VU", cx, cy - r * 0.45);
          const lvl = Math.max(0, Math.min(1, levelRef.current));
          const dbv = -20 + lvl * 23;
          const a = angOf(dbv);
          ctx.strokeStyle = "#241a10"; ctx.lineWidth = 2.4;
          ctx.beginPath(); ctx.moveTo(cx, cy);
          ctx.lineTo(cx + Math.sin(a) * r * 0.9, cy - Math.cos(a) * r * 0.9); ctx.stroke();
          ctx.fillStyle = "#241a10";
          ctx.beginPath(); ctx.arc(cx, cy, 5, 0, Math.PI * 2); ctx.fill();
        }
      }
      raf = requestAnimationFrame(draw);
    };
    raf = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(raf);
  }, [levelRef]);
  return <canvas ref={ref} width={260} height={150} className="vucanvas" aria-label="VU meter" role="img" />;
}
