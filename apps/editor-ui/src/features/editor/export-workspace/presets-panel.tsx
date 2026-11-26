/**
 * export-workspace/presets-panel.tsx — built-in and saved configuration presets.
 *
 * Every row calls `choosePreset`, which writes a real canonical config. A row
 * whose encoders are missing is disabled with the reason from capabilities.
 */

"use client";

import { useState } from "react";
import {
  Archive,
  ChevronRight,
  Clapperboard,
  Instagram,
  Layers3,
  MonitorPlay,
  Music2,
  Plus,
  RadioTower,
  SlidersHorizontal,
  Youtube,
  type LucideIcon,
} from "lucide-react";
import { EXPORT_PRESETS } from "../render/export/export-presets";
import type { WorkspaceController } from "./use-export-workspace";

const ICONS: Record<string, LucideIcon> = {
  custom: SlidersHorizontal,
  youtube: Youtube,
  instagram: Instagram,
  tiktok: Music2,
  vimeo: Clapperboard,
  broadcast: RadioTower,
  archive: Archive,
};

export function PresetsPanel({ controller }: { controller: WorkspaceController }) {
  const [savedOpen, setSavedOpen] = useState(false);
  return (
    <aside className="flex h-full min-w-0 shrink-0 basis-[20%] flex-col border-r border-[#2A2A32] bg-[#101014]">
      <div className="flex-1 overflow-y-auto px-6 pt-7">
        <h2 className="text-[25px] font-semibold leading-tight tracking-[-0.03em] text-[#F2F1F6]">
          Export
        </h2>
        <p className="mt-1 text-[14px] text-[#A5A3AE]">
          Render your timeline to a media file.
        </p>

        <div className="mt-7 flex flex-col gap-2">
          {EXPORT_PRESETS.map((preset) => {
            const availability = preset.availability(controller.capabilities);
            const active = controller.activePreset === preset.id;
            const Icon = ICONS[preset.id] ?? Layers3;
            return (
              <button
                key={preset.id}
                type="button"
                title={availability.reason ?? preset.description}
                disabled={!availability.available}
                aria-pressed={active}
                className={`relative flex h-[44px] items-center gap-3 rounded-[4px] px-3 text-left text-[13px] transition-colors disabled:cursor-not-allowed disabled:opacity-40 ${
                  active
                    ? "bg-[#292932] text-[#F4F3F8]"
                    : "text-[#C9C8D2] hover:bg-[#1D1D24]"
                }`}
                onClick={() => controller.choosePreset(preset.id)}
              >
                {active ? (
                  <span className="absolute left-0 top-2 h-[calc(100%-16px)] w-[2px] rounded-full bg-[#A78BFA]" />
                ) : null}
                <Icon className="h-4 w-4 shrink-0 text-[#A5A3AE]" />
                <span className="truncate">{preset.label}</span>
              </button>
            );
          })}
        </div>

        <div className="mt-6 border-t border-[#303039] pt-3">
          <button
            type="button"
            aria-expanded={savedOpen}
            className="flex h-11 w-full items-center gap-3 rounded-[4px] px-3 text-[13px] text-[#C9C8D2] hover:bg-[#1D1D24]"
            onClick={() => setSavedOpen(!savedOpen)}
          >
            <Layers3 className="h-4 w-4 shrink-0 text-[#A5A3AE]" />
            <span className="flex-1 text-left">Saved Presets</span>
            <ChevronRight
              className={`h-4 w-4 text-[#A5A3AE] transition-transform ${savedOpen ? "rotate-90" : ""}`}
            />
          </button>
          {savedOpen ? (
            <div className="mb-2 flex flex-col gap-1">
              {controller.savedPresets.length === 0 ? (
                <p className="px-3 py-2 text-[11px] text-[#77757F]">
                  No saved presets yet.
                </p>
              ) : (
                controller.savedPresets.map((saved, index) => (
                  <button
                    key={`${saved.name}-${index}`}
                    type="button"
                    title={`Apply ${saved.name}`}
                    className="flex h-9 items-center rounded-[4px] px-3 pl-10 text-left text-[12px] text-[#C9C8D2] hover:bg-[#1D1D24]"
                    onClick={() => controller.chooseSavedPreset(index)}
                  >
                    <span className="truncate">{saved.name}</span>
                  </button>
                ))
              )}
            </div>
          ) : null}
        </div>
      </div>

      <div className="border-t border-[#2A2A32] p-6 pt-4">
        <button
          type="button"
          className="flex h-10 w-full items-center justify-center gap-2 rounded-[4px] border border-[#3A3A44] bg-[#1A1A20] text-[12px] font-medium text-[#DAD9E1] hover:bg-[#24242C]"
          onClick={controller.savePreset}
        >
          <Plus className="h-4 w-4" />
          New Preset
        </button>
      </div>
    </aside>
  );
}
