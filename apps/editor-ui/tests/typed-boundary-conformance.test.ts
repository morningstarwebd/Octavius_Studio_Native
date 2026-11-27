/**
 * Stage 4 cross-language conformance (shared fixture with the Rust test
 * `stage4_cross_language_typed_conformance`):
 * editor snapshot → TS native-wire conversion → Rust deserialization/evaluation
 * → connector bake, with scalar + boolean keys and a nonzero display origin.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { convertSnapshot } from "../src/features/editor/render/native-export-adapter/part_02";
import { buildPrunedSnapshot } from "../../../connector/src/package/bake-helpers";

const FIXTURE = new URL(
  "../../../rust/export/tests/fixtures/typed-boundary-snapshot.json",
  import.meta.url,
);

function editorSnapshot(): any {
  const raw: any = JSON.parse(readFileSync(FIXTURE, "utf8"));
  return {
    ...raw,
    evaluatorVersion: raw.evaluator_version,
    sceneRevision: raw.scene_revision,
    durationMs: raw.duration_ms,
    startFrame: raw.start_frame,
    endFrame: raw.end_frame,
    totalFrames: raw.total_frames,
    master_volume: raw.master_volume,
    tracks: raw.tracks.map((t: any) => ({ ...t, clipIds: t.clip_ids })),
    clips: raw.clips.map((c: any) => ({ ...c, trackId: c.track_id })),
    keyframesByClip: Object.fromEntries(
      Object.entries(raw.keyframes_by_clip).map(([clipId, tracks]: [string, any]) => [
        clipId,
        Object.fromEntries(
          Object.entries(tracks).map(([property, t]: [string, any]) => [
            property,
            {
              property: t.property,
              defaultValue: t.default_value,
              valueTypeName: t.valueTypeName,
              keyframes: t.keyframes,
            },
          ]),
        ),
      ]),
    ),
  };
}

test("convertSnapshot emits a Rust-deserializable numeric projection and keeps typed payloads", () => {
  const native: any = convertSnapshot(editorSnapshot());
  assert.equal(native.version, 2);
  const tracks = native.keyframes_by_clip["clip-1"];
  // Scalar projection is derived from typedValue (authored `value` is 0).
  assert.equal(tracks.x.keyframes[0].value, 100);
  assert.equal(tracks.x.keyframes[1].value, 300);
  assert.deepEqual(tracks.x.keyframes[0].typedValue, { type: "number", data: 100 });
  assert.equal(tracks.opacity.value_type_name, "boolean");
  assert.deepEqual(tracks.opacity.keyframes[0].typedValue, { type: "bool", data: false });
});

test("color typed payload survives the native boundary without zeroing", () => {
  const native: any = convertSnapshot({
    ...editorSnapshot(),
    keyframesByClip: {
      "clip-1": {
        "effect.tint.color": {
          property: "effect.tint.color",
          defaultValue: 0,
          valueTypeName: "color",
          keyframes: [{
            id: "c1", time: 0, value: "#336699", interpolation: "linear",
            typedValue: { type: "color", data: [0.2, 0.4, 0.6, 1] },
          }],
        },
      },
    },
  });
  const track = native.keyframes_by_clip["clip-1"]["effect.tint.color"];
  const key = track.keyframes[0];
  assert.equal(track.value_type_name, "color");
  assert.deepEqual(key.typedValue, { type: "color", data: [0.2, 0.4, 0.6, 1] });
  // Rust validation rejects non-numeric domains on numeric properties rather
  // than rendering a fabricated number (covered by the Rust validation test).
});

test("connector bake copies clip-local keyframe times verbatim (A-04)", () => {
  const snapshot = editorSnapshot();
  const pruned: any = buildPrunedSnapshot(snapshot, {
    id: "bake-1",
    bakeType: "CLIP_BAKE",
    clipIds: ["clip-1"],
    transitionIds: [],
    windowMs: [10000, 12000],
    handles: 0,
    alpha: true,
    reasons: [],
  });
  assert.equal(pruned.clips[0].display.from, 0);
  assert.deepEqual(
    pruned.keyframesByClip["clip-1"].x.keyframes.map((k: any) => k.time),
    [0, 1000],
  );
});
