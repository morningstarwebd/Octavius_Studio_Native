"use client";

import { useState } from "react";
import { createPortal } from "react-dom";
import { Layers, X } from "lucide-react";
import { Checkbox } from "@/components/ui/checkbox";
import { cn } from "@/lib/utils";
import type { Track } from "../engine/engine-core";

interface AddTracksModalProps {
  onClose: () => void;
  onAddTracks: (config: TrackConfig) => void;
  tracks: Track[];
}

export interface TrackConfig {
  video: { enabled: boolean; amount: number; placement: string };
  audio: { enabled: boolean; amount: number; placement: string; trackType: string };
  submix: { enabled: boolean; amount: number; placement: string; trackType: string };
  text: { enabled: boolean; amount: number; placement: string };
  subtitle: { enabled: boolean; amount: number; placement: string };
}

// Generate placement options based on existing tracks
function generatePlacementOptions(tracks: Track[], trackType: "video" | "audio" | "text" | "subtitle"): string[] {
  const filteredTracks = tracks.filter(t => {
    if (trackType === "video") return t.group === "video";
    if (trackType === "audio") return t.group === "audio";
    if (trackType === "text") return t.group === "text";
    if (trackType === "subtitle") return t.group === "subtitle";
    return false;
  });

  const options: string[] = ["At End"];

  for (const track of filteredTracks) {
    options.push(`After ${track.name}`);
  }

  return options;
}

// Get track type options
const AUDIO_TYPES = ["Stereo", "5.1", "Adaptive", "Mono"];

const inputCls =
  "h-[28px] rounded-[5px] border border-[#272B31] bg-[#202329] px-2.5 text-[12px] text-[#E6E8ED] shadow-[inset_0_1px_3px_rgba(0,0,0,0.45)] outline-none focus:border-[#7771A8] focus:ring-1 focus:ring-[#7771A8]/35";
const fieldLabelCls = "w-16 shrink-0 text-[12px] text-[#A1A6B0]";

interface SectionDef {
  key: keyof TrackConfig;
  label: string;
  placementOptions: string[];
  showHint: boolean;
  showType: boolean;
}

interface SectionValues {
  checked: boolean;
  amount: number;
  placement: string;
  trackType?: string;
}

function TrackSection({
  def,
  values,
  onToggle,
  onAmount,
  onPlacement,
  onType,
}: {
  def: SectionDef;
  values: SectionValues;
  onToggle: (enabled: boolean) => void;
  onAmount: (amount: number) => void;
  onPlacement: (placement: string) => void;
  onType: (trackType: string) => void;
}) {
  const { checked, amount, placement, trackType } = values;
  return (
    <div
      className={cn(
        "rounded-[6px] border bg-[#1C1F24] px-3 py-3 transition-colors",
        checked ? "border-[#51466F]" : "border-[#272B31] hover:border-[#30343B]",
      )}
    >
      <div className="flex items-center gap-3.5">
        <Checkbox
          checked={checked}
          onCheckedChange={(value) => onToggle(value === true)}
          className="h-5 w-5 rounded-[6px] border-[#30343B] bg-[#202329] shadow-[inset_0_1px_3px_rgba(0,0,0,0.5)] focus-visible:ring-[#8B78D6]/50 data-[state=checked]:border-[#8B78D6] data-[state=checked]:bg-[#8B78D6] data-[state=checked]:text-white"
        />
        <button
          type="button"
          onClick={() => onToggle(!checked)}
          className="text-left text-[13px] font-medium text-[#E6E8ED] focus-visible:ring-1 focus-visible:ring-[#7771A8] focus-visible:outline-none rounded-sm"
        >
          {def.label}
        </button>
      </div>
      {checked && (
        <div className="mt-3.5 space-y-2.5 pl-9">
          <div className="flex items-center gap-3">
            <label className={fieldLabelCls}>Amount</label>
            <input
              type="number"
              min="1"
              max="10"
              value={amount}
              onChange={(e) => onAmount(parseInt(e.target.value) || 1)}
              className={cn(inputCls, "w-20")}
            />
            {def.showHint && <span className="text-[11px] text-[#777E89]">How many tracks</span>}
          </div>
          <div className="flex items-center gap-3">
            <label className={fieldLabelCls}>Placement</label>
            <select
              value={placement}
              onChange={(e) => onPlacement(e.target.value)}
              className={cn(inputCls, "flex-1")}
            >
              {def.placementOptions.map(opt => (
                <option key={opt} value={opt}>{opt}</option>
              ))}
            </select>
          </div>
          {def.showType && (
            <div className="flex items-center gap-3">
              <label className={fieldLabelCls}>Type</label>
              <select
                value={trackType ?? "Stereo"}
                onChange={(e) => onType(e.target.value)}
                className={cn(inputCls, "flex-1")}
              >
                {AUDIO_TYPES.map(type => (
                  <option key={type} value={type}>{type}</option>
                ))}
              </select>
            </div>
          )}
        </div>
      )}
    </div>
  );
}

export default function AddTracksModal({ onClose, onAddTracks, tracks }: AddTracksModalProps) {
  const [config, setConfig] = useState<TrackConfig>({
    video: { enabled: false, amount: 1, placement: "At End" },
    audio: { enabled: false, amount: 1, placement: "At End", trackType: "Stereo" },
    submix: { enabled: false, amount: 1, placement: "At End", trackType: "Stereo" },
    text: { enabled: false, amount: 1, placement: "At End" },
    subtitle: { enabled: false, amount: 1, placement: "At End" },
  });

  // Generate options for each section
  const videoOptions = generatePlacementOptions(tracks, "video");
  const audioOptions = generatePlacementOptions(tracks, "audio");
  const textOptions = generatePlacementOptions(tracks, "text");
  const subtitleOptions = generatePlacementOptions(tracks, "subtitle");

  const sections: SectionDef[] = [
    { key: "video", label: "Add Video Tracks", placementOptions: videoOptions, showHint: true, showType: false },
    { key: "audio", label: "Add Audio Tracks", placementOptions: audioOptions, showHint: false, showType: true },
    { key: "submix", label: "Add Audio Submix Tracks", placementOptions: audioOptions, showHint: false, showType: true },
    { key: "text", label: "Add Text Tracks", placementOptions: textOptions, showHint: true, showType: false },
    { key: "subtitle", label: "Add Subtitle Tracks", placementOptions: subtitleOptions, showHint: true, showType: false },
  ];

  const handleSubmit = () => {
    onAddTracks(config);
    onClose();
  };

  const updateConfig = (
    section: keyof TrackConfig,
    field: string,
    value: string | number | boolean
  ) => {
    setConfig((prev) => ({
      ...prev,
      [section]: {
        ...prev[section],
        [field]: value,
      },
    }));
  };

  return createPortal(
    <div className="fixed inset-0 z-[10050] flex items-center justify-center bg-[#08080D]/70 p-4 backdrop-blur-[3px]" onClick={onClose}>
      <div
        role="dialog"
        aria-modal="true"
        aria-label="Add Track"
        className="flex w-[min(540px,calc(100vw-2rem))] flex-col overflow-hidden rounded-[7px] border border-[#272B31] bg-[#17191E] shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="flex shrink-0 items-center gap-3 border-b border-[#272B31] px-5 py-4">
          <div className="flex size-8 shrink-0 items-center justify-center rounded-[6px] border border-[#272B31] bg-[#1C1F24] shadow-[inset_0_1px_0_rgba(255,255,255,0.05)]">
            <Layers className="size-4 text-[#A1A6B0]" />
          </div>
          <span className="text-[15px] font-semibold text-[#E6E8ED]">Add Track</span>
          <button
            type="button"
            aria-label="Close"
            onClick={onClose}
            className="ml-auto flex size-7 shrink-0 items-center justify-center rounded-[5px] border border-[#272B31] bg-[#1C1F24] text-[#A1A6B0] transition-colors hover:text-white focus-visible:ring-1 focus-visible:ring-[#7771A8] focus-visible:outline-none"
          >
            <X className="size-4" />
          </button>
        </div>

        {/* Content */}
        <div className="max-h-[68vh] space-y-3 overflow-y-auto px-5 py-4">
          {sections.map((def) => {
            const sectionConfig = config[def.key];
            return (
              <TrackSection
                key={def.key}
                def={def}
                values={{
                  checked: sectionConfig.enabled,
                  amount: sectionConfig.amount,
                  placement: sectionConfig.placement,
                  trackType: "trackType" in sectionConfig ? sectionConfig.trackType : undefined,
                }}
                onToggle={(enabled) => updateConfig(def.key, "enabled", enabled)}
                onAmount={(amount) => updateConfig(def.key, "amount", amount)}
                onPlacement={(placement) => updateConfig(def.key, "placement", placement)}
                onType={(trackType) => updateConfig(def.key, "trackType", trackType)}
              />
            );
          })}
        </div>

        {/* Footer */}
        <div className="flex shrink-0 items-center justify-end gap-2 border-t border-[#272B31] bg-[#131519] px-5 py-3">
          <button
            type="button"
            onClick={handleSubmit}
            className="h-[32px] min-w-[96px] rounded-[5px] border-0 bg-[#8B78D6] px-4 text-[12px] font-semibold text-[#171321] transition hover:bg-[#9B89E5] focus-visible:ring-1 focus-visible:ring-[#7771A8] focus-visible:outline-none"
          >
            OK
          </button>
          <button
            type="button"
            onClick={onClose}
            className="h-[32px] min-w-[96px] rounded-[5px] border border-[#272B31] bg-[#1C1F24] px-4 text-[12px] text-[#E6E8ED] transition-colors hover:bg-[#252930] hover:text-white focus-visible:ring-1 focus-visible:ring-[#7771A8] focus-visible:outline-none"
          >
            Cancel
          </button>
        </div>
      </div>
    </div>,
    document.body
  );
}
