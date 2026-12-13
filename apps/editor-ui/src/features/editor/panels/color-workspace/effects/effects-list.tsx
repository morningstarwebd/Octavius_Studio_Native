"use client";

import React, { useState } from "react";
import { Eye, EyeOff, Trash2, RotateCcw, Search, Sparkles } from "@/components/shared/premium-lucide";
import { cn } from "@/lib/utils";
import { useEngineSelector } from "../../../engine/engine-provider";
import { selectActiveClip, selectSelection } from "../../../engine/selectors";
import { dispatchEditorCommand, dispatchEditorCommands } from "../../../bridge/dispatch-facade";
import { toggleEffect, removeEffect, updateEffectParams } from "../../../engine/commands";
import { createLumetriColorParams } from "../../../engine/lumetri-types";
import { getEffectDef } from "@/features/editor/data/video-effects";
import type { Clip, AppliedEffect } from "../../../engine/engine-core";

export function EffectsList() {
  const [query, setQuery] = useState("");
  const clip = useEngineSelector(selectActiveClip);
  const selection = useEngineSelector(selectSelection);
  const allClips = useEngineSelector((s: unknown) => {
    const ss = s as { clips?: Record<string, Clip> };
    return ss.clips ?? {};
  });
  const activeClip: Clip | null =
    clip ?? (selection.length > 0 ? allClips[selection[0]] ?? null : null);

  const appliedEffects: AppliedEffect[] = activeClip?.appliedEffects ?? [];

  const handleToggle = (effectId: string, currentEnabled: boolean) => {
    if (!activeClip) return;
    void dispatchEditorCommand(toggleEffect(activeClip.id, effectId, !currentEnabled));
  };

  const handleRemove = (effectId: string) => {
    if (!activeClip) return;
    void dispatchEditorCommand(removeEffect(activeClip.id, effectId));
  };

  const handleClearAll = () => {
    if (!activeClip || appliedEffects.length === 0) return;
    const commands = appliedEffects.map((e) => removeEffect(activeClip.id, e.id));
    void dispatchEditorCommands(commands);
  };

  const handleNeutralize = () => {
    if (!activeClip) return;
    const commands = [];
    for (const eff of appliedEffects) {
      if (eff.kind === "ocx-color-grade" || eff.kind === "cc-lumetri") {
        commands.push(
          updateEffectParams(
            activeClip.id,
            eff.id,
            createLumetriColorParams() as unknown as Record<string, unknown>
          )
        );
      } else {
        commands.push(toggleEffect(activeClip.id, eff.id, false));
      }
    }
    if (commands.length > 0) {
      void dispatchEditorCommands(commands);
    }
  };

  const filtered = appliedEffects.filter((e) => {
    const def = getEffectDef(e.kind);
    const name = def?.name ?? e.kind;
    return name.toLowerCase().includes(query.toLowerCase());
  });

  return (
    <div className="flex-1 flex flex-col min-h-0 bg-[#101115]">
      {/* Search and Quick Reset Bar */}
      <div className="p-1.5 border-b border-[#23252b] bg-[#101116] flex flex-col gap-1">
        <div className="flex items-center px-2 py-1 rounded bg-[#171821] border border-[#2b2e3a] gap-1.5">
          <Search className="w-3 h-3 text-zinc-400" />
          <input
            type="text"
            placeholder="Search active effects..."
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            className="flex-1 bg-transparent text-[9px] text-zinc-200 placeholder:text-zinc-500 outline-none"
          />
        </div>

        {/* Action strip: Neutralize Grade & Clear Filters */}
        <div className="flex items-center justify-between text-[8px] px-0.5">
          <button
            onClick={handleNeutralize}
            className="flex items-center gap-1 px-1.5 py-0.5 rounded bg-[#1f2230] hover:bg-purple-900/40 text-purple-300 transition-colors"
            title="Neutralize all color tints and reset to pure normal colors"
          >
            <RotateCcw className="w-2.5 h-2.5" />
            <span>Reset Grade (Fix Red)</span>
          </button>

          {appliedEffects.length > 0 && (
            <button
              onClick={handleClearAll}
              className="flex items-center gap-1 px-1.5 py-0.5 rounded hover:bg-rose-950/60 text-zinc-400 hover:text-rose-300 transition-colors"
              title="Remove all effects from this clip"
            >
              <Trash2 className="w-2.5 h-2.5" />
              <span>Clear All ({appliedEffects.length})</span>
            </button>
          )}
        </div>
      </div>

      {/* Applied Effects List */}
      <div className="flex-1 overflow-y-auto no-scrollbar p-1.5 flex flex-col gap-1">
        {appliedEffects.length === 0 ? (
          <div className="flex-1 flex flex-col items-center justify-center p-3 text-center text-zinc-500 gap-1.5">
            <Sparkles className="w-5 h-5 text-zinc-600" />
            <span className="text-[9px]">No filters applied to this clip</span>
            <span className="text-[7.5px] text-zinc-600">Video is displaying with pure native neutral colors</span>
          </div>
        ) : (
          filtered.map((effect) => {
            const def = getEffectDef(effect.kind);
            const name = def?.name ?? effect.kind;
            const isEnabled = effect.enabled ?? true;

            return (
              <div
                key={effect.id}
                className={cn(
                  "flex items-center justify-between px-2 py-1 rounded border transition-colors",
                  isEnabled
                    ? "bg-[#14161f] border-[#252836] text-zinc-200"
                    : "bg-[#0e0f14] border-[#1d1e26] text-zinc-500 opacity-60"
                )}
              >
                <div className="flex items-center gap-1.5 min-w-0">
                  <span
                    className={cn(
                      "px-1 py-0.2 rounded text-[7.5px] font-bold tracking-wider flex-shrink-0 text-white",
                      isEnabled ? "bg-[#9333ea]" : "bg-zinc-700"
                    )}
                  >
                    FX
                  </span>
                  <span className="text-[9px] font-medium truncate" title={name}>
                    {name}
                  </span>
                </div>

                <div className="flex items-center gap-1 flex-shrink-0 text-zinc-400">
                  <button
                    onClick={() => handleToggle(effect.id, isEnabled)}
                    className="hover:text-zinc-100 transition-colors p-0.5"
                    title={isEnabled ? "Disable Filter" : "Enable Filter"}
                  >
                    {isEnabled ? (
                      <Eye className="w-3 h-3 text-zinc-300" />
                    ) : (
                      <EyeOff className="w-3 h-3 text-zinc-600" />
                    )}
                  </button>

                  <button
                    onClick={() => handleRemove(effect.id)}
                    className="hover:text-rose-400 transition-colors p-0.5"
                    title="Remove Filter"
                  >
                    <Trash2 className="w-3 h-3 text-zinc-500 hover:text-rose-400" />
                  </button>
                </div>
              </div>
            );
          })
        )}
      </div>
    </div>
  );
}
