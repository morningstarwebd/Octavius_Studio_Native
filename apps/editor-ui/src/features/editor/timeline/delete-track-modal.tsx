"use client";

import { useState } from "react";
import { createPortal } from "react-dom";
import { Trash2, X } from "lucide-react";
import { Checkbox } from "@/components/ui/checkbox";
import { cn } from "@/lib/utils";
import { getTrackGroup, type Track } from "../engine/engine-core";

interface DeleteTrackModalProps {
  onClose: () => void;
  onDeleteTracks: (config: DeleteConfig) => void;
  tracks: Track[];
}

interface DeleteConfig {
  video: { enabled: boolean; tracksToDelete: string[] };
  audio: { enabled: boolean; tracksToDelete: string[] };
  text: { enabled: boolean; tracksToDelete: string[] };
  subtitle: { enabled: boolean; tracksToDelete: string[] };
}

function getTracksByType(tracks: Track[], group: string): Track[] {
  return tracks.filter(t => getTrackGroup(t) === group).sort((a, b) => a.order - b.order);
}

const masterCheckboxCls =
  "h-[30px] w-[30px] shrink-0 rounded-[6px] border-[#30343B] bg-[#202329] shadow-[inset_0_1px_3px_rgba(0,0,0,0.5)] [&_svg]:size-5 focus-visible:ring-[#8B78D6]/50 data-[state=checked]:border-[#8B78D6] data-[state=checked]:bg-[#8B78D6] data-[state=checked]:text-white";
const trackCheckboxCls =
  "h-[18px] w-[18px] shrink-0 rounded-[4px] border-[#30343B] bg-[#202329] shadow-[inset_0_1px_3px_rgba(0,0,0,0.5)] focus-visible:ring-[#8B78D6]/50 data-[state=checked]:border-[#8B78D6] data-[state=checked]:bg-[#8B78D6] data-[state=checked]:text-white";

export default function DeleteTrackModal({ onClose, onDeleteTracks, tracks }: DeleteTrackModalProps) {
  const [config, setConfig] = useState<DeleteConfig>({
    video: { enabled: false, tracksToDelete: [] },
    audio: { enabled: false, tracksToDelete: [] },
    text: { enabled: false, tracksToDelete: [] },
    subtitle: { enabled: false, tracksToDelete: [] },
  });

  const videoTracks = getTracksByType(tracks, "video");
  const audioTracks = getTracksByType(tracks, "audio");
  const textTracks = getTracksByType(tracks, "text");
  const subtitleTracks = getTracksByType(tracks, "subtitle");

  const protectedTracks = ["V1", "A1"];

  const sections: { key: keyof DeleteConfig; label: string; tracks: Track[] }[] = [
    { key: "video", label: "Delete Video Tracks", tracks: videoTracks },
    { key: "audio", label: "Delete Audio Tracks", tracks: audioTracks },
    { key: "text", label: "Delete Text Tracks", tracks: textTracks },
    { key: "subtitle", label: "Delete Subtitle Tracks", tracks: subtitleTracks },
  ];

  const updateConfig = (section: keyof DeleteConfig, field: string, value: any) => {
    setConfig((prev) => ({
      ...prev,
      [section]: {
        ...prev[section],
        [field]: value,
      },
    }));
  };

  const toggleTrack = (type: keyof DeleteConfig, trackId: string) => {
    const current = config[type].tracksToDelete;
    if (current.includes(trackId)) {
      updateConfig(type, "tracksToDelete", current.filter(id => id !== trackId));
    } else {
      updateConfig(type, "tracksToDelete", [...current, trackId]);
    }
  };

  const handleDelete = () => {
    onDeleteTracks(config);
    onClose();
  };

  const hasSelection =
    config.video.tracksToDelete.length > 0 ||
    config.audio.tracksToDelete.length > 0 ||
    config.text.tracksToDelete.length > 0 ||
    config.subtitle.tracksToDelete.length > 0;

  const renderTrackList = (trackList: Track[], type: keyof DeleteConfig) => {
    if (trackList.length === 0) {
      return <div className="pl-1 text-[13px] text-[#777E89]">No tracks</div>;
    }

    return trackList.map(track => {
      const isProtected = protectedTracks.includes(track.name);
      const isSelected = config[type].tracksToDelete.includes(track.id);

      return (
        <div
          key={track.id}
          onClick={(e) => {
            if (isProtected) return;
            if ((e.target as HTMLElement).closest("button,input,select,textarea,a")) return;
            toggleTrack(type, track.id);
          }}
          className={cn(
            "flex items-center gap-3 rounded-lg px-3 py-2 transition-colors",
            isProtected
              ? "cursor-not-allowed opacity-40"
              : isSelected
                ? "cursor-pointer bg-[#8B78D6]/15"
                : "cursor-pointer hover:bg-white/[0.04]",
          )}
        >
          <Checkbox
            checked={isSelected}
            disabled={isProtected}
            onCheckedChange={() => toggleTrack(type, track.id)}
            className={trackCheckboxCls}
          />
          <span className="text-sm text-[#E6E8ED]">{track.name}</span>
          {isProtected && <span className="text-[11px] text-[#777E89]">(protected)</span>}
        </div>
      );
    });
  };

  return createPortal(
    <div className="fixed inset-0 z-[10050] flex items-center justify-center bg-[#08080D]/70 p-4 backdrop-blur-[3px]" onClick={onClose}>
      <div
        role="dialog"
        aria-modal="true"
        aria-label="Delete Track"
        className="flex w-[min(806px,calc(100vw-2rem))] flex-col overflow-hidden rounded-[7px] border border-[#272B31] bg-[#17191E] shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="flex shrink-0 items-center gap-3 border-b border-[#272B31] px-5 py-4">
          <div className="flex size-8 shrink-0 items-center justify-center rounded-[6px] border border-[#272B31] bg-[#1C1F24] shadow-[inset_0_1px_0_rgba(255,255,255,0.05)]">
            <Trash2 className="size-4 text-[#A1A6B0]" />
          </div>
          <span className="text-[15px] font-semibold text-[#E6E8ED]">Delete Track</span>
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
        <div className="space-y-3 px-5 py-4">
          {sections.map((section) => {
            const enabled = config[section.key].enabled;
            return (
              <div
                key={section.key}
                className={cn(
                  "rounded-[6px] border bg-[#1C1F24] px-3 transition-colors",
                  enabled ? "border-[#51466F] py-3" : "border-[#272B31] py-3 hover:border-[#30343B]",
                )}
              >
                <div className="flex min-h-[28px] items-center gap-3">
                  <Checkbox
                    checked={enabled}
                    onCheckedChange={(value) => updateConfig(section.key, "enabled", value === true)}
                    className={masterCheckboxCls}
                  />
                  <button
                    type="button"
                    onClick={() => updateConfig(section.key, "enabled", !enabled)}
                    className="rounded-sm text-left text-[13px] font-medium text-[#E6E8ED] focus-visible:ring-1 focus-visible:ring-[#7771A8] focus-visible:outline-none"
                  >
                    {section.label}
                  </button>
                </div>
                {enabled && (
                  <div className="mt-3.5 max-h-32 space-y-1 overflow-y-auto pl-11">
                    {renderTrackList(section.tracks, section.key)}
                  </div>
                )}
              </div>
            );
          })}
        </div>

        {/* Footer */}
        <div className="flex shrink-0 items-center justify-end gap-2 border-t border-[#272B31] bg-[#131519] px-5 py-3">
          <button
            type="button"
            onClick={handleDelete}
            disabled={!hasSelection}
            className="h-[32px] w-[120px] rounded-[5px] border-0 bg-[#C22430] text-[12px] font-semibold text-white transition hover:brightness-110 focus-visible:ring-1 focus-visible:ring-[#7771A8] focus-visible:outline-none disabled:cursor-not-allowed disabled:opacity-40 max-sm:w-auto max-sm:flex-1"
          >
            Delete
          </button>
          <button
            type="button"
            onClick={onClose}
            className="h-[32px] w-[120px] rounded-[5px] border border-[#272B31] bg-[#1C1F24] text-[12px] font-medium text-white transition-colors hover:bg-[#252930] focus-visible:ring-1 focus-visible:ring-[#7771A8] focus-visible:outline-none max-sm:w-auto max-sm:flex-1"
          >
            Cancel
          </button>
        </div>
      </div>
    </div>,
    document.body
  );
}
