"use client";

import React, { useState, useMemo, useEffect } from "react";
import { cn } from "@/lib/utils";
import {
  Search,
  Eye,
  EyeOff,
  Plus,
  Trash2,
  ChevronDown,
  ChevronUp,
  ArrowRight,
} from "lucide-react";
import { useEngineDispatch, useEngineSelector } from "../../engine/engine-provider";
import { selectActiveClip, selectSelection, selectAllClips, selectOrderedTracks } from "../../engine/selectors";
import { getTrackGroup } from "../../engine/engine-core";
import {
  defaultAudioParams,
  getAudioEffectDef,
  getAvailableChainableAudioEffects,
  isAudioEffectChainable,
  type AudioEffectDef,
} from "../../data/audio-effects";
import type { AppliedEffect } from "../../data/video-effects";
import { applyEffect, removeEffect, toggleEffect, updateEffectParams } from "../../engine/commands";
import { pollNativeMeter } from "../../player/lib/native-meter-tick";
import { showEditorNotice } from "../../editor-notice";

export function RightSidebar() {
  const dispatch = useEngineDispatch();
  const rawActiveClip = useEngineSelector(selectActiveClip);
  const selection = useEngineSelector(selectSelection);
  const allClips = useEngineSelector(selectAllClips);

  // Common clip context shared with central cards
  const clip = useMemo(() => {
    if (rawActiveClip) return rawActiveClip;
    if (selection.length > 0) {
      const found = allClips.find((c) => c.id === selection[0]);
      if (found) return found;
    }
    const audioClip = allClips.find((c) => c.type === "audio" || (c.details as any)?.hasAudio);
    if (audioClip) return audioClip;
    return allClips[0] ?? null;
  }, [rawActiveClip, selection, allClips]);

  const clipId = clip?.id ?? null;

  const [activeTab, setActiveTab] = useState<"stack" | "library" | "settings">("stack");
  const [searchQuery, setSearchQuery] = useState("");

  // Live post-rack output meters (native tap; 100 ms poll)
  const [meterDb, setMeterDb] = useState<{ left: number; right: number }>({ left: -60, right: -60 });
  const audioTracks = useEngineSelector(selectOrderedTracks).filter((t: any) => getTrackGroup(t) === "audio");

  // Poll native meter during playback
  useEffect(() => {
    let active = true;
    const interval = setInterval(async () => {
      if (!active) return;
      const frame = await pollNativeMeter();
      if (frame && frame.hasSignal) {
        setMeterDb({
          left: Math.max(-60, Math.min(0, frame.leftPeakDb)),
          right: Math.max(-60, Math.min(0, frame.rightPeakDb)),
        });
      } else {
        setMeterDb({ left: -60, right: -60 });
      }
    }, 100);
    return () => {
      active = false;
      clearInterval(interval);
    };
  }, []);

  // Applied audio effects from active clip
  const appliedEffects: AppliedEffect[] = useMemo(() => {
    if (!clip) return [];
    return (clip.appliedEffects ?? clip.details?.appliedEffects ?? []) as AppliedEffect[];
  }, [clip]);

  // Library = production, chainable, not removed (shared helper).
  const allDefs = useMemo(() => getAvailableChainableAudioEffects(), []);

  // Filtered library effects
  const filteredLibrary = useMemo(() => {
    if (!searchQuery.trim()) return allDefs;
    const q = searchQuery.toLowerCase();
    return allDefs.filter(
      (d: AudioEffectDef) => d.name.toLowerCase().includes(q) || d.category.toLowerCase().includes(q)
    );
  }, [allDefs, searchQuery]);

  // Bypass an effect. Honors the section-level __muted flag too: if the
  // section bypass-all muted this effect, the stack's eye button clears that
  // flag instead of toggling the redundant enabled bit.
  const handleToggleMute = (effId: string) => {
    if (!clipId) return;
    const eff = appliedEffects.find((e) => e.id === effId);
    if (!eff) return;
    if (eff.params?.__muted) {
      const nextParams = { ...(eff.params ?? {}), __muted: false };
      dispatch(updateEffectParams(clipId, effId, nextParams));
      return;
    }
    dispatch(toggleEffect(clipId, effId, eff.enabled === false));
  };

  const handleRemove = (effId: string) => {
    if (!clipId) return;
    dispatch(removeEffect(clipId, effId));
  };

  const handleAddEffect = (kind: string) => {
    if (!clipId) {
      showEditorNotice("Select an audio clip first to apply an effect");
      return;
    }
    const def = getAudioEffectDef(kind);
    if (!def || def.status !== "production" || !isAudioEffectChainable(def.kind)) {
      showEditorNotice(`"${def?.name ?? kind}" cannot be inserted into the effect chain`);
      return;
    }
    dispatch(applyEffect(clipId, kind, defaultAudioParams(def)));
    showEditorNotice(`Added ${def.name} to clip`);
  };

  // Reorder effects in the processing chain
  const moveEffect = (index: number, direction: -1 | 1) => {
    if (!clipId || index + direction < 0 || index + direction >= appliedEffects.length) return;
    const reordered = [...appliedEffects];
    const temp = reordered[index];
    reordered[index] = reordered[index + direction];
    reordered[index + direction] = temp;
    dispatch({
      type: "UPDATE_CLIP",
      payload: {
        clipId,
        appliedEffects: reordered.map((e) => ({
          id: e.id,
          kind: e.kind,
          params: e.params ?? {},
          enabled: e.enabled !== false,
        })),
      },
    });
  };

  const meterHeight = (db: number) => {
    const clamped = Math.max(-60, Math.min(0, db));
    return ((clamped + 60) / 60) * 100;
  };

  return (
    <div className="flex flex-col h-full bg-[#121419] border-l border-border/40 select-none text-[11px] overflow-y-auto overflow-x-hidden custom-scrollbar">
      {/* ── SECTION 1: EFFECTS STACK / LIBRARY / SETTINGS ───────────────────── */}
      <div className="flex-[1.6] min-h-0 flex flex-col border-b border-border/30 overflow-hidden">
        {/* Tab Bar */}
        <div className="flex items-center border-b border-border/30 bg-[#0E1015] px-1 h-8 shrink-0">
          {(["stack", "library", "settings"] as const).map((tab) => (
            <button
              key={tab}
              onClick={() => setActiveTab(tab)}
              className={cn(
                "px-3 py-1 text-[10px] font-medium capitalize rounded transition-colors",
                activeTab === tab
                  ? "bg-[#9B73FF]/20 text-[#B895FF] border border-[#9B73FF]/40 font-semibold"
                  : "text-muted-foreground hover:text-foreground"
              )}
            >
              {tab === "stack" ? "Effects Stack" : tab}
            </button>
          ))}
        </div>

        {/* Search Field */}
        <div className="p-2 border-b border-border/20 shrink-0">
          <div className="relative flex items-center">
            <Search className="w-3.5 h-3.5 absolute left-2 text-muted-foreground" />
            <input
              type="text"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder="Search audio effects... (Ctrl+/)"
              className="w-full bg-[#171920] border border-white/5 rounded pl-7 pr-2 py-1 text-[10px] text-foreground placeholder:text-muted-foreground/60 focus:outline-none focus:border-[#9B73FF]/40"
            />
          </div>
        </div>

        {/* Tab Content */}
        <div className="flex-1 overflow-y-auto min-h-0 p-1.5 space-y-1">
          {activeTab === "stack" && (
            <>
              {appliedEffects.length > 0 ? (
                appliedEffects.map((eff, idx) => {
                  const audioDef = getAudioEffectDef(eff.kind);
                  const name = audioDef?.name ?? eff.kind;
                  const isMuted = !eff.enabled || Boolean(eff.params?.__muted);

                  return (
                    <div
                      key={eff.id}
                      className={cn(
                        "flex items-center justify-between px-2 py-1.5 rounded border transition-colors group",
                        isMuted
                          ? "bg-white/[0.02] border-white/5 opacity-50"
                          : "bg-[#171920] border-white/5 hover:border-[#9B73FF]/30"
                      )}
                    >
                      <div className="flex items-center gap-1.5 truncate">
                        {/* Reorder Buttons */}
                        <div className="flex flex-col gap-0.5 opacity-60 group-hover:opacity-100">
                          <button
                            onClick={() => moveEffect(idx, -1)}
                            disabled={idx === 0}
                            className="p-0.5 hover:text-foreground disabled:opacity-20"
                            title="Move Up in Chain"
                          >
                            <ChevronUp className="w-2.5 h-2.5" />
                          </button>
                          <button
                            onClick={() => moveEffect(idx, 1)}
                            disabled={idx === appliedEffects.length - 1}
                            className="p-0.5 hover:text-foreground disabled:opacity-20"
                            title="Move Down in Chain"
                          >
                            <ChevronDown className="w-2.5 h-2.5" />
                          </button>
                        </div>

                        <span className="w-4 h-4 rounded bg-[#9B73FF]/20 text-[#B895FF] text-[8px] font-bold flex items-center justify-center shrink-0">
                          FX
                        </span>
                        <span className="font-medium text-foreground truncate max-w-[150px]">
                          {name}
                        </span>
                      </div>

                      <div className="flex items-center gap-1">
                        <button
                          onClick={() => handleToggleMute(eff.id)}
                          className="p-1 rounded text-muted-foreground hover:text-foreground hover:bg-white/5"
                          title={isMuted ? "Enable Effect" : "Bypass Effect"}
                        >
                          {isMuted ? (
                            <EyeOff className="w-3 h-3 text-muted-foreground/40" />
                          ) : (
                            <Eye className="w-3 h-3 text-[#B895FF]" />
                          )}
                        </button>
                        <button
                          onClick={() => handleRemove(eff.id)}
                          className="p-1 rounded text-muted-foreground/40 hover:text-red-400 hover:bg-white/5"
                          title="Remove Effect"
                        >
                          <Trash2 className="w-3 h-3" />
                        </button>
                      </div>
                    </div>
                  );
                })
              ) : (
                /* Empty state when clip has no applied effects */
                <div className="p-4 text-center text-muted-foreground text-[10px] space-y-2">
                  <p>No audio effects applied to this clip yet.</p>
                  <p className="text-[9px] text-muted-foreground/60">
                    Switch to the Library tab above to browse the available effects, or use the quick buttons below:
                  </p>
                  <div className="flex flex-col gap-1 pt-1">
                    <button
                      onClick={() => handleAddEffect("parametric-eq")}
                      className="px-2 py-1 rounded bg-white/5 hover:bg-[#9B73FF]/20 text-[#B895FF] text-[9.5px] font-medium"
                    >
                      + Add Parametric EQ
                    </button>
                    <button
                      onClick={() => handleAddEffect("compressor")}
                      className="px-2 py-1 rounded bg-white/5 hover:bg-[#9B73FF]/20 text-[#B895FF] text-[9.5px] font-medium"
                    >
                      + Add Compressor
                    </button>
                  </div>
                </div>
              )}
            </>
          )}

          {activeTab === "library" && (
            <div className="space-y-1.5">
              {filteredLibrary.map((def: AudioEffectDef) => (
                <div
                  key={def.kind}
                  onClick={() => handleAddEffect(def.kind)}
                  className="flex items-center justify-between p-1.5 rounded bg-[#171920] hover:bg-[#9B73FF]/15 border border-white/5 hover:border-[#9B73FF]/40 cursor-pointer transition-colors"
                >
                  <div className="min-w-0 pr-2">
                    <div className="text-[10px] font-medium text-foreground truncate">
                      {def.name}
                    </div>
                    <div className="text-[8px] text-muted-foreground capitalize">
                      {def.category}
                    </div>
                  </div>
                  <button className="px-2 py-0.5 rounded bg-[#9B73FF]/20 hover:bg-[#9B73FF]/30 text-[#B895FF] text-[9px] font-semibold flex items-center gap-0.5 shrink-0">
                    <Plus className="w-2.5 h-2.5" />
                    <span>Add</span>
                  </button>
                </div>
              ))}
            </div>
          )}

          {activeTab === "settings" && (
            <div className="p-2 space-y-2 text-[10px] text-muted-foreground">
              <p className="text-muted-foreground/70 leading-snug">
                Session facts from the running engine — informational, not editable here.
              </p>
              {[
                ["Sample Rate", "48.0 kHz"],
                ["DSP Block", "128 frames"],
                ["Live-safe kinds", "36 of 44"],
                ["Export QC / ceiling", "Not implemented"],
                ["Underrun protection", "Auto-pause after 3 underruns / 1 s"],
                ["Automation accuracy", "Per-block (k-rate) for worklets"],
              ].map(([k, v]) => (
                <div key={k} className="flex justify-between items-center py-1 border-b border-white/5">
                  <span>{k}</span>
                  <span className="text-foreground font-mono text-[9px]">{v}</span>
                </div>
              ))}
              <p className="text-[8.5px] text-muted-foreground/50 leading-snug pt-1">
                Reference: docs/system_INFO/AUDIO_CONCURRENCY_CONTRACT.md · AUDIO_PARAM_CLASSIFICATION.md
              </p>
            </div>
          )}
        </div>
      </div>

      {/* ── SECTION 2: OUTPUT METERS ────────────────────────────────────────── */}
      <div className="h-[118px] p-2 border-b border-border/30 bg-[#0C0E14] shrink-0 flex flex-col justify-between">
        <div className="flex items-center justify-between text-[10px] font-semibold text-muted-foreground/80 uppercase tracking-wider">
          <span>Output Meters</span>
          <span className="text-[8px] text-[#B895FF] bg-white/5 px-1.5 py-0.5 rounded font-mono">Stereo Bus</span>
        </div>

        <div className="flex items-center justify-between gap-3 px-2 py-1 flex-1 min-h-0">
          <div className="flex items-center gap-1.5 h-full">
            <div className="flex flex-col justify-between text-[7px] text-white/30 h-full text-right font-mono pr-0.5">
              <span>0</span>
              <span>-6</span>
              <span>-12</span>
              <span>-18</span>
              <span>-24</span>
              <span>-36</span>
              <span>-48</span>
              <span>-60</span>
            </div>
            <div className="flex gap-1 h-full items-end">
              <div className="w-2 h-full bg-[#08090C] rounded-sm border border-white/10 overflow-hidden flex flex-col justify-end">
                <div
                  className="w-full bg-gradient-to-t from-[#22C55E] via-[#EAB308] to-[#EF4444] rounded-b-sm transition-[height] duration-75"
                  style={{ height: `${meterHeight(meterDb.left)}%` }}
                />
              </div>
              <div className="w-2 h-full bg-[#08090C] rounded-sm border border-white/10 overflow-hidden flex flex-col justify-end">
                <div
                  className="w-full bg-gradient-to-t from-[#22C55E] via-[#EAB308] to-[#EF4444] rounded-b-sm transition-[height] duration-75"
                  style={{ height: `${meterHeight(meterDb.right)}%` }}
                />
              </div>
            </div>
          </div>
          <p className="flex-1 text-[8px] leading-snug text-muted-foreground/60 font-mono">
            Post-rack output peak (true per-channel). Unity gain: master fader is not exposed — output is 0 dBFS reference.
          </p>
        </div>
      </div>

      {/* ── SECTION 3: TRACK ROUTING (single additive bus) ───────────────────── */}
      <div className="h-[104px] p-2 bg-[#0E1015] shrink-0 flex flex-col justify-between border-t border-border/20">
        <div className="flex items-center justify-between text-[10px] font-semibold text-muted-foreground/80 uppercase tracking-wider">
          <span>Routing</span>
          <span className="text-[8px] text-[#B895FF] font-mono">Single Stereo Bus</span>
        </div>

        <div className="space-y-1 text-[9px] overflow-y-auto min-h-0">
          {audioTracks.length === 0 ? (
            <p className="text-muted-foreground/60 px-1">No audio tracks in this project.</p>
          ) : (
            audioTracks.map((track) => (
              <div key={track.id} className="flex items-center justify-between py-0.5 px-1.5 rounded bg-white/5 gap-2">
                <span className="text-foreground/90 font-medium truncate">
                  {track.name || track.id.slice(0, 6)}
                  {track.muted ? <span className="text-amber-400/80"> (muted)</span> : null}
                </span>
                <div className="flex items-center gap-1 text-[#B895FF] shrink-0">
                  <ArrowRight className="w-2.5 h-2.5 opacity-60" />
                  <span>Stereo Bus</span>
                </div>
              </div>
            ))
          )}
          <p className="text-[7.5px] text-muted-foreground/45 px-1 leading-snug">
            This build has one additive stereo bus (no sub-mixes, sends or buses by design).
          </p>
        </div>
      </div>
    </div>
  );
}
