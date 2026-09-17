import React from "react";
import type { IMotionGraphic } from "@/features/editor/types";
import type { SequenceItemOptions } from "../base-sequence";
import { BaseSequence } from "../base-sequence";
import { getPresetComponent, getPreset } from "../../data/motion-graphic-presets/registry";

export function MotionGraphic({
  item,
  options,
}: {
  item: IMotionGraphic;
  options: SequenceItemOptions;
}) {
  const { details } = item;
  const presetSlug = details.presetSlug as string | undefined;
  const variant = details.variant as string | undefined;
  const customProps = details.customProps as Record<string, unknown> | undefined;

  const Component = presetSlug ? getPresetComponent(presetSlug, variant) : undefined;
  const preset = presetSlug ? getPreset(presetSlug) : undefined;

  if (!Component) {
    const children = (
      <div style={{
        width: "100%",
        height: "100%",
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        backgroundColor: "#1a1a2e",
        color: "#666",
        fontSize: 14,
        fontFamily: "monospace",
      }}>
        {presetSlug ? `Preset "${presetSlug}" not found` : "Motion Graphic"}
      </div>
    );
    return BaseSequence({ item, options, children });
  }

  const mergedProps = { ...(preset?.defaultProps ?? {}), ...(customProps ?? {}) };
  const children = <Component {...mergedProps} />;
  return BaseSequence({ item, options, children });
}

export default MotionGraphic;
