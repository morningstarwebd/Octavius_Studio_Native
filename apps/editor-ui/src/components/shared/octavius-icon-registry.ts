"use client";

import type * as React from "react";
import type { OctaviusIconProps } from "./octavius-icon-core";

import {
  OctaviusAdjust, OctaviusBlur, OctaviusChannel, OctaviusColor,
  OctaviusDistort, OctaviusFilm, OctaviusGenerate, OctaviusGrain,
  OctaviusImageControl, OctaviusKeying, OctaviusLights, OctaviusMotion,
  OctaviusPerspective, OctaviusSparkle, OctaviusTabEffects, OctaviusTime,
  OctaviusTransform, OctaviusUtility,
} from "./octavius-icon-effects";
import {
  OctaviusAnalysis, OctaviusCreative, OctaviusDynamics, OctaviusEQ,
  OctaviusRepair, OctaviusSpatial, OctaviusTimePitch, OctaviusVolume,
} from "./octavius-icon-audio";
import {
  OctaviusCompose, OctaviusDissolve, OctaviusImmersive, OctaviusIris,
  OctaviusPagePeel, OctaviusSlide, OctaviusTabTransitions, OctaviusWipe,
  OctaviusZoom,
} from "./octavius-icon-transitions";
import {
  OctaviusHistogramScope, OctaviusLayerStack, OctaviusParadeScope,
  OctaviusScopeAlert, OctaviusSnapshot, OctaviusSpectrum,
  OctaviusVectorscope, OctaviusWaveformScope,
} from "./octavius-icon-technical";

export type OctaviusIconComponent = React.FC<OctaviusIconProps>;

/**
 * Central typed registry. Every custom glyph has exactly one canonical name;
 * panels must resolve glyphs through here instead of importing Lucide.
 */
export const OCTAVIUS_GLYPHS = {
  // Video effects
  sparkle: OctaviusSparkle,
  film: OctaviusFilm,
  adjust: OctaviusAdjust,
  blur: OctaviusBlur,
  color: OctaviusColor,
  distort: OctaviusDistort,
  lights: OctaviusLights,
  motion: OctaviusMotion,
  time: OctaviusTime,
  transform: OctaviusTransform,
  channel: OctaviusChannel,
  perspective: OctaviusPerspective,
  generate: OctaviusGenerate,
  keying: OctaviusKeying,
  grain: OctaviusGrain,
  imageControl: OctaviusImageControl,
  utility: OctaviusUtility,
  // Audio effects
  volume: OctaviusVolume,
  eq: OctaviusEQ,
  dynamics: OctaviusDynamics,
  repair: OctaviusRepair,
  spatial: OctaviusSpatial,
  timePitch: OctaviusTimePitch,
  creative: OctaviusCreative,
  analysis: OctaviusAnalysis,
  // Transitions
  dissolve: OctaviusDissolve,
  iris: OctaviusIris,
  pagePeel: OctaviusPagePeel,
  slide: OctaviusSlide,
  wipe: OctaviusWipe,
  zoom: OctaviusZoom,
  immersive: OctaviusImmersive,
  compose: OctaviusCompose,
  // Technical visualizations / rails
  waveformScope: OctaviusWaveformScope,
  vectorscope: OctaviusVectorscope,
  paradeScope: OctaviusParadeScope,
  histogramScope: OctaviusHistogramScope,
  spectrum: OctaviusSpectrum,
  snapshot: OctaviusSnapshot,
  scopeAlert: OctaviusScopeAlert,
  layerStack: OctaviusLayerStack,
  // Tab glyphs
  tabEffects: OctaviusTabEffects,
  tabTransitions: OctaviusTabTransitions,
} as const satisfies Record<string, OctaviusIconComponent>;

export type OctaviusIconName = keyof typeof OCTAVIUS_GLYPHS;

/** Resolve a glyph by canonical name. Unknown names fail loudly, never render a generic fallback. */
export function octaviusGlyph(name: OctaviusIconName): OctaviusIconComponent {
  return OCTAVIUS_GLYPHS[name];
}

/* ── Category maps — complete coverage of the data-layer category unions ── */

export const EFFECT_CATEGORY_GLYPHS: Record<string, OctaviusIconComponent> = {
  adjust: OctaviusAdjust,
  "blur-sharpen": OctaviusBlur,
  "color-correction": OctaviusColor,
  channel: OctaviusChannel,
  distort: OctaviusDistort,
  "film-impact-essential": OctaviusFilm,
  "film-impact-lights": OctaviusLights,
  "film-impact-motion": OctaviusMotion,
  "film-impact-tools": OctaviusTransform,
  stylize: OctaviusSparkle,
  transform: OctaviusTransform,
  perspective: OctaviusPerspective,
  time: OctaviusTime,
  generate: OctaviusGenerate,
  keying: OctaviusKeying,
  lights: OctaviusLights,
  "noise-grain": OctaviusGrain,
  "image-control": OctaviusImageControl,
  "immersive-video": OctaviusImmersive,
  "transition-effect": OctaviusDissolve,
  utility: OctaviusUtility,
};

export const AUDIO_CATEGORY_GLYPHS: Record<string, OctaviusIconComponent> = {
  volume: OctaviusVolume,
  eq: OctaviusEQ,
  dynamics: OctaviusDynamics,
  cleanup: OctaviusRepair,
  spatial: OctaviusSpatial,
  "time-pitch": OctaviusTimePitch,
  creative: OctaviusCreative,
  analysis: OctaviusAnalysis,
};

export const TRANSITION_CATEGORY_GLYPHS: Record<string, OctaviusIconComponent> = {
  dissolve: OctaviusDissolve,
  iris: OctaviusIris,
  "page-peel": OctaviusPagePeel,
  slide: OctaviusSlide,
  wipe: OctaviusWipe,
  zoom: OctaviusZoom,
  "immersive-video": OctaviusImmersive,
  "film-impact-essentials": OctaviusFilm,
  "film-impact-animation": OctaviusMotion,
  "film-impact-distortions": OctaviusDistort,
  "film-impact-smart-tools": OctaviusLights,
  "film-impact-transformers": OctaviusTransform,
};

/** Scope headers resolve through this map — header glyph == canvas primitive. */
export const SCOPE_GLYPHS: Record<string, OctaviusIconComponent> = {
  waveform: OctaviusWaveformScope,
  parade: OctaviusParadeScope,
  vectorscope: OctaviusVectorscope,
  histogram: OctaviusHistogramScope,
  spectrum: OctaviusSpectrum,
};

export const TAB_GLYPHS = {
  effects: OctaviusTabEffects,
  transitions: OctaviusTabTransitions,
  audio: OctaviusVolume,
} as const;
