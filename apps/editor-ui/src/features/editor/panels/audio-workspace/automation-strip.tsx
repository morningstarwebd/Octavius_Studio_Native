"use client";

import React, { useCallback, useMemo, useState } from "react";
import { cn } from "@/lib/utils";
import { Plus } from "lucide-react";
import {
  useEngineSelector,
  useEnginePlayhead,
  useEngineDispatch,
} from "../../engine";
import { selectActiveClip, selectSelection, selectAllClips, selectFps } from "../../engine/selectors";
import { setPlayhead } from "../../engine/commands";
import {
  useKeyframeStore,
  getAnimatedPropertiesForClip,
} from "../../store/use-keyframe-store";
import { getAudioEffectDef } from "../../data/audio-effects";
import KeyframeTimelineLane from "../components/keyframe-timeline-lane";
import type { AppliedEffect } from "../../data/video-effects";

const LANE_COLORS = ["#A855F7", "#38BDF8", "#C084FC", "#818CF8", "#F472B6", "#34D399", "#FBBF24"] as const;

interface LaneCandidate {
  property: string;
  label: string;
}

/**
 * Automation lanes for the selected clip — data-driven off the real keyframe
 * store (same store the Keyframe Panel and effect-param stopwatches write).
 * No hardcoded curves, no fake inspectors. Lanes are created for animatable
 * effect params (stopwatch buttons in the cards) and for clip volume.
 */
export function AutomationStrip() {
  const dispatch = useEngineDispatch();
  const playhead = useEnginePlayhead();
  const fpsSelector = useEngineSelector(selectFps);
  const fps = typeof fpsSelector === "number" && fpsSelector > 0 ? fpsSelector : 30;
  useKeyframeStore(); // subscribe: re-render on any keyframe change

  const rawActiveClip = useEngineSelector(selectActiveClip);
  const selection = useEngineSelector(selectSelection);
  const allClips = useEngineSelector(selectAllClips);

  const clip =
    rawActiveClip ??
    (selection.length > 0 ? allClips.find((c) => c.id === selection[0]) : undefined) ??
    allClips.find((c) => c.type === "audio" || (c.details as any)?.hasAudio) ??
    null;

  const clipId = clip?.id ?? null;
  const clipFrom = clip?.display?.from ?? 0;
  const clipTo = clip?.display?.to ?? 1000;
  const playheadLocal = playhead - clipFrom;

  // Keyframe store subscription above guarantees re-render on track changes,
  // and the component re-renders on playhead moves regardless.
  const animated = clipId ? getAnimatedPropertiesForClip(clipId) : [];

  const lanes = useMemo(
    () =>
      animated
        .filter((p) => p.group === "audio" || p.group === "effects")
        .map((p, i) => ({
          id: p.path,
          property: p.path,
          label: p.effectName ? `${p.effectName} • ${p.label}` : p.label,
          count: p.track.keyframes.length,
          color: LANE_COLORS[i % LANE_COLORS.length],
        })),
    [animated],
  );

  const [selectedLaneId, setSelectedLaneId] = useState<string | null>(null);
  const effectiveSelected = selectedLaneId && lanes.some((l) => l.id === selectedLaneId)
    ? selectedLaneId
    : lanes[0]?.id ?? null;

  // Candidates for the "add lane" dropdown: everything animatable on this clip
  const candidates = useMemo((): LaneCandidate[] => {
    if (!clip) return [];
    const out: LaneCandidate[] = [];
    const existing = new Set(lanes.map((l) => l.property));
    if (!existing.has("volume")) {
      out.push({ property: "volume", label: "Volume" });
    }
    const applied = (clip.appliedEffects ?? clip.details?.appliedEffects ?? []) as AppliedEffect[];
    for (const eff of applied) {
      const def = getAudioEffectDef(eff.kind);
      if (!def) continue;
      for (const ctrl of def.controls) {
        if (!ctrl.animatable) continue;
        const property = `effect.${eff.id}.${ctrl.key}`;
        if (existing.has(property)) continue;
        out.push({ property, label: `${def.name} • ${ctrl.label}` });
      }
    }
    return out;
  }, [clip, lanes]);

  const { addKeyframe } = useKeyframeStore();

  const addLane = useCallback(
    (property: string) => {
      if (!clipId) return;
      // Seed the lane with a keyframe at the playhead so it materializes as a
      // real track. Value = the current (or default) param value.
      let value: number = 0;
      if (property === "volume") {
        value = 100;
      } else {
        const parts = property.split(".");
        const effectId = parts[1];
        const paramKey = parts.slice(2).join(".");
        const applied = (clip?.appliedEffects ?? clip?.details?.appliedEffects ?? []) as AppliedEffect[];
        const eff = applied.find((e) => e.id === effectId);
        const raw = eff?.params?.[paramKey];
        value = typeof raw === "number" ? raw : Number(raw ?? 0) || 0;
      }
      addKeyframe(clipId, property as any, Math.max(0, Math.min(clipTo - clipFrom, playheadLocal)), value, "linear");
      setSelectedLaneId(property);
    },
    [clipId, clip, addKeyframe, clipFrom, clipTo, playheadLocal],
  );

  if (!clipId) {
    return (
      <div className="h-[110px] border-t border-border/40 bg-[#0C0E14] flex items-center justify-center text-[10px] text-muted-foreground select-none shrink-0">
        Select an audio clip to edit its automation lanes.
      </div>
    );
  }

  return (
    <div className="h-[120px] border-t border-border/40 bg-[#0C0E14] select-none shrink-0 flex flex-col overflow-hidden text-[10px]">
      {/* Header */}
      <div className="h-6 px-3 flex items-center justify-between border-b border-border/30 bg-[#0E1015] shrink-0 gap-2">
        <div className="flex items-center gap-2 min-w-0">
          <span className="text-[9px] font-semibold text-[#A78BFA] uppercase tracking-wider">Automation</span>
          <span className="text-[8px] text-muted-foreground/60 font-mono truncate">
            {clip?.name || "clip"} · {lanes.length} lane{lanes.length === 1 ? "" : "s"}
          </span>
        </div>
        <div className="flex items-center gap-1.5 flex-none">
          <span className="text-[7px] text-muted-foreground/50 hidden md:inline">
            ◇ on any slider adds a keyframe
          </span>
          {candidates.length > 0 && (
            <div className="relative group">
              <button
                className="flex items-center gap-1 px-1.5 py-0.5 rounded border border-[#A78BFA]/30 text-[8.5px] text-[#A78BFA] hover:bg-[#A78BFA]/15 transition-colors"
                title="Add automation lane"
              >
                <Plus className="w-2.5 h-2.5" /> Lane
              </button>
              <div className="absolute right-0 top-full z-30 mt-1 w-56 max-h-48 overflow-y-auto rounded border border-white/10 bg-[#171920] shadow-xl hidden group-hover:block">
                {candidates.map((cand) => (
                  <button
                    key={cand.property}
                    onClick={() => addLane(cand.property)}
                    className="block w-full text-left px-2 py-1 text-[9px] text-foreground/90 hover:bg-[#A78BFA]/20 truncate"
                  >
                    {cand.label}
                  </button>
                ))}
              </div>
            </div>
          )}
        </div>
      </div>

      {/* Body */}
      <div className="flex-1 min-h-0 flex overflow-hidden">
        {/* Lane list */}
        <div className="w-[190px] flex-none border-r border-border/30 bg-[#0F1116] flex flex-col overflow-y-auto">
          {lanes.length === 0 ? (
            <div className="p-2 text-[9px] text-muted-foreground/80 space-y-1">
              <p className="font-medium text-muted-foreground">No lanes yet</p>
              <p>Use the ◇ stopwatch next to any effect slider, or Volume, to animate it.</p>
            </div>
          ) : (
            lanes.map((lane) => (
              <button
                key={lane.id}
                onClick={() => setSelectedLaneId(lane.id)}
                className={cn(
                  "flex items-center gap-1.5 px-2 py-1 text-left border-b border-white/5 transition-colors",
                  effectiveSelected === lane.id
                    ? "bg-[#A78BFA]/12 text-foreground border-l-2 border-l-[#A78BFA]"
                    : "text-muted-foreground hover:bg-white/5",
                )}
              >
                <span className="w-1.5 h-1.5 rounded-full shrink-0" style={{ background: lane.color }} />
                <span className="flex-1 min-w-0 truncate text-[9px] font-medium">{lane.label}</span>
                <span className="text-[8px] font-mono text-muted-foreground/60 shrink-0">{lane.count}</span>
              </button>
            ))
          )}
        </div>

        {/* Lane timelines (stacked, clip-local ms) */}
        <div className="flex-1 min-w-0 overflow-y-auto overflow-x-hidden bg-[#08090C]">
          {lanes.length === 0 ? (
            <div className="h-full flex items-center justify-center text-[10px] text-muted-foreground/60">
              Nothing automated on this clip yet.
            </div>
          ) : (
            lanes.map((lane) => (
              <div
                key={lane.id}
                onClick={() => setSelectedLaneId(lane.id)}
                className={cn(
                  "border-b border-white/5 flex items-center pl-1 cursor-pointer",
                  effectiveSelected === lane.id ? "bg-white/[0.03]" : "opacity-80",
                )}
              >
                <KeyframeTimelineLane
                  clipId={clipId}
                  property={lane.property as any}
                  clipFromMs={clipFrom}
                  clipToMs={clipTo}
                  currentTimeMs={Math.max(clipFrom, Math.min(clipTo, playhead))}
                  isSelected={effectiveSelected === lane.id}
                  onSelect={() => setSelectedLaneId(lane.id)}
                  onSeek={(ms) => dispatch(setPlayhead(ms))}
                  height={26}
                  fps={fps}
                />
              </div>
            ))
          )}
        </div>
      </div>
    </div>
  );
}
