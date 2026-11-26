/**
 * export-workspace/color-panel.tsx — colour metadata and dynamic range.
 *
 * Tag options come from the shell's capability report. HDR is never offered
 * unless that report explicitly names the codec as HDR-capable.
 */

"use client";

import {
  featureReason,
  hdrSupported,
  hasCapabilities,
} from "../render/export/export-capabilities";
import type { ExportConfiguration } from "../render/export/export-config";
import { Field, Section, Select, Segmented, TextInput, UnsupportedRow } from "./ui";
import type { WorkspaceController } from "./use-export-workspace";

type Processing = ExportConfiguration["processing"];

function patchProcessing(controller: WorkspaceController, patch: Partial<Processing>) {
  controller.update((current) => ({ ...current, processing: { ...current.processing, ...patch } }));
}

export function ColorPanel({ controller }: { controller: WorkspaceController }) {
  const { config, capabilities: caps } = controller;
  const p = config.processing;
  const color = caps?.colorSpaces;
  const hdrReason = hasCapabilities(caps)
    ? `${config.video.codec} is not listed as HDR-capable by this shell.`
    : "HDR capability is not reported by this shell.";

  const optionRow = (
    key: "colorSpace" | "primaries" | "transfer" | "matrix",
    label: string,
    values: string[] | undefined,
  ) => (
    <Field label={label}>
      {values?.length ? (
        <Select
          ariaLabel={label}
          value={p[key] ?? ""}
          options={[
            { value: "", label: "Auto" },
            ...values.map((value) => ({ value, label: value })),
          ]}
          onChange={(value) => patchProcessing(controller, { [key]: value || undefined })}
        />
      ) : (
        <TextInput
          ariaLabel={label}
          value={p[key] ?? ""}
          placeholder="Auto"
          onChange={(value) => patchProcessing(controller, { [key]: value || undefined })}
        />
      )}
    </Field>
  );

  return (
    <div>
      <Section title="Colour">
        {optionRow("colorSpace", "Colour Space", color?.spaces)}
        {optionRow("primaries", "Primaries", color?.primaries)}
        {optionRow("transfer", "Transfer", color?.transfers)}
        {optionRow("matrix", "Matrix", color?.matrices)}
        <Field label="Dynamic Range" reason={hdrSupported(caps, config.video.codec) ? undefined : hdrReason}>
          <Segmented<"sdr" | "hdr">
            value={p.hdr ? "hdr" : "sdr"}
            options={[
              { value: "sdr", label: "SDR" },
              {
                value: "hdr",
                label: "HDR",
                reason: hdrSupported(caps, config.video.codec) ? undefined : hdrReason,
              },
            ]}
            onChange={(mode) => patchProcessing(controller, { hdr: mode === "hdr" })}
          />
        </Field>
      </Section>

      <Section title="Codec colour format">
        {caps?.bitDepths?.[config.video.codec]?.length ? (
          <Field label="Bit Depth">
            <Select
              ariaLabel="Colour bit depth"
              value={String(config.video.bitDepth ?? caps.bitDepths[config.video.codec]![0])}
              options={caps.bitDepths[config.video.codec]!.map((depth) => ({
                value: String(depth),
                label: `${depth}-bit`,
              }))}
              onChange={(depth) =>
                controller.update((current) => ({
                  ...current,
                  video: { ...current.video, bitDepth: Number(depth) },
                }))
              }
            />
          </Field>
        ) : (
          <UnsupportedRow label="Bit Depth" reason={featureReason("Codec bit-depth list")} />
        )}
        {caps?.pixelFormats?.[config.video.codec]?.length ? (
          <Field label="Chroma / Pixel Format">
            <Select
              ariaLabel="Chroma format"
              value={config.video.pixelFormat ?? caps.pixelFormats[config.video.codec]![0]}
              options={caps.pixelFormats[config.video.codec]!.map((format) => ({
                value: format,
                label: format,
              }))}
              onChange={(pixelFormat) =>
                controller.update((current) => ({
                  ...current,
                  video: { ...current.video, pixelFormat },
                }))
              }
            />
          </Field>
        ) : (
          <UnsupportedRow label="Chroma / Pixel Format" reason={featureReason("Codec pixel-format list")} />
        )}
      </Section>
    </div>
  );
}
