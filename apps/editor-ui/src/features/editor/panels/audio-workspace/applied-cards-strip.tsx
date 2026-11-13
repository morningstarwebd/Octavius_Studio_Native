"use client";

import React, { useCallback, useMemo } from "react";
import { cn } from "@/lib/utils";
import { useEngineDispatch, useEngineSelector } from "../../engine/engine-provider";
import { selectActiveClip, selectSelection, selectAllClips } from "../../engine/selectors";
import {
  AUDIO_CATEGORY_LABELS,
  getAudioEffectDef,
  type AudioEffectDef,
} from "../../data/audio-effects";
import { getAudioPresets } from "../../data/audio-presets";
import type { AppliedEffect } from "../../data/video-effects";
import { removeEffect, toggleEffect, updateEffectParams } from "../../engine/commands";
import { syncAudioEffectParam } from "../../bridge/audio-param-sync";
import { AudioFxCard } from "../components/audio-fx/AudioFxCard";
import { useEffectParamKeyframes } from "../components/effect-keyframe-control";
import { Sliders } from "lucide-react";
import type { EffectCategoryFilter } from "./category-nav";

interface AppliedCardsStripProps {
  activeCategory: EffectCategoryFilter;
}

export function AppliedCardsStrip({ activeCategory }: AppliedCardsStripProps) {
  const dispatch = useEngineDispatch();
  const rawActiveClip = useEngineSelector(selectActiveClip);
  const selection = useEngineSelector(selectSelection);
  const allClips = useEngineSelector(selectAllClips);

  // Common clip context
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

  // Real applied effects from active clip (audio kinds only)
  const appliedEffects: AppliedEffect[] = useMemo(() => {
    if (!clip) return [];
    return (clip.appliedEffects ?? clip.details?.appliedEffects ?? []) as AppliedEffect[];
  }, [clip]);

  const audioEffects = useMemo(() => {
    return appliedEffects
      .map((eff) => ({
        effect: eff,
        def: getAudioEffectDef(eff.kind),
      }))
      .filter((item): item is { effect: AppliedEffect; def: AudioEffectDef } => !!item.def);
  }, [appliedEffects]);

  // Category filter maps to the real registry taxonomy. "All" renders
  // everything applied. An empty filter never fabricates a card.
  const displayCards = useMemo(() => {
    if (activeCategory === "All") return audioEffects;
    return audioEffects.filter((item) => item.def.category === activeCategory);
  }, [audioEffects, activeCategory]);

  // Handlers for modifying effects
  const handleToggleMute = useCallback(
    (eff: AppliedEffect) => {
      if (!clipId) return;
      dispatch(toggleEffect(clipId, eff.id, eff.enabled === false));
    },
    [clipId, dispatch]
  );

  const handleParamChange = useCallback(
    (eff: AppliedEffect, _def: AudioEffectDef, key: string, value: number | string | boolean) => {
      if (!clipId) return;
      const params = { ...(eff.params ?? {}), [key]: value };
      dispatch(updateEffectParams(clipId, eff.id, params));
      if (typeof value === "number") {
        syncAudioEffectParam(clipId, eff.id, key, value);
      }
    },
    [clipId, dispatch]
  );

  const handleApplyPreset = useCallback(
    (eff: AppliedEffect, _def: AudioEffectDef, presetParams: Record<string, unknown>) => {
      if (!clipId) return;
      const params = { ...(eff.params ?? {}), ...presetParams };
      dispatch(updateEffectParams(clipId, eff.id, params));
      for (const [k, v] of Object.entries(presetParams)) {
        if (typeof v === "number") {
          syncAudioEffectParam(clipId, eff.id, k, v);
        }
      }
    },
    [clipId, dispatch]
  );

  const handleReset = useCallback(
    (eff: AppliedEffect, def: AudioEffectDef) => {
      if (!clipId) return;
      const defaultParams: Record<string, unknown> = {};
      for (const ctrl of def.controls) {
        defaultParams[ctrl.key] = ctrl.default;
      }
      dispatch(updateEffectParams(clipId, eff.id, defaultParams));
      for (const [k, v] of Object.entries(defaultParams)) {
        if (typeof v === "number") {
          syncAudioEffectParam(clipId, eff.id, k, v);
        }
      }
    },
    [clipId, dispatch]
  );

  const handleRemove = useCallback(
    (effId: string) => {
      if (!clipId) return;
      dispatch(removeEffect(clipId, effId));
    },
    [clipId, dispatch]
  );

  if (!clip) {
    return (
      <div className="flex-1 flex items-center justify-center p-4 bg-[#101217] text-center border-b border-border/30">
        <div className="max-w-xs text-muted-foreground text-[11px] flex flex-col items-center gap-1.5">
          <Sliders className="w-6 h-6 text-[#9B73FF]/50" />
          <p className="font-medium text-foreground">No Audio Clip Selected</p>
          <p className="text-[10px]">
            Select an audio clip in the timeline to edit its effect rack.
          </p>
        </div>
      </div>
    );
  }

  if (audioEffects.length === 0) {
    return (
      <div className="flex-1 flex flex-col items-center justify-center gap-1.5 p-4 bg-[#0A0C10] border-b border-border/30 text-center">
        <Sliders className="w-6 h-6 text-[#9B73FF]/40" />
        <p className="text-[11px] font-medium text-foreground">No Effects Applied</p>
        <p className="text-[10px] text-muted-foreground max-w-[280px]">
          Add effects from the Library tab on the right, or use the Audio Tools below. Each applied effect gets its own card here.
        </p>
      </div>
    );
  }

  const emptyForCategory = displayCards.length === 0;

  return (
    <div className="flex-1 min-h-[220px] border-b border-border/40 bg-[#0A0C10] p-2 overflow-y-auto overflow-x-hidden select-none flex flex-wrap content-start items-start gap-2.5">
      {emptyForCategory ? (
        <div className="w-full h-full flex items-center justify-center text-center p-4">
          <p className="text-[11px] text-muted-foreground max-w-[320px]">
            No applied {AUDIO_CATEGORY_LABELS[activeCategory as keyof typeof AUDIO_CATEGORY_LABELS] ?? activeCategory} effect{activeCategory === "All" ? "s" : ""} on this clip.
          </p>
        </div>
      ) : (
        displayCards.map(({ effect, def }) => {
          const isMuted = !effect.enabled || Boolean(effect.params?.__muted);
          const quarantined = effect.params?.__quarantine === "unsupported-kind";

          return (
            <div
              key={effect.id}
              className={cn(
                "h-[340px] w-[350px] min-w-[320px] max-w-[420px] flex-none rounded-lg border bg-[#121419] overflow-hidden flex flex-col shadow-sm transition-opacity",
                isMuted ? "border-white/5 opacity-60" : "border-white/10"
              )}
            >
              {quarantined && (
                <div className="px-2 py-1 text-[9px] uppercase tracking-wider text-amber-400/90 bg-amber-400/10 border-b border-amber-400/20 font-semibold">
                  Quarantined — unsupported kind (recover in export-safe state)
                </div>
              )}
              <CardInner
                clipId={clip.id}
                effect={effect}
                def={def}
                isMuted={isMuted}
                onToggleMute={() => handleToggleMute(effect)}
                onReset={() => handleReset(effect, def)}
                onParamChange={(key, val) => handleParamChange(effect, def, key, val)}
                onApplyPreset={(presetId) => {
                  const presets = getAudioPresets(def.kind);
                  const preset = presets.find((p) => p.id === presetId);
                  if (preset?.params) handleApplyPreset(effect, def, preset.params);
                }}
                onRemove={() => handleRemove(effect.id)}
              />
            </div>
          );
        })
      )}
    </div>
  );
}

function CardInner({
  clipId,
  effect,
  def,
  isMuted,
  onToggleMute,
  onReset,
  onParamChange,
  onApplyPreset,
  onRemove,
}: {
  clipId: string;
  effect: AppliedEffect;
  def: AudioEffectDef;
  isMuted: boolean;
  onToggleMute: () => void;
  onReset: () => void;
  onParamChange: (key: string, val: number | string | boolean) => void;
  onApplyPreset: (presetId: string) => void;
  onRemove: () => void;
}) {
  const kf = useEffectParamKeyframes(clipId, effect);

  return (
    <div className="flex-1 min-h-0 flex flex-col overflow-y-auto overflow-x-hidden custom-scrollbar py-1">
      <AudioFxCard
        effect={effect}
        def={def}
        clipId={clipId}
        isMuted={isMuted}
        bypassAll={false}
        kf={kf}
        onToggleMute={onToggleMute}
        onReset={onReset}
        onParamChange={onParamChange}
        onApplyPreset={onApplyPreset}
        onClearPreset={() => onParamChange("__preset", "")}
        onRemove={onRemove}
      />
    </div>
  );
}
