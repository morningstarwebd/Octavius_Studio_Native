/**
 * export-workspace/audio-panel.tsx — audio encoder settings.
 *
 * The codec menu is filtered by both the container rulebook and the shell's
 * encoder report. PCM-only bit depth is shown only for PCM.
 */

"use client";

import { AUDIO_LABELS, isSequence } from "../render/export/export-formats";
import { legalAudioCodecs, type ExportConfiguration } from "../render/export/export-config";
import { Field, NumberInput, Section, Segmented, Select, Toggle } from "./ui";
import type { WorkspaceController } from "./use-export-workspace";

function patchAudio(controller: WorkspaceController, patch: Partial<ExportConfiguration["audio"]>) {
  controller.update((current) => ({ ...current, audio: { ...current.audio, ...patch } }));
}

export function AudioPanel({ controller }: { controller: WorkspaceController }) {
  const { config, capabilities: caps } = controller;
  const a = config.audio;
  const codecs = legalAudioCodecs(config.container, caps);
  const pcmDepths = caps?.bitDepths?.pcm ?? [16, 24, 32];

  return (
    <div>
      <Section title="Audio">
        <Field label="Enable Audio">
          <Toggle
            checked={a.enabled}
            label="Enable audio"
            reason={codecs.length <= 1 ? "This container accepts no audio streams." : undefined}
            onChange={(enabled) => patchAudio(controller, { enabled })}
          />
        </Field>
        <Field label="Codec">
          <Select
            ariaLabel="Audio codec"
            value={a.codec}
            options={codecs.map((codec) => ({
              value: codec,
              label: AUDIO_LABELS[codec],
              reason: isSequence(config.container) ? "Image sequences carry no audio stream." : undefined,
            }))}
            disabled={codecs.length === 0}
            onChange={(codec) => patchAudio(controller, { codec })}
          />
        </Field>
        {a.enabled && a.codec !== "none" && a.codec !== "pcm" ? (
          <Field label="Bitrate">
            <NumberInput
              ariaLabel="Audio bitrate"
              value={a.bitrateKbps ?? 192}
              min={8}
              max={1536}
              suffix="Kbps"
              onChange={(bitrateKbps) => patchAudio(controller, { bitrateKbps })}
            />
          </Field>
        ) : null}
        <Field label="Sample Rate">
          <Select
            ariaLabel="Sample rate"
            value={String(a.sampleRate)}
            options={[
              { value: "44100", label: "44.1 kHz" },
              { value: "48000", label: "48.0 kHz" },
            ]}
            disabled={!a.enabled}
            onChange={(rate) => patchAudio(controller, { sampleRate: Number(rate) })}
          />
        </Field>
        <Field label="Channels">
          <Segmented<"mono" | "stereo">
            value={a.channels}
            options={[
              { value: "mono", label: "Mono" },
              { value: "stereo", label: "Stereo" },
            ]}
            onChange={(channels) => patchAudio(controller, { channels })}
          />
        </Field>
        {a.codec === "pcm" ? (
          <Field label="Bit Depth">
            <Select
              ariaLabel="Audio bit depth"
              value={String(a.bitDepth ?? 16)}
              options={pcmDepths.map((depth) => ({ value: String(depth), label: `${depth}-bit` }))}
              onChange={(depth) => patchAudio(controller, { bitDepth: Number(depth) })}
            />
          </Field>
        ) : null}
      </Section>
    </div>
  );
}
