"use client";

/**
 * FilmCraft adoption dialogs. Each dialog returns explicit typed values; no
 * dialog mutates the project itself. The caller dispatches real commands.
 */

import React, { useState } from "react";
import { ADOPTED_TRANSITIONS } from "../data/adopted-transitions/catalog";
import type { AttributeFlags } from "./actions";

interface ShellProps {
  title: string;
  subtitle?: string;
  onClose: () => void;
  children: React.ReactNode;
  footer?: React.ReactNode;
  width?: number;
}

export function DialogShell({ title, subtitle, onClose, children, footer, width = 380 }: ShellProps) {
  return (
    <div className="fixed inset-0 z-[10080] flex items-center justify-center bg-black/60" onClick={onClose}>
      <div
        className="bg-card border border-border rounded-md shadow-2xl flex flex-col gap-3 p-4"
        style={{ width }}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="text-sm font-medium">{title}</div>
        {subtitle && <div className="text-[11px] text-muted-foreground">{subtitle}</div>}
        <div className="flex flex-col gap-2">{children}</div>
        <div className="flex justify-end gap-2 pt-1">{footer ?? (
          <button onClick={onClose} className="h-8 px-3 rounded-md border border-border text-xs hover:bg-muted">Close</button>
        )}</div>
      </div>
    </div>
  );
}

const inputCls = "h-8 w-full px-2 rounded border border-input bg-background text-xs focus:outline-none focus:ring-1 focus:ring-ring";
const btnCls = "h-8 px-3 rounded-md bg-primary text-primary-foreground text-xs hover:bg-primary/90";
const ghostCls = "h-8 px-3 rounded-md border border-border text-xs hover:bg-muted";

export interface NewProjectDraft {
  name: string;
  width: number;
  height: number;
  fps: number;
}

export function NewProjectDialog({ onClose, onConfirm }: {
  onClose: () => void;
  onConfirm: (draft: NewProjectDraft) => void;
}) {
  const [draft, setDraft] = useState<NewProjectDraft>({ name: "Untitled Project", width: 1920, height: 1080, fps: 30 });
  const presets = [
    { label: "1920 × 1080 · 30 fps", width: 1920, height: 1080, fps: 30 },
    { label: "3840 × 2160 · 30 fps", width: 3840, height: 2160, fps: 30 },
    { label: "1920 × 1080 · 60 fps", width: 1920, height: 1080, fps: 60 },
    { label: "1080 × 1920 · 30 fps", width: 1080, height: 1920, fps: 30 },
  ];
  return (
    <DialogShell
      title="New Project"
      subtitle="Clears the current timeline after confirmation. Save first if you need it."
      onClose={onClose}
      footer={<><button className={ghostCls} onClick={onClose}>Cancel</button><button className={btnCls} disabled={!draft.name.trim()} onClick={() => onConfirm({ ...draft, name: draft.name.trim() })}>Create</button></>}
    >
      <label className="text-[11px] text-muted-foreground">Name<input className={inputCls} value={draft.name} onChange={(e) => setDraft({ ...draft, name: e.target.value })} /></label>
      <label className="text-[11px] text-muted-foreground">Preset<select className={inputCls} value={`${draft.width}x${draft.height}x${draft.fps}`} onChange={(e) => {
        const p = presets.find((v) => `${v.width}x${v.height}x${v.fps}` === e.target.value);
        if (p) setDraft({ ...draft, width: p.width, height: p.height, fps: p.fps });
      }}>{presets.map((p) => <option key={p.label} value={`${p.width}x${p.height}x${p.fps}`}>{p.label}</option>)}</select></label>
      <div className="flex gap-2">
        <label className="flex-1 text-[11px] text-muted-foreground">Width<input className={inputCls} type="number" min={16} value={draft.width} onChange={(e) => setDraft({ ...draft, width: Math.max(16, Number(e.target.value) || 16) })} /></label>
        <label className="flex-1 text-[11px] text-muted-foreground">Height<input className={inputCls} type="number" min={16} value={draft.height} onChange={(e) => setDraft({ ...draft, height: Math.max(16, Number(e.target.value) || 16) })} /></label>
        <label className="flex-1 text-[11px] text-muted-foreground">FPS<input className={inputCls} type="number" min={1} max={120} value={draft.fps} onChange={(e) => setDraft({ ...draft, fps: Math.max(1, Math.min(120, Number(e.target.value) || 1)) })} /></label>
      </div>
    </DialogShell>
  );
}

export function ProjectSettingsDialog({ onClose, name, fps, canvas, onConfirm }: {
  onClose: () => void;
  name: string;
  fps: number;
  canvas: { width: number; height: number };
  onConfirm: (draft: { name: string; fps: number; width: number; height: number }) => void;
}) {
  const [tab, setTab] = useState<"general" | "scratch" | "ingest">("general");
  const [draft, setDraft] = useState({ name, fps, width: canvas.width, height: canvas.height });
  return (
    <DialogShell
      title="Project Settings"
      onClose={onClose}
      footer={<><button className={ghostCls} onClick={onClose}>Cancel</button><button className={btnCls} disabled={!draft.name.trim()} onClick={() => onConfirm({ ...draft, name: draft.name.trim() })}>OK</button></>}
    >
      <div className="flex gap-1 border-b border-border/40">
        {(["general", "scratch", "ingest"] as const).map((t) => (
          <button key={t} onClick={() => setTab(t)} className={`px-2 py-1 text-xs capitalize ${tab === t ? "text-primary border-b-2 border-primary" : "text-muted-foreground"}`}>{t === "general" ? "General" : t === "scratch" ? "Scratch Disks" : "Ingest Settings"}</button>
        ))}
      </div>
      {tab === "general" ? (
        <>
          <label className="text-[11px] text-muted-foreground">Project name<input className={inputCls} value={draft.name} onChange={(e) => setDraft({ ...draft, name: e.target.value })} /></label>
          <div className="flex gap-2">
            <label className="flex-1 text-[11px] text-muted-foreground">Width<input className={inputCls} type="number" value={draft.width} onChange={(e) => setDraft({ ...draft, width: Math.max(16, Number(e.target.value) || 16) })} /></label>
            <label className="flex-1 text-[11px] text-muted-foreground">Height<input className={inputCls} type="number" value={draft.height} onChange={(e) => setDraft({ ...draft, height: Math.max(16, Number(e.target.value) || 16) })} /></label>
            <label className="flex-1 text-[11px] text-muted-foreground">FPS<input className={inputCls} type="number" min={1} max={120} value={draft.fps} onChange={(e) => setDraft({ ...draft, fps: Math.max(1, Math.min(120, Number(e.target.value) || 1)) })} /></label>
          </div>
        </>
      ) : (
        <div className="text-[11px] text-muted-foreground leading-relaxed">
          {tab === "scratch"
            ? "Media is stored in the project's own media store. This build has no separate scratch-disk setting."
            : "Ingest runs automatically on import: media is probed, thumbnailed and indexed. No user-configurable ingest rules are available in this build."}
        </div>
      )}
    </DialogShell>
  );
}

export function AttributesDialog({ title, onClose, onConfirm }: {
  title: "Paste Attributes" | "Remove Attributes";
  onClose: () => void;
  onConfirm: (flags: AttributeFlags) => void;
}) {
  const [flags, setFlags] = useState<AttributeFlags>({ transform: true, opacity: true, label: false, volume: true, effects: false });
  const rows: { key: keyof AttributeFlags; label: string }[] = [
    { key: "transform", label: "Motion (position, scale, rotation)" },
    { key: "opacity", label: "Opacity" },
    { key: "label", label: "Clip label" },
    { key: "volume", label: "Volume" },
    { key: "effects", label: "Applied effects" },
  ];
  return (
    <DialogShell
      title={title}
      subtitle={title === "Paste Attributes" ? "Choose which attributes to copy from the clipboard clip." : "Choose which attributes to reset on the selected clips."}
      onClose={onClose}
      footer={<><button className={ghostCls} onClick={onClose}>Cancel</button><button className={btnCls} onClick={() => onConfirm(flags)}>OK</button></>}
    >
      {rows.map((row) => (
        <label key={row.key} className="flex items-center gap-2 text-xs">
          <input type="checkbox" checked={flags[row.key]} onChange={(e) => setFlags({ ...flags, [row.key]: e.target.checked })} />
          {row.label}
        </label>
      ))}
    </DialogShell>
  );
}

export function AudioGainDialog({ initial, onClose, onConfirm }: { initial: number; onClose: () => void; onConfirm: (percent: number) => void }) {
  const [value, setValue] = useState(initial);
  return (
    <DialogShell
      title="Audio Gain"
      subtitle="Percent of unity gain (100 = unchanged)."
      onClose={onClose}
      footer={<><button className={ghostCls} onClick={onClose}>Cancel</button><button className={btnCls} onClick={() => onConfirm(value)}>OK</button></>}
    >
      <div className="flex items-center gap-3">
        <input type="range" min={0} max={200} value={value} onChange={(e) => setValue(Number(e.target.value))} className="flex-1 accent-primary" />
        <span className="text-xs font-mono w-12 text-right">{value}%</span>
      </div>
    </DialogShell>
  );
}

export function TransitionPickerDialog({ onClose, onSelect }: {
  onClose: () => void;
  onSelect: (hostKind: string, name: string) => void;
}) {
  const [query, setQuery] = useState("");
  const entries = ADOPTED_TRANSITIONS.filter((t) => t.hostKind && t.status !== "pending-kernel" && t.name.toLowerCase().includes(query.toLowerCase()));
  return (
    <DialogShell title="Apply Video Transition" subtitle="Choose a transition to apply at the selected clip's edit point." onClose={onClose} width={420}>
      <input autoFocus className={inputCls} placeholder="Search transitions…" value={query} onChange={(e) => setQuery(e.target.value)} />
      <div className="max-h-[320px] overflow-y-auto flex flex-col gap-0.5">
        {entries.map((t) => (
          <button key={`${t.id}-${t.name}`} className="flex items-center justify-between px-2 py-1 rounded text-left text-xs hover:bg-white/10" onClick={() => onSelect(t.hostKind!, t.name)}>
            <span>{t.name}</span><span className="text-[10px] text-muted-foreground">{t.group} · {t.status}</span>
          </button>
        ))}
        {!entries.length && <div className="text-xs text-muted-foreground">No matching transitions.</div>}
      </div>
    </DialogShell>
  );
}

export function SpeedDialog({ initialRate, durationMs, interpolation, onClose, onConfirm }: {
  initialRate: number;
  durationMs: number;
  interpolation: string;
  onClose: () => void;
  onConfirm: (draft: { rate: number; interpolation: string }) => void;
}) {
  const [pct, setPct] = useState(String(Math.round(initialRate * 100)));
  const [interp, setInterp] = useState(interpolation);
  const rate = Number(pct) / 100;
  const valid = Number.isFinite(rate) && rate >= 0.1 && rate <= 4;
  const fmt = (ms: number) => `${(ms / 1000).toFixed(2)} s`;
  return (
    <DialogShell
      title="Speed/Duration"
      subtitle="Pitch follows speed; pitch-preserved rendering is not available in this build. Time interpolation is applied by the native export renderer."
      onClose={onClose}
      footer={<><button className={ghostCls} onClick={onClose}>Cancel</button><button className={btnCls} disabled={!valid} onClick={() => onConfirm({ rate, interpolation: interp })}>OK</button></>}
    >
      <label className="text-[11px] text-muted-foreground">Speed (%)
        <input className={inputCls} type="number" min={10} max={400} value={pct} onChange={(e) => setPct(e.target.value)} />
      </label>
      <div className="text-xs text-muted-foreground">
        Duration: {fmt(durationMs)} → {valid ? fmt(durationMs / rate) : "—"}
      </div>
      <label className="text-[11px] text-muted-foreground">Time interpolation
        <select className={inputCls} value={interp} onChange={(e) => setInterp(e.target.value)}>
          <option value="frameSampling">Frame Sampling</option>
          <option value="frameBlending">Frame Blending</option>
          <option value="opticalFlow">Optical Flow</option>
        </select>
      </label>
    </DialogShell>
  );
}

export function PropertiesDialog({ clip, trackName, asset, onClose }: {
  clip: import("./plan").ClipRef;
  trackName?: string;
  asset: any;
  onClose: () => void;
}) {
  const fmtMs = (ms?: number) => (ms === undefined || !Number.isFinite(ms) ? "—" : `${(ms / 1000).toFixed(2)} s`);
  const probe = asset?.probe ?? {};
  const rows: [string, string][] = [
    ["Clip name", clip.name || "—"],
    ["Type", clip.type],
    ["Track", trackName ?? clip.trackId],
    ["Timeline duration", fmtMs(clip.to - clip.from)],
    ["Source in", fmtMs(clip.trim?.from)],
    ["Source out", fmtMs(clip.trim?.to)],
    ["Asset name", asset?.name ?? "—"],
    ["Asset duration", fmtMs(asset?.duration)],
    ["Frame size", asset?.width && asset?.height ? `${asset.width} × ${asset.height}` : "—"],
    ["Frame rate", asset?.fps ? `${asset.fps} fps` : "—"],
    ["Codec", String(probe.codec ?? probe.videoCodec ?? "—")],
    ["Storage", String(asset?.storageMode ?? "—")],
    ["Size", asset?.sizeBytes ? `${(asset.sizeBytes / 1048576).toFixed(2)} MB` : "—"],
  ];
  return (
    <DialogShell title="Media File Properties" onClose={onClose} width={440}>
      <div className="flex flex-col gap-1 text-xs">
        {rows.map(([label, value]) => (
          <div key={label} className="flex justify-between gap-4">
            <span className="text-muted-foreground">{label}</span>
            <span className="text-right">{value}</span>
          </div>
        ))}
      </div>
    </DialogShell>
  );
}

export function SimpleInfoDialog({ title, kind, onClose, native }: { title: string; kind: "about" | "requirements" | "guide"; onClose: () => void; native: boolean }) {
  const [tab, setTab] = useState<"about" | "contributors" | "models">(title.startsWith("About") ? "about" : "about");
  const webgl = (() => {
    try { return typeof document !== "undefined" && !!document.createElement("canvas").getContext("webgl2"); } catch { return false; }
  })();
  const storageOk = (() => {
    try {
      window.localStorage.setItem("octavius.probe", "1");
      window.localStorage.removeItem("octavius.probe");
      return true;
    } catch { return false; }
  })();
  const rows = kind === "guide"
    ? ["Ctrl+Z Undo · Ctrl+Shift+Z Redo", "Ctrl+X / C / V Cut, Copy, Paste", "Ctrl+I Import · Ctrl+M Export", "M Add marker · I / O Mark In/Out", "Space Play/pause · C Razor", "Ctrl+F Find clips · Ctrl+Alt+K Shortcuts", "Workflow: import media, edit on the timeline, then export MP4 or an interchange format (File > Export).", "Save with File > Save; Ctrl+S also records a version (Save Version in the top bar)."]
    : kind === "requirements"
      ? [`Runtime: ${native ? "native desktop shell" : "browser"}`, `WebGPU: ${typeof navigator !== "undefined" && "gpu" in navigator ? "available" : "unavailable - preview falls back to canvas"}`, `Hardware acceleration (WebGL2): ${webgl ? "available" : "unavailable"}`, `Local storage: ${storageOk ? "writable" : "unavailable"}`, `IndexedDB: ${typeof window !== "undefined" && "indexedDB" in window ? "available" : "unavailable"}`, `User agent: ${typeof navigator !== "undefined" ? navigator.userAgent.slice(0, 120) : "unavailable"}`, "Native export requires the desktop shell."]
      : ["Octavius Studio — a local-first editor with native Rust media, edit and export engines.", "All editing state stays in the project you save; no account is required."];
  return (
    <DialogShell title={title} onClose={onClose} width={440}>
      {title.startsWith("About") && (
        <div className="flex gap-1 border-b border-border/40">
          {(["about", "contributors", "models"] as const).map((t) => (
            <button key={t} onClick={() => setTab(t)} className={`px-2 py-1 text-xs capitalize ${tab === t ? "text-primary border-b-2 border-primary" : "text-muted-foreground"}`}>{t}</button>
          ))}
        </div>
      )}
      <div className="text-xs text-muted-foreground leading-relaxed flex flex-col gap-1">
        {title.startsWith("About") && tab !== "about"
          ? [tab === "contributors" ? "Built and maintained by the Octavius Studio contributors. Native Rust engine (media, edit, export) with a TypeScript editor UI." : "Agent X model providers are configured per workspace in Agent settings. Core editing needs no account and no network model."]
          : rows.map((r) => <div key={r}>{r}</div>)}
      </div>
    </DialogShell>
  );
}
