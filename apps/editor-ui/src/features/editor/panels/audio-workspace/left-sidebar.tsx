"use client";

import React, { useMemo, useState } from "react";
import { cn } from "@/lib/utils";
import {
  Search,
  FileAudio,
  Folder,
  ChevronDown,
  ChevronRight,
  Sliders,
  Sparkles,
  RotateCcw,
  RotateCw,
  Volume2,
  Activity,
  Music,
  AlertCircle,
  Upload,
  MonitorSpeaker,
} from "lucide-react";
import { useUploadStore } from "@/store/upload-store";
import { useEngineDispatch, useEngineSelector } from "../../engine/engine-provider";
import { selectActiveClip, selectSelection } from "../../engine/selectors";
import { applyEffect, updateEffectParams } from "../../engine/commands";
import { getAvailableChainableAudioEffects, defaultAudioParams } from "../../data/audio-effects";
import { AUDIO_PRESETS } from "../../data/audio-presets";
import type { AppliedEffect } from "../../data/video-effects";
import { addFileToTimeline } from "@/store/upload-store";
import { VectorscopeGraph } from "../components/audio-graphs";
import AutoCutSilencePanel from "../../timeline/auto-cut-silence-panel";
import { performUndo, performRedo } from "../../bridge/native-history-actions";
import { useCanUndo, useCanRedo, useRecentHistory } from "../../engine/engine-hooks";
import { showEditorNotice } from "../../editor-notice";

const fmtDuration = (sec?: number): string => {
  if (sec == null || !Number.isFinite(sec)) return "—";
  const m = Math.floor(sec / 60);
  const s = Math.floor(sec % 60);
  return `${m}:${String(s).padStart(2, "0")}`;
};

const HISTORY_LABELS: Record<string, string> = {
  APPLY_EFFECT: "Add effect",
  REMOVE_EFFECT: "Remove effect",
  UPDATE_EFFECT: "Adjust effect params",
  TOGGLE_EFFECT: "Toggle effect",
  UPDATE_CLIP: "Edit clip",
  UPDATE_TRACK: "Edit track",
  ADD_CLIP: "Add clip",
  ADD_TRACK: "Add track",
  MOVE_CLIP: "Move clip",
  TRIM_CLIP: "Trim clip",
  SPLIT_CLIP: "Split clip",
  DELETE_CLIP: "Delete clip",
  SET_TRANSFORM: "Edit transform",
  LINK_CLIPS: "Link clips",
  UNLINK_CLIPS: "Unlink clips",
};
const prettyHistoryLabel = (t: string) =>
  HISTORY_LABELS[t] ??
  t.toLowerCase().replace(/_/g, " ").replace(/^\w/, (c) => c.toUpperCase());

export function LeftSidebar() {
  const dispatch = useEngineDispatch();
  const activeClip = useEngineSelector(selectActiveClip);
  const selection = useEngineSelector(selectSelection);
  const { uploads, folders } = useUploadStore();
  const canUndo = useCanUndo();
  const canRedo = useCanRedo();
  const recentHistory = useRecentHistory(5);

  const clipId = activeClip?.id ?? (selection.length > 0 ? selection[0] : null);

  const [mediaTab, setMediaTab] = useState<"media" | "effects" | "presets" | "tools">("media");
  const [searchQuery, setSearchQuery] = useState("");
  const [expandedBins, setExpandedBins] = useState<Record<string, boolean>>({});
  const [silencePanelOpen, setSilencePanelOpen] = useState(false);

  const audioUploads = useMemo(
    () => uploads.filter((u) => u.type === "audio"),
    [uploads],
  );

  const bins = useMemo(() => {
    const audioFolderIds = new Set(
      audioUploads.map((u) => u.folderId).filter((v): v is string => !!v),
    );
    return folders
      .filter((f) => audioFolderIds.has(f.id))
      .map((f) => ({
        ...f,
        items: audioUploads.filter((u) => u.folderId === f.id),
      }));
  }, [audioUploads, folders]);

  const filteredUploads = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    if (!q) return audioUploads;
    return audioUploads.filter((u) => u.fileName.toLowerCase().includes(q));
  }, [audioUploads, searchQuery]);

  const availableEffects = useMemo(
    () => getAvailableChainableAudioEffects(),
    [],
  );

  const filteredEffects = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    if (!q) return availableEffects;
    return availableEffects.filter(
      (d) => d.name.toLowerCase().includes(q) || d.category.toLowerCase().includes(q),
    );
  }, [availableEffects, searchQuery]);

  const filteredPresets = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    const all = Object.entries(AUDIO_PRESETS).flatMap(([kind, presets]) =>
      presets.map((preset) => ({ kind, preset })),
    );
    if (!q) return all;
    return all.filter(
      ({ kind, preset }) =>
        preset.name.toLowerCase().includes(q) || kind.toLowerCase().includes(q),
    );
  }, [searchQuery]);

  const appliedEffects = useMemo(
    () => ((activeClip?.appliedEffects ?? activeClip?.details?.appliedEffects ?? []) as AppliedEffect[]),
    [activeClip],
  );

  const insertUpload = async (upload: (typeof audioUploads)[number]) => {
    const res = await addFileToTimeline(upload);
    showEditorNotice(res.success ? `Added ${upload.fileName} to timeline` : res.error ?? "Insert failed");
  };

  const applyToClip = (kind: string, params?: Record<string, number | string | boolean>, verb = "Applied") => {
    if (!clipId) {
      showEditorNotice("Select an audio clip first");
      return;
    }
    const def = getAvailableChainableAudioEffects().find((d) => d.kind === kind);
    const existing = appliedEffects.find((e) => e.kind === kind);
    if (existing) {
      dispatch(updateEffectParams(clipId, existing.id, params ?? (def ? defaultAudioParams(def) : {})));
      showEditorNotice(`${verb}${existing ? " (updated)" : ""} ${def?.name ?? kind}`);
      return;
    }
    const merged = { ...(def ? defaultAudioParams(def) : {}), ...(params ?? {}) };
    dispatch(applyEffect(clipId, kind, merged));
    showEditorNotice(`${verb} ${def?.name ?? kind}`);
  };

  const applyPreset = (kind: string, params: Record<string, number | string | boolean>, presetName: string) => {
    applyToClip(kind, params, `Applied preset "${presetName}":`);
  };

  const handleToolAction = (label: string, kind?: string) => {
    if (kind) {
      applyToClip(kind, undefined, label);
      return;
    }
    if (label === "Silence Detect") {
      if (!clipId) {
        showEditorNotice("Select an audio clip first");
        return;
      }
      setSilencePanelOpen(true);
    }
  };

  const tools: Array<{ label: string; kind?: string; icon: React.ComponentType<{ className?: string }> }> = [
    { label: "Auto Gain", kind: "normalize", icon: Sliders },
    { label: "De-Esser", kind: "de-esser", icon: Activity },
    { label: "Hum Remover", kind: "de-hum", icon: Activity },
    { label: "Noise Reduction", kind: "noise-reduction", icon: Activity },
    { label: "Voice Cleaner", kind: "speech-focus", icon: Sparkles },
    { label: "Clip Repair", kind: "de-click", icon: Activity },
    { label: "Match Loudness", kind: "loudness-normalize", icon: Volume2 },
    { label: "Silence Detect", icon: Music },
  ];

  return (
    <div className="flex flex-col h-full bg-[#121419] border-r border-border/40 select-none text-[11px] overflow-y-auto overflow-x-hidden custom-scrollbar">
      {/* ── SECTION 1: MEDIA ───────────────────────────────────────────────── */}
      <div className="flex-1 min-h-[220px] flex flex-col border-b border-border/30">
        <div className="flex items-center border-b border-border/30 bg-[#0E1015] px-1 h-8 gap-0.5">
          {(["media", "effects", "presets", "tools"] as const).map((tab) => (
            <button
              key={tab}
              onClick={() => setMediaTab(tab)}
              className={cn(
                "px-2.5 py-1 text-[10px] font-medium capitalize rounded transition-colors",
                mediaTab === tab
                  ? "bg-[#A78BFA]/20 text-[#A78BFA] border border-[#A78BFA]/30"
                  : "text-muted-foreground hover:text-foreground",
              )}
            >
              {tab === "tools" ? "Audio Tools" : tab}
            </button>
          ))}
        </div>

        <div className="p-2 border-b border-border/20">
          <div className="relative flex items-center">
            <Search className="w-3.5 h-3.5 absolute left-2 text-muted-foreground" />
            <input
              type="text"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder={
                mediaTab === "media" ? "Search audio media..." : mediaTab === "effects" ? "Search effects..." : mediaTab === "presets" ? "Search presets..." : "Search tools..."
              }
              className="w-full bg-[#171920] border border-white/5 rounded pl-7 pr-2 py-1 text-[10px] text-foreground placeholder:text-muted-foreground/60 focus:outline-none focus:border-[#A78BFA]/40"
            />
          </div>
        </div>

        <div className="flex-1 min-h-0 overflow-y-auto px-2 py-1 space-y-0.5">
          {mediaTab === "media" && (
            <>
              {filteredUploads.length === 0 ? (
                <div className="p-3 text-center text-[9.5px] text-muted-foreground/70 space-y-1.5">
                  <Upload className="w-5 h-5 mx-auto text-muted-foreground/40" />
                  <p>{audioUploads.length === 0 ? "No audio imported yet." : "No audio matches the search."}</p>
                  <p className="text-muted-foreground/50">Import audio from the Media panel or drag it onto the timeline.</p>
                </div>
              ) : (
                filteredUploads.map((u) => (
                  <button
                    key={u.id}
                    onClick={() => void insertUpload(u)}
                    title="Add to timeline at the playhead"
                    className="w-full p-1.5 rounded bg-[#171920]/60 hover:bg-[#171920] border border-white/5 hover:border-[#A78BFA]/30 flex items-center gap-2 cursor-pointer text-left transition-colors"
                  >
                    <div className="w-7 h-7 rounded bg-[#A78BFA]/15 flex items-center justify-center text-[#A78BFA] shrink-0 border border-[#A78BFA]/25">
                      <FileAudio className="w-4 h-4" />
                    </div>
                    <div className="flex-1 min-w-0">
                      <div className="text-[10px] font-medium text-foreground truncate">{u.fileName}</div>
                      <div className="text-[9px] text-muted-foreground flex items-center justify-between gap-2">
                        <span>{fmtDuration(u.duration)}</span>
                        <span className="text-[#A78BFA]/70">{u.status === "completed" ? "Ready" : u.status}</span>
                      </div>
                    </div>
                  </button>
                ))
              )}

              {bins.length > 0 && (
                <div className="pt-2">
                  <div className="px-1 pb-1 text-[9px] font-semibold text-muted-foreground/70 uppercase tracking-wider">Bins ({bins.length})</div>
                  {bins.map((bin) => {
                    const isExp = expandedBins[bin.id] ?? false;
                    return (
                      <div key={bin.id}>
                        <button
                          onClick={() => setExpandedBins((prev) => ({ ...prev, [bin.id]: !prev[bin.id] }))}
                          className="w-full flex items-center justify-between px-2 py-1 rounded hover:bg-white/5 text-[10px] text-muted-foreground hover:text-foreground"
                        >
                          <span className="flex items-center gap-1.5 truncate">
                            {isExp ? <ChevronDown className="w-2.5 h-2.5" /> : <ChevronRight className="w-2.5 h-2.5" />}
                            <Folder className="w-3 h-3 text-[#A78BFA]/80 shrink-0" />
                            <span className="truncate">{bin.name}</span>
                          </span>
                          <span className="text-[8.5px] text-muted-foreground/60">{bin.items.length}</span>
                        </button>
                        {isExp && (
                          <div className="pl-7 pr-1 py-0.5 space-y-0.5">
                            {bin.items.map((u) => (
                              <button
                                key={u.id}
                                onClick={() => void insertUpload(u)}
                                className="flex items-center gap-1.5 w-full text-left py-0.5 text-[9px] text-muted-foreground/80 hover:text-foreground truncate"
                              >
                                <FileAudio className="w-2.5 h-2.5 shrink-0" />
                                <span className="truncate">{u.fileName}</span>
                              </button>
                            ))}
                          </div>
                        )}
                      </div>
                    );
                  })}
                </div>
              )}
            </>
          )}

          {mediaTab === "effects" && (
            <>
              {filteredEffects.length === 0 ? (
                <p className="p-3 text-center text-[9.5px] text-muted-foreground/70">No effects match the search.</p>
              ) : (
                filteredEffects.map((def) => (
                  <div key={def.kind} className="flex items-center justify-between p-1.5 rounded bg-[#171920]/60 border border-white/5 hover:border-[#A78BFA]/30 gap-1.5">
                    <div className="min-w-0">
                      <div className="text-[9.5px] font-medium text-foreground truncate">{def.name}</div>
                      <div className="text-[8px] text-muted-foreground capitalize">{def.category}</div>
                    </div>
                    <button
                      onClick={() => applyToClip(def.kind)}
                      className="px-2 py-0.5 rounded bg-[#A78BFA]/20 hover:bg-[#A78BFA]/30 text-[#A78BFA] text-[9px] font-semibold shrink-0"
                    >
                      Add
                    </button>
                  </div>
                ))
              )}
            </>
          )}

          {mediaTab === "presets" && (
            <>
              {filteredPresets.length === 0 ? (
                <p className="p-3 text-center text-[9.5px] text-muted-foreground/70">No presets match the search.</p>
              ) : (
                filteredPresets.map(({ kind, preset }) => (
                  <button
                    key={`${kind}-${preset.id}`}
                    onClick={() => applyPreset(kind, preset.params, preset.name)}
                    className="w-full text-left p-1.5 rounded bg-[#171920]/60 border border-white/5 hover:border-[#A78BFA]/30 transition-colors"
                  >
                    <div className="text-[9.5px] font-medium text-foreground">{preset.name}</div>
                    <div className="text-[8px] text-muted-foreground capitalize">{kind.replace(/-/g, " ")}</div>
                  </button>
                ))
              )}
            </>
          )}

          {mediaTab === "tools" && (
            <div className="grid grid-cols-2 gap-1.5 pt-1">
              {tools.map((tool) => {
                const Icon = tool.icon;
                return (
                  <button
                    key={tool.label}
                    onClick={() => handleToolAction(tool.label, tool.kind)}
                    className="px-2 py-1.5 rounded bg-[#171920] hover:bg-[#A78BFA]/20 hover:border-[#A78BFA]/40 border border-white/5 text-[9.5px] font-medium text-foreground flex items-center justify-between transition-colors"
                  >
                    <span>{tool.label}</span>
                    <Icon className="w-3 h-3 text-[#A78BFA]" />
                  </button>
                );
              })}
            </div>
          )}
        </div>
      </div>

      {/* ── SECTION 2: QUICK TOOLS ─────────────────────────────────────────── */}
      <div className="p-2 border-b border-border/30 bg-[#0F1116] shrink-0">
        <div className="text-[9px] font-semibold text-muted-foreground/70 uppercase tracking-wider mb-1.5 flex items-center justify-between">
          <span>Quick Rack</span>
          <span className="text-[7.5px] text-[#A78BFA]/70 normal-case tracking-normal">applies to selected clip</span>
        </div>
        <div className="grid grid-cols-2 gap-1.5">
          {tools.map((tool) => {
            const Icon = tool.icon;
            return (
              <button
                key={tool.label}
                onClick={() => handleToolAction(tool.label, tool.kind)}
                className="px-2 py-1.5 rounded bg-[#171920] hover:bg-[#A78BFA]/20 hover:border-[#A78BFA]/40 border border-white/5 text-[9.5px] font-medium text-foreground flex items-center justify-between transition-colors"
              >
                <span>{tool.label}</span>
                <Icon className="w-3 h-3 text-[#A78BFA]" />
              </button>
            );
          })}
        </div>
      </div>

      {/* ── SECTION 3: METERS & MONITORING ─────────────────────────────────── */}
      <div className="p-2 border-b border-border/30 bg-[#0C0E14] shrink-0 flex flex-col items-center">
        <div className="w-full flex items-center justify-between text-[9px] font-semibold text-muted-foreground/70 uppercase tracking-wider">
          <span>Meters</span>
          <span className="text-[7.5px] text-[#A78BFA] font-mono">LIVE TAP</span>
        </div>
        <div className="w-[132px] h-[132px] relative my-1 rounded-full overflow-hidden border border-[#A78BFA]/30 bg-[#08090C] shadow-[0_0_15px_rgba(155,115,255,0.12)]">
          <VectorscopeGraph clipId={clipId} height={132} />
        </div>
        <div className="flex items-center gap-1.5 text-[8px] text-muted-foreground/50 font-mono mt-0.5">
          <MonitorSpeaker className="w-3 h-3" />
          <span>Mono / surround / A-B monitoring are not available in this build</span>
        </div>
      </div>

      {/* ── SECTION 4: HISTORY ─────────────────────────────────────────────── */}
      <div className="p-2 bg-[#0E1015] h-[128px] shrink-0 flex flex-col justify-between">
        <div className="flex items-center justify-between text-[9px] font-semibold text-muted-foreground/70 uppercase tracking-wider">
          <span>History</span>
          <div className="flex items-center gap-1">
            <button
              onClick={() => void performUndo()}
              disabled={!canUndo}
              title="Undo"
              className="p-1 rounded text-muted-foreground hover:text-foreground hover:bg-white/5 disabled:opacity-30"
            >
              <RotateCcw className="w-3 h-3" />
            </button>
            <button
              onClick={() => void performRedo()}
              disabled={!canRedo}
              title="Redo"
              className="p-1 rounded text-muted-foreground hover:text-foreground hover:bg-white/5 disabled:opacity-30"
            >
              <RotateCw className="w-3 h-3" />
            </button>
          </div>
        </div>
        <div className="space-y-0.5 overflow-y-auto text-[9px] flex-1 pr-1 pt-1">
          {recentHistory.length === 0 ? (
            <div className="flex items-start gap-1.5 text-muted-foreground/60 px-1 py-1">
              <AlertCircle className="w-3 h-3 mt-0.5 shrink-0" />
              <span>No edits recorded yet in this session.</span>
            </div>
          ) : (
            recentHistory.map((entry, i) => (
              <div
                key={`${i}-${entry.commandType}`}
                className="flex items-center justify-between gap-2 text-foreground/85 py-0.5 px-1 rounded hover:bg-white/5"
              >
                <span className="truncate">
                  {entry.description ?? prettyHistoryLabel(entry.commandType)}
                  {entry.detail ? <span className="text-muted-foreground/60"> ({entry.detail})</span> : null}
                </span>
              </div>
            ))
          )}
        </div>
      </div>

      {silencePanelOpen && clipId && (
        <AutoCutSilencePanel clipId={clipId} onClose={() => setSilencePanelOpen(false)} />
      )}
    </div>
  );
}
