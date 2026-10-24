import type { EffectCategory, VideoEffectDef } from "./types";
import { VIDEO_EFFECTS_BASE } from "./base-catalog";
import { DISABLED_EFFECT_CATEGORIES, RUST_ADOPTED_EFFECT_KINDS } from "./constants";

export const VIDEO_EFFECTS: VideoEffectDef[] = VIDEO_EFFECTS_BASE.map((def) =>
  RUST_ADOPTED_EFFECT_KINDS.has(def.kind) && !def.name.endsWith(" [Rust]")
    ? { ...def, name: `${def.name} [Rust]` }
    : def,
);

export function getEffectsByCategory(category: EffectCategory): VideoEffectDef[] {
  return VIDEO_EFFECTS.filter((e) => e.category === category);
}

export function getEffectDef(kind: string): VideoEffectDef | undefined {
  return VIDEO_EFFECTS.find((e) => e.kind === kind);
}

const DISABLED_EFFECT_KINDS = new Set(
  VIDEO_EFFECTS.filter((e) => DISABLED_EFFECT_CATEGORIES.has(e.category)).map((e) => e.kind),
);

export function isEffectDisabled(kind: string): boolean {
  return DISABLED_EFFECT_KINDS.has(kind);
}
