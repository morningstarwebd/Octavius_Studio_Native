/**
 * tests/display-name-independence.test.ts
 *
 * STAGE A PROOF: a display-name change must not change anything else.
 *
 * The test compares the CURRENT catalog against an IMMUTABLE baseline that was
 * generated BEFORE the rename. It never compares two live snapshots of the
 * same modified implementation.
 *
 * Baseline regeneration is deliberately gated:
 *   UPDATE_NAMING_BASELINE=1 node --import tsx --test tests/display-name-independence.test.ts
 * The resulting diff must be reviewed and approved. Never regenerate to make a
 * failure pass.
 *
 * What is compared (display fields excluded):
 *   kind, controls (key/label/type/default/min/max/step/unit/options/animatable),
 *   parameter rules/automation targets, category ID, disabled flag, capability
 *   metadata and the resolved native dispatch path.
 *
 * Limitation: function bodies (buildFilter, latencySamples) are not
 * serializable and therefore not covered; this baseline guards data/contracts,
 * not DSP math.
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";

import { VIDEO_EFFECTS, isEffectDisabled } from "../src/features/editor/data/video-effects";
import { AUDIO_EFFECTS } from "../src/features/editor/data/audio-effects";
import {
  VIDEO_TRANSITIONS,
  ADOPTED_VIDEO_TRANSITIONS,
  isTransitionDisabled,
} from "../src/features/editor/data/video-transitions";
import { ADOPTED_TRANSITIONS } from "../src/features/editor/data/adopted-transitions";
import { getEffectCapability } from "../src/features/editor/data/effect-capability-manifest";
import { FAMILY_OF_KIND } from "../src/features/editor/transitions/family-map";

const BASELINE_PATH = path.join(process.cwd(), "tests", "fixtures", "naming", "effect-definition-baseline.json");
const UPDATE = process.env.UPDATE_NAMING_BASELINE === "1";

/** Display-only fields: the ONLY keys this test ignores. */
const DISPLAY_KEYS = new Set(["name", "description", "preview"]);

function stripDisplay(value: unknown): unknown {
  if (typeof value === "function") return undefined;
  if (Array.isArray(value)) return value.map(stripDisplay);
  if (value && typeof value === "object") {
    const out: Record<string, unknown> = {};
    for (const [k, v] of Object.entries(value as Record<string, unknown>)) {
      if (DISPLAY_KEYS.has(k)) continue;
      const cleaned = stripDisplay(v);
      if (cleaned !== undefined) out[k] = cleaned;
    }
    return out;
  }
  return value;
}

/** Recursively sorted keys → deterministic serialization. */
function stable(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(stable);
  if (value && typeof value === "object") {
    const out: Record<string, unknown> = {};
    for (const k of Object.keys(value as Record<string, unknown>).sort()) {
      out[k] = stable((value as Record<string, unknown>)[k]);
    }
    return out;
  }
  return value;
}

function capabilityOf(kind: string) {
  const cap = getEffectCapability(kind);
  if (!cap) return null;
  return {
    nativeCpu: cap.nativeCpu,
    nativeGpu: cap.nativeGpu,
    keyframes: cap.keyframes,
    mask: cap.mask,
    audioOnly: cap.audioOnly,
  };
}

function dispatchOf(kind: string): string {
  const cap = getEffectCapability(kind);
  if (!cap) return "unregistered";
  if (cap.audioOnly) return "audio";
  if (cap.nativeGpu) return "gpu";
  if (cap.nativeCpu) return "cpu";
  return "unsupported";
}

function controlKeys(def: { controls?: Array<{ key: string }> }): string[] {
  return (def.controls ?? []).map((c) => c.key).sort();
}

function collect() {
  const videoEffects = VIDEO_EFFECTS.map((def) => ({
    kind: def.kind,
    category: def.category,
    disabled: isEffectDisabled(def.kind),
    capability: capabilityOf(def.kind),
    dispatch: dispatchOf(def.kind),
    def: stripDisplay(def),
  })).sort((a, b) => a.kind.localeCompare(b.kind));

  const audioEffects = AUDIO_EFFECTS.map((def) => ({
    kind: def.kind,
    category: def.category,
    status: def.status,
    implementation: def.implementation,
    capability: capabilityOf(def.kind),
    dispatch: dispatchOf(def.kind),
    def: stripDisplay(def),
  })).sort((a, b) => a.kind.localeCompare(b.kind));

  const hostTransitions = VIDEO_TRANSITIONS.map((def) => ({
    kind: def.kind,
    disabled: isTransitionDisabled(def.kind),
    family: FAMILY_OF_KIND[def.kind] ?? null,
    def: stripDisplay(def),
  })).sort((a, b) => a.kind.localeCompare(b.kind));

  const adoptedTransitions = ADOPTED_TRANSITIONS.map((def) => ({
    donorId: def.donorId,
    hostKind: def.hostKind ?? null,
    group: def.group,
    status: def.status,
    def: stripDisplay(def),
  })).sort((a, b) => a.donorId.localeCompare(b.donorId));

  return {
    schema: 1,
    videoEffects,
    audioEffects,
    hostTransitions,
    adoptedTransitions,
    kindSets: {
      video: videoEffects.map((e) => e.kind),
      audio: audioEffects.map((e) => e.kind),
      hostTransitions: hostTransitions.map((e) => e.kind),
      adoptedDonorIds: adoptedTransitions.map((e) => e.donorId),
    },
    paramKeys: {
      video: Object.fromEntries(videoEffects.map((e) => [e.kind, controlKeys(e.def as { controls?: Array<{ key: string }> })])),
      audio: Object.fromEntries(audioEffects.map((e) => [e.kind, controlKeys(e.def as { controls?: Array<{ key: string }> })])),
    },
  };
}

test("catalog definitions match the immutable pre-rename baseline", () => {
  const current = stable(collect()) as Record<string, unknown>;
  if (UPDATE) {
    fs.mkdirSync(path.dirname(BASELINE_PATH), { recursive: true });
    fs.writeFileSync(BASELINE_PATH, `${JSON.stringify(current, null, 2)}\n`, "utf8");
    return;
  }
  assert.ok(fs.existsSync(BASELINE_PATH), `missing baseline ${BASELINE_PATH}; regenerate with explicit approval`);
  const baseline = JSON.parse(fs.readFileSync(BASELINE_PATH, "utf8"));
  assert.deepEqual(current, baseline, "non-display definition changed; only approved display fields may differ");
});

test("kind sets are unchanged (no additions, removals or renames)", () => {
  if (UPDATE) return;
  const baseline = JSON.parse(fs.readFileSync(BASELINE_PATH, "utf8"));
  const current = stable(collect()) as { kindSets: Record<string, string[]> };
  assert.deepEqual(current.kindSets, baseline.kindSets);
});
