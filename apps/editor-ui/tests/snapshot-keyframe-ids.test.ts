import { describe, it } from "vitest";
import { strict as assert } from "node:assert";
import { createExportSnapshot } from "../src/features/editor/render/export/snapshot";
import type { Project } from "../src/features/editor/engine/engine-core";

/** Minimal project with one video clip; keyframeIds intentionally omitted. */
function projectWithClip(keyframeIds: unknown, omit = false): Project {
  const clip: Record<string, unknown> = {
    id: "c1",
    name: "clip",
    type: "video",
    trackId: "t1",
    display: { from: 0, to: 1000 },
    trim: { from: 0, to: 1000 },
    transform: {},
    details: { src: "video://test.mp4" },
    appliedEffects: [],
    sourceFps: 30,
    sourceDuration: 1,
    isMerged: false,
  };
  if (!omit) clip.keyframeIds = keyframeIds;
  return {
    id: "p1",
    rootSequenceId: "s1",
    sequences: {
      s1: {
        id: "s1",
        name: "seq",
        fps: 30,
        duration: 1000,
        canvas: { width: 1280, height: 720 },
        trackIds: ["t1"],
      },
    },
    tracks: {
      t1: { id: "t1", name: "V1", type: "video", group: "video", order: 0, clipIds: ["c1"], hidden: false, locked: false, muted: false },
    },
    clips: { c1: clip },
    transitions: {},
    keyframesByClip: {},
    fonts: [],
    ui: {},
    background: { type: "color", value: "#000000" },
    globalGrading: {},
  } as unknown as Project;
}

describe("export snapshot keyframeIds", () => {
  it("treats a missing keyframeIds projection as empty (legacy projects)", () => {
    const snap = createExportSnapshot(projectWithClip(undefined, true));
    assert.deepEqual(snap.clips[0].keyframeIds, []);
  });

  it("copies a real id array without mutating the source", () => {
    const snap = createExportSnapshot(projectWithClip(["k1", "k2"]));
    assert.deepEqual(snap.clips[0].keyframeIds, ["k1", "k2"]);
  });

  it("fails closed on a malformed keyframeIds value", () => {
    assert.throws(
      () => createExportSnapshot(projectWithClip({ k1: true })),
      /clip c1 has non-array keyframeIds/,
    );
  });
});
