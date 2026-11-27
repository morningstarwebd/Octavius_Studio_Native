import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { buildPrunedSnapshot, validateBakeIsolation } from "../src/package/bake-helpers.js";
import type { ExportSnapshot } from "../src/types/snapshot.js";
import type { BakeGroup } from "../src/types/transfer-plan.js";

function snap(): ExportSnapshot {
  return {
    version: 2, evaluatorVersion: 1, sceneRevision: 1,
    id: "seq-1", name: "BakeTest", fps: 30, width: 1920, height: 1080,
    durationMs: 10000, startFrame: 0, endFrame: 300, totalFrames: 300,
    background: { type: "color", value: "#000000" },
    tracks: [
      { id: "T1", type: "video", group: "video", name: "V1", order: 0, locked: false, muted: false, hidden: false, clipIds: ["C1"] },
      { id: "T2", type: "text", group: "text", name: "Titles", order: 1, locked: false, muted: false, hidden: false, clipIds: ["TX1"] },
      { id: "T3", type: "video", group: "video", name: "V2", order: 2, locked: false, muted: false, hidden: false, clipIds: ["C2"] },
    ],
    clips: [
      { id: "C1", type: "video", trackId: "T1", name: "footage.mp4", display: { from: 0, to: 10000 }, trim: { from: 0, to: 10000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [], keyframeIds: [] },
      { id: "TX1", type: "text", trackId: "T2", name: "Title", display: { from: 1000, to: 3000 }, trim: { from: 0, to: 2000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: { text: "Hello" }, appliedEffects: [], keyframeIds: [] },
      { id: "C2", type: "video", trackId: "T3", name: "broll.mp4", display: { from: 3000, to: 6000 }, trim: { from: 0, to: 3000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [], keyframeIds: [] },
    ],
    transitions: [],
    keyframesByClip: {},
    fonts: [], globalGrading: { enabled: false, params: {} },
  };
}

describe("bake-helpers — isolation", () => {
  it("pruned snapshot contains only bake group clips (not underlying V1)", () => {
    const s = snap();
    const group: BakeGroup = { id: "R-001", bakeType: "CLIP_BAKE", clipIds: ["TX1"], transitionIds: [], windowMs: [1000, 3000], handles: 24, alpha: true, reasons: ["text_no_xmeml"] };
    const pruned = buildPrunedSnapshot(s, group);
    assert.equal(pruned.clips.length, 1);
    assert.equal(pruned.clips[0].id, "TX1");
    // V1 footage must NOT be flattened into the bake
    assert.ok(!pruned.clips.some(c => c.id === "C1"), "must not bake underlying V1");
    assert.equal(pruned.tracks.length, 1);
    assert.equal(pruned.tracks[0].id, "T2");
  });

  it("rebase display times to window start and handle expansion", () => {
    const s = snap();
    const group: BakeGroup = { id: "R-002", bakeType: "CLIP_BAKE", clipIds: ["TX1"], transitionIds: [], windowMs: [1000, 3000], handles: 0, alpha: true, reasons: [] };
    const pruned = buildPrunedSnapshot(s, group);
    // Original TX1 display 1000-3000, window 1000-3000 → rebased 0-2000
    assert.equal(pruned.clips[0].display.from, 0);
    assert.equal(pruned.clips[0].display.to, 2000);
    assert.equal(pruned.durationMs, 2000);
    assert.equal(pruned.startFrame, 0);
  });

  it("transparent background when alpha=true", () => {
    const s = snap();
    const group: BakeGroup = { id: "R-003", bakeType: "CLIP_BAKE", clipIds: ["TX1"], transitionIds: [], windowMs: [1000, 3000], handles: 0, alpha: true, reasons: [] };
    const pruned = buildPrunedSnapshot(s, group);
    assert.equal(pruned.background.value, "transparent");
    const groupOpaque: BakeGroup = { ...group, id: "R-004", alpha: false };
    const prunedOpaque = buildPrunedSnapshot(s, groupOpaque);
    assert.notEqual(prunedOpaque.background.value, "transparent");
  });

  it("handles expand window", () => {
    const s = snap();
    // 30fps, 24 handles = 800ms each side
    const group: BakeGroup = { id: "R-005", bakeType: "CLIP_BAKE", clipIds: ["TX1"], transitionIds: [], windowMs: [1000, 3000], handles: 24, alpha: true, reasons: [] };
    const pruned = buildPrunedSnapshot(s, group);
    // window 1000-3000 expanded by 800ms → 200-3800
    assert.equal(pruned.durationMs, 3600);
  });

  it("FULL_COMPOSITE_BAKE warning for non-overlapping clips", () => {
    const s = snap();
    const group: BakeGroup = { id: "R-006", bakeType: "FULL_COMPOSITE_BAKE", clipIds: ["TX1", "C2"], transitionIds: [], windowMs: [1000, 6000], handles: 0, alpha: false, reasons: [] };
    // TX1 1000-3000, C2 3000-6000 → adjacent but not overlapping → should warn
    const warn = validateBakeIsolation(s, group);
    assert.ok(warn?.includes("non-overlapping"));
    const okGroup: BakeGroup = { ...group, clipIds: ["TX1"] };
    assert.equal(validateBakeIsolation(s, okGroup), null);
  });

  it("rebases keyframe times into the bake window", () => {
    const s = snap();
    s.keyframesByClip.TX1 = {
      opacity: {
        property: "opacity",
        defaultValue: 100,
        keyframes: [
          { id: "k1", time: 1200, value: 0, interpolation: "linear" },
          { id: "k2", time: 2600, value: 100, interpolation: "preset", presetId: "easeOut" },
        ],
      },
    };
    const group: BakeGroup = { id: "R-007", bakeType: "CLIP_BAKE", clipIds: ["TX1"], transitionIds: [], windowMs: [1000, 3000], handles: 0, alpha: true, reasons: [] };
    const pruned = buildPrunedSnapshot(s, group);
    const keys = pruned.keyframesByClip.TX1.opacity.keyframes;
    // A-04: keyframe times are clip-local; display rebasing already shifted
    // the domain, so the keys must keep their original local times.
    assert.deepEqual(keys.map((k) => k.time), [1200, 2600]);
    assert.equal(keys[1].presetId, "easeOut");
  });
});
