"use client";

/**
 * effects-tab.tsx
 * ──────────────────────────────────────────────────────────────
 * The "Effects" tab for the Project Panel.
 * Drop this next to the existing ProjectPanel media content and
 * wrap both in a two-tab layout (Media | Effects).
 *
 * INTEGRATION:
 *  1. Import this component in project-panel.tsx
 *  2. Add a state: const [tab, setTab] = useState<"media" | "effects">("media")
 *  3. Show <TabBar> at the top of the panel
 *  4. Conditionally render <EffectsTab /> or the existing media content
 *
 * DRAG TO TIMELINE:
 *  Dragging an effect card sets drag data that the timeline's drop handler
 *  reads to apply the effect to the clip under the cursor.
 *
 * DRAGGING A TRANSITION:
 *  Dragging a transition card sets drag data with type "transition" which
 *  the timeline reads to insert a transition between two clips.
 */

import React, { useState, useMemo, useCallback } from "react";
import { cn } from "@/lib/utils";
import { Input } from "@/components/ui/input";
import {
  Search,
  ChevronDown,
  ChevronRight,
} from "lucide-react";
import {
  TAB_GLYPHS,
} from "@/components/shared/octavius-icons";
import {
  VIDEO_EFFECTS,
  VideoEffectDef,
  EFFECT_CATEGORY_LABELS,
  EFFECT_CATEGORY_ORDER,
  getEffectsByCategory,
  isEffectDisabled,
} from "../data/video-effects";
import {
  AUDIO_EFFECTS,
  AudioEffectDef,
  AUDIO_CATEGORY_ORDER,
  AUDIO_CATEGORY_LABELS,
  AUDIO_EFFECT_REMOVED_KINDS,
  getAudioEffectDef,
  defaultAudioParams,
} from "../data/audio-effects";
import {
  VIDEO_TRANSITIONS,
  VideoTransitionDef,
  TRANSITION_CATEGORY_LABELS,
  TRANSITION_CATEGORY_ORDER,
  getTransitionsByCategory,
  isTransitionDisabled,
} from "../data/video-transitions";
import { setDragData } from "@/components/shared/drag-data";
import { useEngineSelection, useEngineDispatch, useEngineSelector } from "../engine/engine-provider";
import { selectActiveClip, selectClipAtPlayhead } from "../engine/selectors";
import { pickApplyTargetClip } from "../utils/effect-apply-target";
import { updateDetails, applyTransition, removeTransition, updateTransition } from "../engine/commands";
import { engineStore } from "../engine/engine-core";
import type { Clip, Transition } from "../engine/engine-core";
import { selectSelectedTransition } from "../engine/selectors";
import { getTransitionDef } from "../data/video-transitions";
import {
  readBoolParam,
  readNumberParam,
  readStringParam,
} from "../transitions/params";
import { usePresetStore, DEFAULT_PRESETS } from "../store/use-preset-store";

const EDIT_OBJECT = "EDIT_OBJECT";

const dispatch = (key: string, payload: { payload?: unknown; options?: unknown }) => {
  console.log("dispatch", key, payload);
};



type SubTab = "effects" | "transitions" | "audio";

const EffectCard: React.FC<{
  effect: VideoEffectDef;
  onApply: (effect: VideoEffectDef) => void;
  disabled?: boolean;
}> = ({ effect, onApply, disabled = false }) => {
  const handleDragStart = useCallback(
    (e: React.DragEvent) => {
      if (disabled) { e.preventDefault(); return; }
      e.dataTransfer.effectAllowed = "copy";
      const payload = {
        type: "video-effect",
        effectKind: effect.kind,
        effectName: effect.name,
      };
      setDragData(payload);
      e.dataTransfer.setData("text/plain", JSON.stringify(payload));
    },
    [effect, disabled]
  );

  return (
    <div
      data-no-panel-toggle
      draggable={!disabled}
      onDragStart={handleDragStart}
      onDoubleClick={disabled ? undefined : (e: React.MouseEvent) => { e.stopPropagation(); onApply(effect); }}
      title={
        disabled
          ? `${effect.name} — disabled (coming soon)`
          : `${effect.name} — ${effect.description}\n\nDouble-click to apply | Drag to clip`
      }
      className={cn(
        "group flex items-center gap-2 px-2.5 py-1.5 rounded transition-colors select-none",
        disabled
          ? "opacity-40 cursor-not-allowed"
          : "cursor-grab active:cursor-grabbing hover:bg-white/8"
      )}
    >
      <div className={cn("flex-none w-1 h-5 flex flex-col gap-[2px] justify-center", disabled ? "opacity-20" : "opacity-30 group-hover:opacity-60")}>
        {[0, 1, 2].map((i) => (
          <div key={i} className="w-1 h-[2px] rounded-full bg-current" />
        ))}
      </div>

      <span className="text-[11px] font-light tracking-wide text-foreground/75 truncate flex-1 leading-tight">
        {effect.name}
      </span>

      {disabled ? (
        <span className="text-[9px] font-light tracking-wide text-muted-foreground/50 shrink-0 italic">Disabled</span>
      ) : (
        <button
          onClick={(e) => { e.stopPropagation(); onApply(effect); }}
          className="opacity-0 group-hover:opacity-100 transition-opacity text-[9px] font-light tracking-wide text-primary/70 hover:text-primary px-1.5 py-0.5 rounded bg-primary/10 hover:bg-primary/15 shrink-0"
        >
          Apply
        </button>
      )}
    </div>
  );
};

const TransitionCard: React.FC<{
  transition: VideoTransitionDef;
  onApply: (t: VideoTransitionDef) => void;
  disabled?: boolean;
}> = ({ transition, onApply, disabled = false }) => {
  const handleDragStart = useCallback(
    (e: React.DragEvent) => {
      if (disabled) { e.preventDefault(); return; }
      e.dataTransfer.effectAllowed = "copy";
      const payload = {
        type: "transition",
        id: transition.id,
        kind: transition.kind,
        duration: transition.defaultDuration,
        name: transition.name,
      };
      setDragData(payload);
      e.dataTransfer.setData("text/plain", JSON.stringify(payload));
    },
    [transition, disabled]
  );

  return (
    <div
      data-no-panel-toggle
      draggable={!disabled}
      onDragStart={handleDragStart}
      onDoubleClick={disabled ? undefined : (e: React.MouseEvent) => { e.stopPropagation(); onApply(transition); }}
      title={
        disabled
          ? `${transition.name} — disabled (coming soon)`
          : `${transition.name} — ${transition.description}\n\nDouble-click to apply | Drag between clips`
      }
      className={cn(
        "group flex items-center gap-2 px-2.5 py-1.5 rounded transition-colors select-none",
        disabled
          ? "opacity-40 cursor-not-allowed"
          : "cursor-grab active:cursor-grabbing hover:bg-white/8"
      )}
    >
      <div className={cn("flex-none w-1 h-5 flex flex-col gap-[2px] justify-center", disabled ? "opacity-20" : "opacity-30 group-hover:opacity-60")}>
        {[0, 1, 2].map((i) => (
          <div key={i} className="w-1 h-[2px] rounded-full bg-current" />
        ))}
      </div>

      <span className="text-[11px] font-light tracking-wide text-foreground/75 truncate flex-1 leading-tight">
        {transition.name}
      </span>

      {disabled ? (
        <span className="text-[9px] font-light tracking-wide text-muted-foreground/50 shrink-0 italic">Disabled</span>
      ) : (
        <>
          <span className="text-[9px] font-light tabular-nums text-muted-foreground/50 shrink-0 opacity-60 group-hover:opacity-100">
            {transition.defaultDuration}s
          </span>
          <button
            onClick={(e) => { e.stopPropagation(); onApply(transition); }}
            className="opacity-0 group-hover:opacity-100 transition-opacity text-[9px] font-light tracking-wide text-primary/70 hover:text-primary px-1.5 py-0.5 rounded bg-primary/10 hover:bg-primary/15 shrink-0"
          >
            Apply
          </button>
        </>
      )}
    </div>
  );
};

const CategorySection: React.FC<{
  label: string;
  icon?: React.ReactNode;
  count: number;
  defaultOpen?: boolean;
  children: React.ReactNode;
}> = ({ label, count, defaultOpen = false, children }) => {
  const [open, setOpen] = useState(defaultOpen);

  if (count === 0) return null;

  return (
    <div className="border-b border-border/10 last:border-b-0">
      <button
        onClick={() => setOpen(!open)}
        className="flex items-center gap-1.5 w-full px-2.5 py-[7px] hover:bg-white/[0.03] transition-colors text-left group min-w-0 overflow-hidden"
      >
        <span className="shrink-0 text-muted-foreground/50 group-hover:text-foreground/70 transition-colors">
          {open ? <ChevronDown className="w-2.5 h-2.5" /> : <ChevronRight className="w-2.5 h-2.5" />}
        </span>
        <span className="min-w-0 flex-1 truncate text-[10px] font-light tracking-[0.14em] text-muted-foreground/70 group-hover:text-foreground/80 transition-colors uppercase text-left">
          {label}
        </span>
        <span className="shrink-0 ml-auto text-[9px] font-light tracking-wide text-muted-foreground/35 tabular-nums">{count}</span>
      </button>

      {open && <div className="pb-1 pt-0.5">{children}</div>}
    </div>
  );
};

const EffectsSubTab: React.FC<{ search: string }> = ({ search }) => {
  const engineSelection = useEngineSelection();
  const activeClip = useEngineSelector(selectActiveClip);
  const legacyActiveIds = activeClip ? [activeClip.id] : [];
  const activeIds = engineSelection.length > 0 ? engineSelection : legacyActiveIds;
  const allClips = useEngineSelector((p: any) => p.clips || {});
  const engineDispatch = useEngineDispatch();

  const handleApplyEffect = useCallback(
    (effect: VideoEffectDef) => {
      if (isEffectDisabled(effect.kind)) return;
      const clipId = pickApplyTargetClip({
        selectionIds: activeIds,
        allClips,
        interactionClip: activeClip,
        preferredType: "video",
      });
      if (!clipId) return;

      const params: Record<string, number | string | boolean> = {};
      effect.controls.forEach((ctrl) => {
        params[ctrl.key] = ctrl.default;
      });

      // Use engine APPLY_EFFECT command — reads/writes engine state only
      engineDispatch({
        type: "APPLY_EFFECT",
        payload: {
          clipId,
          effect: {
            id: `${effect.kind}_${Date.now()}`,
            kind: effect.kind,
            params,
            enabled: true,
          },
        },
      });
      // Select the real target so the Effect Control Panel shows it immediately.
      engineDispatch({ type: "SET_SELECTION", payload: { clipIds: [clipId] } });
    },
    [activeIds, allClips, activeClip, engineDispatch]
  );

  const filteredByCategory = useMemo(() => {
    const q = search.toLowerCase();
    return EFFECT_CATEGORY_ORDER.map((cat) => {
      const effects = getEffectsByCategory(cat).filter(
        (e) =>
          !q ||
          e.name.toLowerCase().includes(q) ||
          e.description.toLowerCase().includes(q)
      );
      return { cat, effects };
    }).filter(({ effects }) => effects.length > 0);
  }, [search]);

  // Preset hooks
  const { getFavoritePresets, getRecentPresets, allPresets } = usePresetStore();

  // Get unique effect kinds that have presets
  const presetEffectKinds = useMemo(() => {
    const kinds = new Set<string>();
    allPresets.forEach(p => kinds.add(p.effectKind));
    return Array.from(kinds);
  }, [allPresets]);

  const favoritePresets = getFavoritePresets;
  const recentPresets = getRecentPresets;

  const handleApplyPreset = useCallback((preset: typeof DEFAULT_PRESETS[0]) => {
    const clipId = pickApplyTargetClip({
      selectionIds: activeIds,
      allClips,
      interactionClip: activeClip,
      preferredType: "video",
    });
    if (!clipId) return;

    const effectDef = VIDEO_EFFECTS.find((e) => e.kind === preset.effectKind);
    if (!effectDef) return;

    engineDispatch({
      type: "APPLY_EFFECT",
      payload: {
        clipId,
        effect: {
          id: `${preset.effectKind}_${Date.now()}`,
          kind: preset.effectKind,
          params: { ...preset.params },
          enabled: true,
        },
      },
    });
    engineDispatch({ type: "SET_SELECTION", payload: { clipIds: [clipId] } });
  }, [activeIds, allClips, activeClip, engineDispatch]);

  return (
    <div>
      {filteredByCategory.length === 0 ? (
        <div className="flex items-center justify-center h-24 text-xs text-muted-foreground px-4 text-center">
          No effects match "{search}"
        </div>
      ) : (
        <>
      {!activeIds[0] && (
        <div className="mx-2.5 mb-2 mt-1 px-2.5 py-2 rounded bg-gray-500/10 border border-gray-500/20 text-[10px] text-gray-400/80 leading-relaxed">
          Select a clip in the timeline to apply effects
        </div>
      )}

      {/* Quick Presets Section */}
      {activeIds[0] && (favoritePresets.length > 0 || recentPresets.length > 0) && (
        <div className="border-b border-border/20">
          <div className="px-2.5 py-1.5">
            <span className="text-[10px] font-medium text-muted-foreground uppercase tracking-wide">
              Quick Presets
            </span>
          </div>
          
          {/* Favorites Row */}
          {favoritePresets.length > 0 && (
            <div className="flex gap-1 px-2.5 pb-2 overflow-x-auto">
              {favoritePresets.slice(0, 5).map(preset => (
                <button
                  key={preset.id}
                  onClick={() => handleApplyPreset(preset)}
                  className="flex-shrink-0 px-2 py-1 rounded bg-gray-500/10 text-[10px] text-gray-400 hover:bg-gray-500/20 transition-colors"
                >
                  ★ {preset.name}
                </button>
              ))}
            </div>
          )}
          
          {/* Recent Row */}
          {recentPresets.length > 0 && (
            <div className="flex gap-1 px-2.5 pb-2 overflow-x-auto">
              {recentPresets.slice(0, 5).map(preset => (
                <button
                  key={preset.id}
                  onClick={() => handleApplyPreset(preset)}
                  className="flex-shrink-0 px-2 py-1 rounded bg-muted/30 text-[10px] text-muted-foreground hover:bg-muted/50 transition-colors"
                >
                  ⏱ {preset.name}
                </button>
              ))}
            </div>
          )}
        </div>
      )}

      {filteredByCategory.map(({ cat, effects }) => (
        <CategorySection
          key={cat}
          label={EFFECT_CATEGORY_LABELS[cat]}
          count={effects.length}
          defaultOpen={search.length > 0 || ["adjust", "color-correction", "blur-sharpen"].includes(cat)}
        >
          {effects.map((effect) => (
            <EffectCard key={effect.id} effect={effect} onApply={handleApplyEffect} disabled={isEffectDisabled(effect.kind)} />
          ))}
        </CategorySection>
      ))}
      </>
      )}
    </div>
  );
};

const TransitionsSubTab: React.FC<{ search: string }> = ({ search }) => {
  const engineSelection = useEngineSelection();
  const activeClip = useEngineSelector(selectActiveClip);
  const legacyActiveIds = activeClip ? [activeClip.id] : [];
  const activeIds = engineSelection.length > 0 ? engineSelection : legacyActiveIds;
  const engineDispatch = useEngineDispatch();

  const handleApplyTransition = useCallback(
    (transition: VideoTransitionDef) => {
      if (isTransitionDisabled(transition.kind)) return;
      const clipId = activeIds[0];
      if (!clipId) return;

      const state = engineStore.getState();
      const clip = state.clips[clipId] as Clip | undefined;
      if (!clip) return;

      // Find the next clip on the same track
      const allClips = Object.values(state.clips) as Clip[];
      const sameTrack = allClips
        .filter(c => c.trackId === clip.trackId && c.id !== clipId)
        .sort((a, b) => a.display.from - b.display.from);
      const incoming = sameTrack.find(c => c.display.from >= clip.display.to);

      const params: Record<string, number> = {};
      transition.controls.forEach((ctrl) => {
        params[ctrl.key] = typeof ctrl.default === 'number' ? ctrl.default : 0;
      });

      // If there's no next clip, apply as edge transition (fade out)
      const command = applyTransition(
        clipId,
        incoming?.id ?? null,
        transition.kind,
        transition.defaultDuration * 1000,
        params
      );
      // Lock 1: engineDispatch IS the facade — it already routes the SAME
      // command object into the native store in-shell. No second mirror.
      engineDispatch(command);
    },
    [activeIds, engineDispatch]
  );

  const filteredByCategory = useMemo(() => {
    const q = search.toLowerCase();
    return TRANSITION_CATEGORY_ORDER.map((cat) => {
      const transitions = getTransitionsByCategory(cat).filter(
        (t) =>
          !q ||
          t.name.toLowerCase().includes(q) ||
          t.description.toLowerCase().includes(q)
      );
      return { cat, transitions };
    }).filter(({ transitions }) => transitions.length > 0);
  }, [search]);

  return (
    <div>
      {filteredByCategory.length === 0 ? (
        <div className="flex items-center justify-center h-24 text-xs text-muted-foreground px-4 text-center">
          No transitions match "{search}"
        </div>
      ) : (
        <>

      {filteredByCategory.map(({ cat, transitions }) => (
        <CategorySection
          key={cat}
          label={TRANSITION_CATEGORY_LABELS[cat]}
          count={transitions.length}
          defaultOpen={search.length > 0 || cat === "dissolve"}
        >
          {transitions.map((t) => (
            <TransitionCard key={t.id} transition={t} onApply={handleApplyTransition} disabled={isTransitionDisabled(t.kind)} />
          ))}
        </CategorySection>
      ))}
        </>
      )}
    </div>
  );
};

const AudioEffectCard: React.FC<{
  def: AudioEffectDef;
  onApply: (def: AudioEffectDef) => void;
}> = ({ def, onApply }) => {
  const status = def.status;
  const disabled = status === "stub" || status === "analysis";

  const handleDragStart = useCallback(
    (e: React.DragEvent) => {
      if (disabled) { e.preventDefault(); return; }
      e.dataTransfer.effectAllowed = "copy";
      const payload = { type: "audio-effect", kind: def.kind, name: def.name };
      setDragData(payload);
      e.dataTransfer.setData("text/plain", JSON.stringify(payload));
    },
    [def, disabled]
  );

  return (
    <div
      data-no-panel-toggle
      draggable={!disabled}
      onDragStart={handleDragStart}
      onDoubleClick={disabled ? undefined : (e: React.MouseEvent) => { e.stopPropagation(); onApply(def); }}
      title={
        disabled
          ? `${def.name} — ${status === "analysis" ? "analysis only" : "coming soon"}`
          : `${def.name} — ${def.description}\n\nDouble-click to apply | Drag to clip`
      }
      className={cn(
        "group flex items-center gap-2 px-2.5 py-1.5 rounded transition-colors select-none",
        disabled
          ? "opacity-40 cursor-not-allowed"
          : "cursor-grab active:cursor-grabbing hover:bg-white/8"
      )}
    >
      <div className={cn("flex-none w-1 h-5 flex flex-col gap-[2px] justify-center", disabled ? "opacity-20" : "opacity-30 group-hover:opacity-60")}>
        {[0, 1, 2].map((i) => (
          <div key={i} className="w-1 h-[2px] rounded-full bg-current" />
        ))}
      </div>

      <span className="text-[11px] font-light tracking-wide text-foreground/75 truncate flex-1 leading-tight">{def.name}</span>

      {status === "analysis" ? (
        <span className="text-[9px] font-light tracking-wide text-muted-foreground/50 shrink-0 italic">Analysis</span>
      ) : status === "stub" ? (
        <span className="text-[9px] font-light tracking-wide text-muted-foreground/50 shrink-0 italic">Soon</span>
      ) : status === "preview" ? (
        <span className="text-[9px] font-light tracking-wide text-amber-400/70 shrink-0">Preview</span>
      ) : null}

      {disabled ? null : (
        <button
          onClick={(e) => { e.stopPropagation(); onApply(def); }}
          className="opacity-0 group-hover:opacity-100 transition-opacity text-[9px] font-light tracking-wide text-primary/70 hover:text-primary px-1.5 py-0.5 rounded bg-primary/10 hover:bg-primary/15 shrink-0"
        >
          Apply
        </button>
      )}
    </div>
  );
};

const AudioSubTab: React.FC<{ search: string }> = ({ search }) => {
  const engineSelection = useEngineSelection();
  const activeClip = useEngineSelector(selectActiveClip);
  const playheadClip = useEngineSelector(selectClipAtPlayhead);
  const legacyActiveIds = activeClip ? [activeClip.id] : [];
  const activeIds = engineSelection.length > 0 ? engineSelection : legacyActiveIds;
  const allClips = useEngineSelector((p: any) => p.clips || {});
  const engineDispatch = useEngineDispatch();

  // Route audio effects to audio clips: preferred-type in selection, then the
  // clip under the playhead, then the selected clip. This fixes the bug where a
  // linked [video, audio] selection sent audio effects to the video clip.
  const applyClipId = pickApplyTargetClip({
    selectionIds: activeIds,
    allClips,
    interactionClip: playheadClip ?? activeClip,
    preferredType: "audio",
  });

  const handleApplyEffect = useCallback(
    (def: AudioEffectDef) => {
      if (def.status === "stub" || def.status === "analysis") return;
      const clipId = applyClipId;
      if (!clipId) return;
      const effectId = `${def.kind}_${Date.now()}`;
      const targetClip = allClips[clipId];
      console.log("[AUDIO EFFECT APPLY]", {
        selection: activeIds,
        targetClipId: targetClip?.id,
        targetType: targetClip?.type,
        effectId,
      });
      engineDispatch({
        type: "APPLY_EFFECT",
        payload: {
          clipId,
          effect: {
            id: effectId,
            kind: def.kind,
            params: defaultAudioParams(def),
            enabled: true,
          },
        },
      });
      // Select the real target so the Effect Control Panel shows it immediately.
      engineDispatch({ type: "SET_SELECTION", payload: { clipIds: [clipId] } });
    },
    [applyClipId, allClips, activeIds, engineDispatch]
  );

  const filteredByCategory = useMemo(() => {
    const q = search.toLowerCase();
    return AUDIO_CATEGORY_ORDER.map((cat) => {
      const effects = AUDIO_EFFECTS.filter(
        (e) =>
          e.category === cat &&
          !AUDIO_EFFECT_REMOVED_KINDS.has(e.kind) &&
          (!q || e.name.toLowerCase().includes(q) || e.description.toLowerCase().includes(q))
      );
      return { cat, effects };
    }).filter(({ effects }) => effects.length > 0);
  }, [search]);

  return (
    <div>
      {filteredByCategory.length === 0 ? (
        <div className="flex items-center justify-center h-24 text-xs text-muted-foreground px-4 text-center">
          No audio effects match "{search}"
        </div>
      ) : (
        filteredByCategory.map(({ cat, effects }) => (
          <CategorySection
            key={cat}
            label={AUDIO_CATEGORY_LABELS[cat]}
            count={effects.length}
            defaultOpen={search.length > 0 || ["volume", "eq", "dynamics"].includes(cat)}
          >
            {effects.map((def) => (
              <AudioEffectCard key={def.kind} def={def} onApply={handleApplyEffect} />
            ))}
          </CategorySection>
        ))
      )}
    </div>
  );
};

/** Edit panel shown when a transition is selected on the timeline */
const TransitionEditPanel: React.FC<{ transition: Transition }> = ({ transition }) => {
  const engineDispatch = useEngineDispatch();
  const def = getTransitionDef(transition.kind);

  // Lock 1: engineDispatch IS the facade — one builder, one object, one branch.
  const dispatch = (command: ReturnType<typeof updateTransition> | ReturnType<typeof removeTransition>) => {
    engineDispatch(command);
  };

  return (
    <div className="p-2.5 space-y-3 text-[11px]">
      <div className="flex items-center justify-between">
        <div className="font-medium truncate">{def?.name ?? transition.kind}</div>
        <button
          onClick={() => dispatch(removeTransition(transition.id))}
          className="text-[10px] text-red-400 hover:text-red-300 px-2 py-0.5 rounded hover:bg-red-500/10"
        >
          Remove
        </button>
      </div>

      {transition.handles?.warning && (
        <div className="text-[10px] text-gray-400 bg-gray-500/10 border border-gray-500/20 rounded px-2 py-1.5">
          Clips don't have enough unused media for the full transition duration
        </div>
      )}

      {/* Duration */}
      <label className="flex flex-col gap-1">
        <span className="text-muted-foreground text-[10px]">Duration</span>
        <div className="flex items-center gap-2">
          <input
            type="range"
            min={100}
            max={5000}
            step={50}
            value={transition.durationMs}
            onChange={(e) => dispatch(updateTransition(transition.id, { durationMs: Number(e.target.value) }))}
            className="flex-1 accent-primary h-1"
          />
          <span className="text-[10px] tabular-nums w-12 text-right">{transition.durationMs}ms</span>
        </div>
      </label>

      {/* Alignment */}
      <div className="flex flex-col gap-1">
        <span className="text-muted-foreground text-[10px]">Alignment</span>
        <div className="flex rounded overflow-hidden border border-border/40">
          {(["center", "start", "end"] as const).map((align) => (
            <button
              key={align}
              onClick={() => dispatch(updateTransition(transition.id, { alignment: align }))}
              className={`flex-1 py-1 text-[10px] capitalize transition-colors ${
                transition.alignment === align
                  ? "bg-primary text-primary-foreground"
                  : "bg-transparent hover:bg-muted/50"
              }`}
            >
              {align === "start" ? "Start at Cut" : align === "end" ? "End at Cut" : "Center"}
            </button>
          ))}
        </div>
      </div>

      {/* Easing */}
      <label className="flex flex-col gap-1">
        <span className="text-muted-foreground text-[10px]">Easing</span>
        <select
          value={transition.easing}
          onChange={(e) => dispatch(updateTransition(transition.id, { easing: e.target.value as Transition["easing"] }))}
          className="h-6 text-[10px] bg-transparent border border-border/40 rounded px-1.5"
        >
          <option value="linear">Linear</option>
          <option value="ease-in">Ease In</option>
          <option value="ease-out">Ease Out</option>
          <option value="ease-in-out">Ease In Out</option>
          <option value="ease-in-out-cubic">Ease In Out Cubic</option>
        </select>
      </label>

      {/* Reverse */}
      <label className="flex items-center gap-2 cursor-pointer">
        <input
          type="checkbox"
          checked={transition.reverse}
          onChange={(e) => dispatch(updateTransition(transition.id, { reverse: e.target.checked }))}
          className="accent-primary"
        />
        <span className="text-muted-foreground text-[10px]">Reverse</span>
      </label>

      {/* Per-transition controls */}
      {def && def.controls.length > 0 && (
        <div className="pt-1 border-t border-border/30 space-y-2">
          <span className="text-[10px] text-muted-foreground font-medium">Controls</span>
          {def.controls.map((ctrl) => (
            <label key={ctrl.key} className="flex flex-col gap-1">
              <span className="text-muted-foreground text-[10px]">{ctrl.label}</span>
              {ctrl.type === "range" && (
                <div className="flex items-center gap-2">
                  <input
                    type="range"
                    min={ctrl.min ?? 0}
                    max={ctrl.max ?? 1}
                    step={ctrl.step ?? 0.01}
                    value={readNumberParam(transition.params, ctrl)}
                    onChange={(e) => dispatch(updateTransition(transition.id, { params: { ...transition.params, [ctrl.key]: Number(e.target.value) } }))}
                    className="flex-1 accent-primary h-1"
                  />
                  <span className="text-[10px] tabular-nums w-10 text-right">
                    {readNumberParam(transition.params, ctrl).toFixed(2)}
                  </span>
                </div>
              )}
              {ctrl.type === "select" && ctrl.options && (() => {
                // Selects store the option VALUE; the shader uniform is its
                // index (see transitions/params.ts encodeTransitionParams).
                const currentValue = readStringParam(transition.params, ctrl);
                const currentIdx = ctrl.options.findIndex((o) => o.value === currentValue);
                return (
                  <select
                    value={String(currentIdx >= 0 ? currentIdx : 0)}
                    onChange={(e) => {
                      const opt = ctrl.options?.[Number(e.target.value)];
                      if (opt) dispatch(updateTransition(transition.id, { params: { ...transition.params, [ctrl.key]: opt.value } }));
                    }}
                    className="h-6 text-[10px] bg-transparent border border-border/40 rounded px-1.5"
                  >
                    {ctrl.options.map((opt, idx) => (
                      <option key={idx} value={String(idx)}>{opt.label}</option>
                    ))}
                  </select>
                );
              })()}
              {ctrl.type === "color" && (
                <input
                  type="color"
                  value={readStringParam(transition.params, ctrl) || "#000000"}
                  onChange={(e) => dispatch(updateTransition(transition.id, { params: { ...transition.params, [ctrl.key]: e.target.value } }))}
                  className="w-6 h-6 rounded cursor-pointer border border-border/40"
                />
              )}
              {ctrl.type === "toggle" && (
                <button
                  onClick={() => dispatch(updateTransition(transition.id, { params: { ...transition.params, [ctrl.key]: !readBoolParam(transition.params, ctrl) } }))}
                  className={`w-9 h-4 rounded-full transition-colors ${
                    readBoolParam(transition.params, ctrl) ? "bg-primary" : "bg-muted"
                  }`}
                >
                  <div className={`w-3 h-3 rounded-full bg-white transition-transform mx-0.5 ${
                    readBoolParam(transition.params, ctrl) ? "translate-x-4" : ""
                  }`} />
                </button>
              )}
            </label>
          ))}
        </div>
      )}
    </div>
  );
};

const EffectsTab: React.FC = () => {
  const [subTab, setSubTab] = useState<SubTab>("effects");
  const [search, setSearch] = useState("");
  const selectedTransition = useEngineSelector(selectSelectedTransition);

  const effectCount = VIDEO_EFFECTS.length;
  const transitionCount = VIDEO_TRANSITIONS.length;
  // Library pruning: the badge counts what the menu actually offers.
  const audioCount = AUDIO_EFFECTS.filter(
    (e) =>
      (e.status === "production" || e.status === "preview") &&
      !AUDIO_EFFECT_REMOVED_KINDS.has(e.kind)
  ).length;

  const tabBtn = (key: SubTab, icon: React.ReactNode, label: string, count: number) => (
    <button
      onClick={() => { setSubTab(key); setSearch(""); }}
      className={cn(
        "flex-1 min-w-0 flex items-center justify-center gap-1 py-1.5 text-[10px] font-light tracking-[0.12em] uppercase transition-colors border-b overflow-hidden",
        subTab === key
          ? "text-foreground border-primary/60"
          : "text-muted-foreground/60 border-transparent hover:text-foreground/60"
      )}
    >
      <span className="shrink-0 flex items-center">{icon}</span>
      <span className="min-w-0 truncate">{label}</span>
      <span className="shrink-0 text-[9px] font-light opacity-40 tabular-nums normal-case tracking-wide">{count}</span>
    </button>
  );

  // If a transition is selected on the timeline, show its edit panel
  if (selectedTransition) {
    return (
      <div className="flex flex-col h-full overflow-hidden">
        <div className="px-2 py-1.5 border-b border-border/30 shrink-0 flex items-center gap-1.5">
          <TAB_GLYPHS.transitions size={14} className="text-violet-400" />
          <span className="text-[11px] font-medium">Transition</span>
        </div>
        <div className="flex-1 overflow-y-auto no-scrollbar">
          <TransitionEditPanel transition={selectedTransition} />
        </div>
      </div>
    );
  }

  return (
    <div className="flex flex-col h-full overflow-hidden">
      <div className="flex border-b border-border/40 shrink-0">
        {tabBtn("effects", <TAB_GLYPHS.effects size={18} />, "Effects", effectCount)}
        {tabBtn("transitions", <TAB_GLYPHS.transitions size={18} />, "Transitions", transitionCount)}
        {tabBtn("audio", <TAB_GLYPHS.audio size={18} />, "Audio", audioCount)}
      </div>

      <div className="px-2 py-1.5 border-b border-border/30 shrink-0 min-w-0">
        <div className="relative min-w-0">
          <Search className="absolute left-2 top-1/2 -translate-y-1/2 w-3 h-3 text-muted-foreground pointer-events-none shrink-0" />
          <Input
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder={
              subTab === "effects" ? "Search effects…"
                : subTab === "transitions" ? "Search transitions…"
                : "Search audio effects…"
            }
            className="h-6 pl-6 text-xs bg-transparent border-border/40 min-w-0"
          />
        </div>
      </div>

      <div className="flex-1 overflow-y-auto no-scrollbar">
        {subTab === "effects" ? (
          <EffectsSubTab search={search} />
        ) : subTab === "transitions" ? (
          <TransitionsSubTab search={search} />
        ) : (
          <AudioSubTab search={search} />
        )}
      </div>

      <div className="shrink-0 px-3 py-1.5 border-t border-border/30 text-[10px] text-muted-foreground/50 text-center">
        Double-click to apply · Drag to clip or between clips
      </div>
    </div>
  );
};

export default EffectsTab;