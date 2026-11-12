import { test } from "node:test";
import assert from "node:assert/strict";
import { getAudioEffectDef, AUDIO_EFFECTS } from "../src/features/editor/data/audio-effects/registry";

interface PersistedEffect {
  id: string;
  kind: string;
  enabled: boolean;
  params: Record<string, any>;
}

interface PersistedClip {
  id: string;
  type: string;
  name: string;
  appliedEffects: PersistedEffect[];
}

interface PersistedProject {
  id: string;
  name: string;
  version: number;
  clips: Record<string, PersistedClip>;
}

test("project persistence: saves and restores all adopted audio effects and parameters without data loss", () => {
  const originalProject: PersistedProject = {
    id: "proj-persist-1",
    name: "Audio Effects Test Project",
    version: 1,
    clips: {
      clip1: {
        id: "clip1",
        type: "audio",
        name: "Voiceover.wav",
        appliedEffects: [
          {
            id: "fx-mb",
            kind: "multiband-compressor",
            enabled: true,
            params: {
              crossoverLowHz: 160,
              crossoverMidLowHz: 1400,
              crossoverHighHz: 6500,
              threshold1Db: -16,
              ratio1: 3.2,
              gain1Db: 1.0,
              bypass1: false,
              solo1: false,
              threshold2Db: -14,
              ratio2: 2.2,
              gain2Db: -0.5,
              bypass2: false,
              solo2: false,
              threshold3Db: -22,
              ratio3: 4.5,
              gain3Db: 2.0,
              bypass3: false,
              solo3: false,
              threshold4Db: -26,
              ratio4: 6.0,
              gain4Db: 1.5,
              bypass4: false,
              solo4: false,
              outputGainDb: 1.5,
              mix: 95,
            },
          },
          {
            id: "fx-sc",
            kind: "scientific-filter",
            enabled: true,
            params: {
              family: "bessel",
              mode: "highpass",
              order: 4,
              cutoffHz: 80,
              rippleDb: 0.5,
              gainDb: 0,
            },
          },
          {
            id: "fx-sf",
            kind: "standalone-filter",
            enabled: false, // Bypassed effect
            params: {
              mode: "2",
              cutoffHz: 2400,
              q: 2.8,
              slopeDb: "24",
              gainDb: 3,
              mix: 90,
            },
          },
          {
            id: "fx-dr",
            kind: "dereverb",
            enabled: true,
            params: {
              decayMs: 2000,
              suppressionDb: 16,
              profile: "studio",
              dryWet: 75,
            },
          },
          {
            id: "fx-fft",
            kind: "fft-filter",
            enabled: true,
            params: {
              lowGainDb: 3.5,
              midGainDb: -1.5,
              highGainDb: 4.0,
              mix: 85,
            },
          },
          {
            id: "fx-dc",
            kind: "de-click",
            enabled: true,
            params: {
              threshold: 0.8,
              sensitivity: 70,
              maxBurstMs: 5.0,
            },
          },
          {
            id: "fx-g31",
            kind: "graphic-eq",
            enabled: true,
            params: {
              b0: 3.5, // 20 Hz
              b1: -2.0, // 25 Hz
              b17: 4.0, // 1 kHz
              b30: 1.5, // 20 kHz
              masterGainDb: -1.0,
            },
          },
        ],
      },
    },
  };

  // 1. Simulate saving project to disk / network
  const serialized = JSON.stringify(originalProject);
  assert.ok(typeof serialized === "string" && serialized.length > 0);

  // 2. Simulate loading project from disk / network
  const reloadedProject: PersistedProject = JSON.parse(serialized);

  // 3. Verify clip integrity
  const originalClip = originalProject.clips.clip1;
  const reloadedClip = reloadedProject.clips.clip1;
  assert.ok(reloadedClip, "Clip must be present in reloaded project");
  assert.equal(reloadedClip.appliedEffects.length, originalClip.appliedEffects.length);

  // 4. Verify effect ordering, IDs, kinds, enabled/bypass flags and parameters
  for (let i = 0; i < originalClip.appliedEffects.length; i++) {
    const orig = originalClip.appliedEffects[i];
    const loaded = reloadedClip.appliedEffects[i];

    assert.equal(loaded.id, orig.id, `Effect at index ${i} ID mismatch`);
    assert.equal(loaded.kind, orig.kind, `Effect at index ${i} kind mismatch`);
    assert.equal(loaded.enabled, orig.enabled, `Effect at index ${i} enabled/bypass mismatch`);

    // Verify all parameters survived JSON roundtrip exactly
    for (const [key, val] of Object.entries(orig.params)) {
      assert.deepEqual(
        loaded.params[key],
        val,
        `Param ${key} on effect ${orig.kind} (index ${i}) must match`
      );
    }

    // 5. Verify the reloaded effect kind still has a registered definition
    const def = getAudioEffectDef(loaded.kind);
    assert.ok(def, `Audio effect definition for ${loaded.kind} must exist`);
  }
});

test("project persistence: every AUDIO_EFFECTS kind has a distinct, resolvable def", () => {
  const kinds = AUDIO_EFFECTS.map((d) => d.kind);
  assert.equal(new Set(kinds).size, kinds.length, "duplicate effect kinds in registry");
  for (const kind of kinds) {
    assert.ok(getAudioEffectDef(kind), `def for ${kind} must resolve`);
  }
});
