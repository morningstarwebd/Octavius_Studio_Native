import type { EffectExecutionProfile, VideoEffectDef } from "./types";

export function cssNum(n: number): string {
	return String(Number(n.toFixed(2)));
}

export function p<T>(params: Record<string, any>, key: string, fallback: T): T {
  // Support nested keys like "basicCorrection.whiteBalance.temperature"
  if (key.includes(".")) {
    const keys = key.split(".");
    let value: any = params;
    for (const k of keys) {
      if (value && typeof value === "object" && k in value) {
        value = value[k];
      } else {
        return fallback;
      }
    }
    return value !== undefined ? (value as T) : fallback;
  }
  return params[key] !== undefined ? (params[key] as T) : fallback;
}

export const EXECUTION_PROFILES: Record<string, EffectExecutionProfile> = {
  css: {
    preferred: "css",
    fallback: ["webgl", "canvas2d"],
    supportsKeyframes: true,
    complexity: "low",
    estimatedMemory: 0,
  },
  webgl: {
    preferred: "webgl",
    fallback: ["css", "canvas2d"],
    supportsKeyframes: true,
    complexity: "medium",
    estimatedMemory: 16 * 1024 * 1024,
  },
  webglAdvanced: {
    preferred: "webgl",
    fallback: ["css", "canvas2d"],
    supportsKeyframes: true,
    complexity: "high",
    estimatedMemory: 32 * 1024 * 1024,
  },
  gpu: {
    preferred: "webgpu",
    fallback: ["webgl", "css"],
    supportsKeyframes: true,
    complexity: "high",
    estimatedMemory: 64 * 1024 * 1024,
  },
};

export function getExecutionProfile(
  complexity: "low" | "medium" | "high" = "medium"
): EffectExecutionProfile {
  switch (complexity) {
    case "low":
      return EXECUTION_PROFILES.css;
    case "high":
      return EXECUTION_PROFILES.webglAdvanced;
    default:
      return EXECUTION_PROFILES.webgl;
  }
}
