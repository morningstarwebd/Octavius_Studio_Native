/**
 * render/shared/feature-registry.ts — Feature plugin system
 *
 * Each feature owns evaluate() for its domain.
 * Features are registered by clip type — multiple features can apply to one clip type.
 */

import type { EvaluableClip } from "./evaluation-input";

// ─── Types ──────────────────────────────────────────────────────────────────

export interface FeaturePlugin {
  readonly name: string;
  readonly clipTypes: readonly string[];
  evaluate(context: { clip: EvaluableClip; timeMs: number }, clip: EvaluableClip): unknown;
  validate(clip: EvaluableClip): ValidationResult;
}

export interface ValidationResult {
  readonly valid: boolean;
  readonly reason?: string;
}

// ─── Registry (keyed by clip type) ─────────────────────────────────────────

const registry = new Map<string, FeaturePlugin[]>();
let initialized = false;

export function registerFeature(plugin: FeaturePlugin): void {
  for (const type of plugin.clipTypes) {
    if (!registry.has(type)) registry.set(type, []);
    registry.get(type)!.push(plugin);
  }
}

export function getFeaturesForClip(clipType: string): FeaturePlugin[] {
  if (!initialized) initializeFeatureRegistry();
  return registry.get(clipType) ?? [];
}

export function getAllFeatures(): readonly FeaturePlugin[] {
  if (!initialized) initializeFeatureRegistry();
  const all: FeaturePlugin[] = [];
  for (const plugins of registry.values()) {
    all.push(...plugins);
  }
  return all;
}

// ─── Built-in Features ──────────────────────────────────────────────────────

function initializeFeatureRegistry(): void {
  if (initialized) return;
  initialized = true;

  // Lazy imports to avoid circular dependencies
  const { TextFeature } = require("./features/text-feature");
  const { VideoFeature } = require("./features/video-feature");
  const { ImageFeature } = require("./features/image-feature");
  const { AudioFeature } = require("./features/audio-feature");
  const { EffectsFeature } = require("./features/effects-feature");

  registerFeature(new TextFeature());
  registerFeature(new VideoFeature());
  registerFeature(new ImageFeature());
  registerFeature(new AudioFeature());
  registerFeature(new EffectsFeature());
}
