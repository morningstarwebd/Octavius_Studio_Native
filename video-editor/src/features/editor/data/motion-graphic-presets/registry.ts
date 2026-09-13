import type { ComponentType } from "react";
import type { ZodTypeAny } from "zod";

export interface PresetVariant {
  id: string;
  width: number;
  height: number;
  label: string;
}

export interface PresetMeta {
  slug: string;
  name: string;
  tags: string[];
  fps: number;
  durationSeconds: number;
  variants?: readonly PresetVariant[];
}

export interface PresetEntry {
  meta: PresetMeta;
  getComponent: (variant?: string) => ComponentType<any>;
  defaultProps: Record<string, unknown>;
  schema: ZodTypeAny;
}

export type { ComponentType };

export { motionGraphicPresets, getPreset, getPresetComponent } from "./presets";
export { extractFields } from "../../motion-presets/preset-param-editor";
export type { FieldMeta } from "../../motion-presets/preset-param-editor";
