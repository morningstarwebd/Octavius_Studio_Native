/**
 * export-workspace/rendering-section.tsx — rendering and advanced video groups.
 *
 * Options whose value is not part of the v1 config contract, or which the shell
 * does not declare, are shown as disabled rows with an explicit reason. They
 * never pretend to change a setting.
 */

"use client";

import { Expandable, Field, NumberInput, Select, TextInput, Toggle, UnsupportedRow } from "./ui";
import { hasCapabilities, featureReason, gpuVerified } from "../render/export/export-capabilities";
import { RENDERING_PROFILES, type RenderingProfile } from "../player/preview-quality";
import type { AccelMode, ExportConfiguration } from "../render/export/export-config";
import type { WorkspaceController } from "./use-export-workspace";

function patchVideo(controller: WorkspaceController, patch: Partial<ExportConfiguration["video"]>) {
  controller.update((current) => ({ ...current, video: { ...current.video, ...patch } }));
}

export function RenderingSection({ controller }: { controller: WorkspaceController }) {
  const { config, capabilities: caps } = controller;
  const v = config.video;
  const hardwareAvailable =
    !hasCapabilities(caps) || caps!.hw.detected.length > 0 || caps!.hw.verified.length > 0;
  const pixelFormats = caps?.pixelFormats?.[v.codec] ?? [];
  const bitDepths = caps?.bitDepths?.[v.codec] ?? [];
  const gpuOptions = caps?.hw.verified ?? [];
  const nativeEncoder = caps?.encoders?.find(
    (entry) => entry.backend === "ner-h264enc" && entry.codec === "h264",
  );
  const backendReason = !hasCapabilities(caps)
    ? "This shell did not report an encoder registry."
    : !caps!.encoders
      ? "This shell is too old to report encoder backends."
      : v.codec !== "h264"
        ? "The native backend implements H.264 only."
        : config.container !== "mp4"
          ? "The native backend currently requires an MP4 container."
          : nativeEncoder?.evidence !== "verified"
            ? "The native encoder did not pass its trial encode in this build."
            : undefined;

  return (
    <div>
      <section className="border-b border-[#26262E] px-5 py-4">
        <div className="mb-3 text-[13px] font-semibold text-[#EEEef4]">Rendering</div>
        <div className="flex flex-col gap-2.5">
          <Field
            label="Rendering precision"
            hint="Working precision; output bit depth is a separate codec setting."
          >
            <Select
              ariaLabel="Rendering precision"
              value={config.renderingProfile}
              options={RENDERING_PROFILES.map((profile) => ({
                value: profile.id,
                label: profile.label,
                reason: profile.title,
              }))}
              onChange={(profile) =>
                controller.update((current) => ({
                  ...current,
                  renderingProfile: profile as RenderingProfile,
                }))
              }
            />
          </Field>
          <Field label="Encoder backend" reason={backendReason}>
            <Select
              ariaLabel="Encoder backend"
              value={v.backend ?? "ffmpeg"}
              options={[
                { value: "ffmpeg", label: "FFmpeg (baseline)" },
                {
                  value: "native-h264",
                  label: "Native H.264",
                  disabled: backendReason !== undefined,
                  reason: backendReason,
                },
              ]}
              onChange={(backend) =>
                patchVideo(controller, {
                  backend: backend === "native-h264" ? "native-h264" : undefined,
                })
              }
            />
          </Field>
          <Field
            label="Acceleration"
            reason={
              hardwareAvailable
                ? undefined
                : "No hardware encoder was detected or verified by this shell."
            }
          >
            <Select
              ariaLabel="Acceleration mode"
              value={v.accel}
              options={[
                { value: "auto", label: "Auto" },
                {
                  value: "hardware",
                  label: "Hardware",
                  reason: hardwareAvailable ? undefined : "No hardware encoder verified.",
                  disabled: !hardwareAvailable,
                },
                { value: "software", label: "Software" },
              ]}
              onChange={(mode) =>
                patchVideo(controller, { accel: mode as AccelMode, ...(mode !== "hardware" ? { gpu: undefined } : {}) })
              }
            />
          </Field>
          <Field
            label="GPU"
            reason={gpuOptions.length === 0 ? "This shell has no verified GPU encoder." : undefined}
          >
            <Select
              ariaLabel="GPU encoder"
              value={v.gpu ?? ""}
              options={[
                { value: "", label: v.gpu ? v.gpu : "—" },
                ...gpuOptions.map((gpu) => ({
                  value: gpu,
                  label: gpu,
                  reason: gpuVerified(caps, gpu) ? undefined : "GPU not verified for this encoder.",
                  disabled: !gpuVerified(caps, gpu),
                })),
              ]}
              disabled={v.accel !== "hardware" || gpuOptions.length === 0}
              onChange={(gpu) => patchVideo(controller, { gpu: gpu || undefined })}
            />
          </Field>
          <Field label="Preset">
            {caps?.presets?.length ? (
              <Select
                ariaLabel="Encoder preset"
                value={v.preset ?? caps.presets[0]}
                options={caps.presets.map((preset) => ({ value: preset, label: preset }))}
                onChange={(preset) => patchVideo(controller, { preset })}
              />
            ) : (
              <TextInput
                ariaLabel="Encoder preset"
                value={v.preset ?? ""}
                placeholder="Auto"
                onChange={(preset) => patchVideo(controller, { preset })}
              />
            )}
          </Field>
          <Field label="Keyframe Interval">
            <NumberInput
              ariaLabel="Keyframe interval"
              value={v.gopSize ?? 60}
              min={1}
              max={3600}
              suffix="frames"
              onChange={(gopSize) => patchVideo(controller, { gopSize })}
            />
          </Field>
        </div>
      </section>

      <Expandable title="GOP & keyframes" subtitle="advanced">
        <Field label="GOP size">
          <NumberInput
            ariaLabel="GOP size"
            value={v.gopSize ?? 60}
            min={1}
            max={3600}
            onChange={(gopSize) => patchVideo(controller, { gopSize })}
          />
        </Field>
      </Expandable>
      <Expandable title="Pixel format & bit depth" subtitle="codec dependent">
        {pixelFormats.length ? (
          <Field label="Pixel format">
            <Select
              ariaLabel="Pixel format"
              value={v.pixelFormat ?? pixelFormats[0]}
              options={pixelFormats.map((format) => ({ value: format, label: format }))}
              onChange={(pixelFormat) => patchVideo(controller, { pixelFormat })}
            />
          </Field>
        ) : (
          <UnsupportedRow label="Pixel format" reason={featureReason("Pixel format selection")} />
        )}
        {bitDepths.length ? (
          <Field label="Bit depth">
            <Select
              ariaLabel="Video bit depth"
              value={String(v.bitDepth ?? bitDepths[0])}
              options={bitDepths.map((depth) => ({ value: String(depth), label: `${depth}-bit` }))}
              onChange={(depth) => patchVideo(controller, { bitDepth: Number(depth) })}
            />
          </Field>
        ) : (
          <UnsupportedRow label="Bit depth" reason={featureReason("Bit depth selection")} />
        )}
        <UnsupportedRow label="B-frames" reason="B-frame count is not part of the v1 export configuration." />
      </Expandable>
      <Expandable title="Threading & delivery" subtitle="shell managed">
        <UnsupportedRow label="Threads" reason={featureReason("Thread count")} />
        <UnsupportedRow label="Faststart" reason={featureReason("Faststart moov placement")} />
        <UnsupportedRow label="Metadata / timecode" reason={featureReason("Metadata and timecode writing")} />
        <UnsupportedRow label="Stream mapping" reason={featureReason("Stream mapping")} />
      </Expandable>
      <Expandable title="Output" subtitle="destination">
        <Field label="Filename">
          <TextInput
            ariaLabel="Output filename"
            value={config.output.filename}
            onChange={(filename) =>
              controller.update((current) => ({ ...current, output: { ...current.output, filename } }))
            }
          />
        </Field>
        <Field label="Directory" hint="blank = shell working output">
          <TextInput
            ariaLabel="Output directory"
            value={config.output.directory}
            placeholder="Native working folder"
            onChange={(directory) =>
              controller.update((current) => ({ ...current, output: { ...current.output, directory } }))
            }
          />
        </Field>
        <Field label="Overwrite">
          <Toggle
            checked={config.output.overwrite}
            label="Overwrite existing file"
            onChange={(overwrite) =>
              controller.update((current) => ({ ...current, output: { ...current.output, overwrite } }))
            }
          />
        </Field>
      </Expandable>
    </div>
  );
}
