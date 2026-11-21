/**
 * WASM easing-preset authority → canonical EaseSpec adapter.
 * No reimplementation: the preset ids and math stay in easing-wasm.ts.
 */

import { PRESET_IDS } from "../../../features/editor/curves/easing-wasm";
import type { EaseSpec } from "../core/easing";

const KNOWN: readonly string[] = PRESET_IDS;

export function isKnownWasmPreset(id: string): boolean {
  return KNOWN.includes(id);
}

export function wasmPresetToEaseSpec(
  id: string,
  params?: Record<string, number>,
): EaseSpec {
  return { kind: "preset", id, params };
}
