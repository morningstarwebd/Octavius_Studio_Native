/**
 * export-workspace/preview-panel.tsx — native composition preview.
 *
 * The picture is a real `octavius_render_frame` PNG, letterboxed to the source
 * aspect ratio. No still image is shipped as a stand-in: when the shell or a
 * frame is unavailable the surface says so plainly.
 */

"use client";

import { useRef } from "react";
import {
  AudioLines,
  Clock3,
  Film,
  Gauge,
  Maximize2,
  Pause,
  Play,
  Volume2,
  VolumeX,
} from "lucide-react";
import { aspectLabel, clockLabel, timeLabel } from "./source-metadata";
import type { WorkspaceController } from "./use-export-workspace";

function MetaItem({ icon: Icon, label, value }: { icon: typeof Film; label: string; value: string }) {
  return (
    <div className="flex min-w-0 items-center gap-2.5">
      <Icon className="h-4 w-4 shrink-0 text-[#8E8C99]" />
      <div className="min-w-0">
        <div className="truncate text-[11px] leading-4 text-[#C9C8D2]">{value}</div>
        <div className="truncate text-[10px] leading-3 text-[#77757F]">{label}</div>
      </div>
    </div>
  );
}

export function PreviewPanel({ controller }: { controller: WorkspaceController }) {
  const stageRef = useRef<HTMLDivElement>(null);
  const { source, preview, currentTimeMs } = controller;
  const duration = source.durationMs ?? 0;
  const audioValue =
    source.audioChannels === 0
      ? "No audio"
      : `${source.audioChannels === 1 ? "Mono" : "Stereo"} · ${
          source.sampleRateHz ? `${(source.sampleRateHz / 1000).toFixed(1)} kHz` : "— kHz"
        }`;

  const fullscreen = () => {
    const node = stageRef.current;
    if (!node?.requestFullscreen) return;
    void node.requestFullscreen().catch(() => undefined);
  };

  return (
    <section className="flex h-full min-w-0 shrink-0 basis-[43%] flex-col border-r border-[#2A2A32] bg-[#101014]">
      <div className="flex min-h-0 flex-1 flex-col px-6 pb-4 pt-6">
        <div
          ref={stageRef}
          className="relative flex min-h-[260px] flex-1 items-center justify-center overflow-hidden rounded-[4px] border border-[#2E2E36] bg-black"
        >
          {preview ? (
            <img
              alt="Rendered timeline frame"
              className="max-h-full max-w-full object-contain"
              style={{ aspectRatio: `${preview.width} / ${preview.height}` }}
              src={preview.dataUrl}
            />
          ) : (
            <div className="px-8 text-center text-[12px] leading-5 text-[#83818D]">
              {controller.native
                ? controller.frameError ?? "Waiting for the native renderer…"
                : "Preview requires the native desktop shell."}
            </div>
          )}
        </div>

        <div className="mt-3 flex h-9 shrink-0 items-center gap-3">
          <button
            type="button"
            aria-label={controller.playing ? "Pause preview" : "Play preview"}
            title={controller.native ? undefined : "Playback requires the native desktop shell."}
            disabled={!controller.native}
            className="flex h-8 w-7 shrink-0 items-center justify-center text-[#E4E3EA] disabled:opacity-40"
            onClick={controller.togglePlay}
          >
            {controller.playing ? <Pause className="h-4 w-4" /> : <Play className="h-4 w-4" />}
          </button>
          <span className="shrink-0 font-mono text-[11px] tabular-nums text-[#C9C8D2]">
            {timeLabel(currentTimeMs)} / {timeLabel(duration)}
          </span>
          <input
            aria-label="Preview position"
            className="h-1 min-w-[40px] flex-1 cursor-pointer accent-[#A78BFA]"
            type="range"
            min={0}
            max={Math.max(0, duration)}
            step={1}
            value={Math.min(currentTimeMs, duration)}
            disabled={duration <= 0}
            onChange={(event) => controller.seek(Number(event.target.value))}
          />
          <button
            type="button"
            aria-label={controller.config.audio.enabled ? "Mute audio in export" : "Include audio in export"}
            title="Toggle whether audio is included in the export"
            aria-pressed={controller.config.audio.enabled}
            className="flex h-8 w-7 shrink-0 items-center justify-center text-[#E4E3EA]"
            onClick={controller.toggleMute}
          >
            {controller.config.audio.enabled ? (
              <Volume2 className="h-4 w-4" />
            ) : (
              <VolumeX className="h-4 w-4 text-[#77757F]" />
            )}
          </button>
          <button
            type="button"
            aria-label="Fullscreen preview"
            title="Fullscreen preview"
            className="flex h-8 w-7 shrink-0 items-center justify-center text-[#E4E3EA]"
            onClick={fullscreen}
          >
            <Maximize2 className="h-4 w-4" />
          </button>
        </div>
      </div>

      <div className="grid shrink-0 grid-cols-4 gap-2 border-t border-[#2A2A32] px-6 py-5">
        <MetaItem
          icon={Film}
          label="Source timeline"
          value={source.width && source.height ? `${source.width} × ${source.height}` : "—"}
        />
        <MetaItem
          icon={Gauge}
          label="Frame rate"
          value={source.fps ? `${source.fps} fps (${aspectLabel(source.width, source.height)})` : "—"}
        />
        <MetaItem icon={AudioLines} label="Audio" value={audioValue} />
        <MetaItem icon={Clock3} label="Duration" value={clockLabel(source.durationMs)} />
      </div>
    </section>
  );
}
