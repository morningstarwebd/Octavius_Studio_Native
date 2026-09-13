import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { classify } from "../src/classifier/classifier.js";
import { buildManifest } from "../src/writers/manifest-writer.js";
import { buildPackage } from "../src/package/package-builder.js";
import type { ExportSnapshot } from "../src/types/snapshot.js";

function makeSnapshot(): ExportSnapshot {
  return {
    version: 2,
    evaluatorVersion: 1,
    sceneRevision: 1,
    id: "proj-123",
    name: "Demo",
    fps: 30,
    width: 1920,
    height: 1080,
    durationMs: 5000,
    startFrame: 0,
    endFrame: 150,
    totalFrames: 150,
    background: { type: "color", value: "#000" },
    tracks: [
      { id: "T1", type: "video", group: "video", name: "V1", order: 0, locked: false, muted: false, hidden: false, clipIds: ["C1"] },
      { id: "T2", type: "caption", group: "subtitle", name: "Subs", order: 1, locked: false, muted: false, hidden: false, clipIds: ["CAP1"] },
    ],
    clips: [
      {
        id: "C1", type: "video", trackId: "T1", name: "clip.mp4", display: { from: 0, to: 3000 }, trim: { from: 0, to: 3000 },
        transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 },
        details: { src: "clip.mp4", assetRef: "sha256:abc123def4567890abc123def4567890abc123def4567890abc123def4567890" },
        appliedEffects: [], keyframeIds: [],
      },
      {
        id: "CAP1", type: "caption", trackId: "T2", name: "Caption", display: { from: 500, to: 2500 }, trim: { from: 0, to: 2000 },
        transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 },
        details: { text: "Hello world" }, appliedEffects: [], keyframeIds: [],
      },
    ],
    transitions: [],
    keyframesByClip: {},
    fonts: [],
    globalGrading: { enabled: false, params: {} },
  };
}

describe("manifest", () => {
  it("buildManifest produces valid schema", () => {
    const snap = makeSnapshot();
    const plan = classify(snap, { destination: "premiere" });
    const manifest = buildManifest(snap, plan);
    assert.equal(manifest.connector.schema, "connector.manifest/1");
    assert.equal(manifest.timeline.projectId, "proj-123");
    assert.equal(manifest.media.length, 1);
    assert.equal(manifest.media[0].mediaId, "sha256:abc123def4567890abc123def4567890abc123def4567890abc123def4567890");
    assert.equal(manifest.summary.total, 2);
    assert.ok(manifest.bakes.length >= 1); // caption is baked
  });

  it("buildPackage returns file map with project.xml + manifest.json", () => {
    const snap = makeSnapshot();
    const plan = classify(snap, { destination: "resolve" });
    const pkg = buildPackage(snap, plan);
    assert.ok(pkg.files.some((f) => f.path === "project.xml"));
    assert.ok(pkg.files.some((f) => f.path === "manifest.json"));
    assert.ok(pkg.files.some((f) => f.path === "captions.srt"));
    assert.ok(pkg.xmeml.includes("<xmeml"));
    assert.ok(pkg.srt.includes("Hello world"));
    assert.ok(pkg.rootName.length > 0);
  });
});
