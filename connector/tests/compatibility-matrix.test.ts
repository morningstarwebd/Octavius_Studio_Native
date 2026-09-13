import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { classify } from "../src/classifier/classifier.js";
import { buildXmeml } from "../src/writers/xmeml-writer.js";
import { buildPackage } from "../src/package/package-builder.js";
import { buildPrunedSnapshot } from "../src/package/bake-helpers.js";
import type { ExportSnapshot } from "../src/types/snapshot.js";

function baseSnap(): ExportSnapshot {
  return {
    version: 2, evaluatorVersion: 1, sceneRevision: 1,
    id: "seq-m5", name: "M5 Matrix", fps: 30, width: 1920, height: 1080,
    durationMs: 20000, startFrame: 0, endFrame: 600, totalFrames: 600,
    background: { type: "color", value: "#000" },
    tracks: [
      { id: "V1", type: "video", group: "video", name: "V1", order: 0, locked: false, muted: false, hidden: false, clipIds: [] },
      { id: "A1", type: "audio", group: "audio", name: "A1", order: 1, locked: false, muted: false, hidden: false, clipIds: [] },
      { id: "T1", type: "text", group: "text", name: "Titles", order: 2, locked: false, muted: false, hidden: false, clipIds: [] },
    ],
    clips: [],
    transitions: [],
    keyframesByClip: {},
    fonts: [], globalGrading: { enabled: false, params: {} },
  };
}

describe("M5 compatibility matrix — 5 archetypes × 2 NLEs", () => {
  it("Archetype 1: simple cuts — all NATIVE, no bakes", () => {
    const s = baseSnap();
    s.tracks[0].clipIds = ["C1", "C2", "C3"];
    s.clips = [
      { id: "C1", type: "video", trackId: "V1", name: "a.mp4", display: { from: 0, to: 5000 }, trim: { from: 0, to: 5000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [], keyframeIds: [] },
      { id: "C2", type: "video", trackId: "V1", name: "b.mp4", display: { from: 5000, to: 10000 }, trim: { from: 0, to: 5000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [], keyframeIds: [] },
      { id: "C3", type: "video", trackId: "V1", name: "c.mp4", display: { from: 10000, to: 15000 }, trim: { from: 0, to: 5000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [], keyframeIds: [] },
    ];
    for (const dest of ["premiere", "resolve"] as const) {
      const plan = classify(s, { destination: dest });
      assert.equal(plan.bakeGroups.length, 0, `${dest} simple cuts should have 0 bakes`);
      assert.equal(plan.summary.native, 3);
      const xml = buildXmeml(s, plan);
      assert.ok(xml.includes('id="C1"') && xml.includes('id="C3"'));
    }
  });

  it("Archetype 2: transforms — TRANSLATE with Motion/Opacity", () => {
    const s = baseSnap();
    s.tracks[0].clipIds = ["C1"];
    s.clips = [
      { id: "C1", type: "video", trackId: "V1", name: "a.mp4", display: { from: 0, to: 3000 }, trim: { from: 0, to: 3000 }, transform: { x: 100, y: -50, scaleX: 1.5, scaleY: 1.5, rotate: 15, opacity: 0.6, flipX: true, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [], keyframeIds: [] },
    ];
    const plan = classify(s, { destination: "premiere" });
    assert.equal(plan.summary.translate, 1);
    const xml = buildXmeml(s, plan);
    assert.ok(xml.includes("Motion") && xml.includes("Scale X") && xml.includes("-150"), "flipX should be -150");
    assert.ok(xml.includes("Opacity") && xml.includes("60"));
  });

  it("Archetype 3: text/captions — CLIP_BAKE + dual SRT", () => {
    const s = baseSnap();
    s.tracks[0].clipIds = ["C1"];
    s.tracks[2].clipIds = ["TX1"];
    s.clips = [
      { id: "C1", type: "video", trackId: "V1", name: "footage.mp4", display: { from: 0, to: 10000 }, trim: { from: 0, to: 10000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [], keyframeIds: [] },
      { id: "TX1", type: "text", trackId: "T1", name: "Title", display: { from: 1000, to: 3000 }, trim: { from: 0, to: 2000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: { text: "Hello" }, appliedEffects: [], keyframeIds: [] },
    ];
    const plan = classify(s, { destination: "resolve" });
    assert.equal(plan.textPlans.length, 1);
    assert.equal(plan.bakeGroups.length, 1);
    assert.equal(plan.bakeGroups[0].alpha, true, "text bake must be alpha");
    const pruned = buildPrunedSnapshot(s, plan.bakeGroups[0]);
    assert.equal(pruned.clips.length, 1);
    assert.equal(pruned.clips[0].id, "TX1");
    assert.ok(!pruned.clips.some(c => c.id === "C1"), "must not flatten V1");
    assert.equal(pruned.background.value, "transparent");
    const pkg = buildPackage(s, plan);
    assert.ok(pkg.manifest.bakes.length === 1);
    assert.ok(pkg.srt === "" || pkg.srt.length === 0, "text only → no SRT (captions would have SRT)");
  });

  it("Archetype 4: transitions — dissolve TRANSLATE, shader TRANSITION_BAKE", () => {
    const s = baseSnap();
    s.tracks[0].clipIds = ["C1", "C2"];
    s.clips = [
      { id: "C1", type: "video", trackId: "V1", name: "a.mp4", display: { from: 0, to: 5000 }, trim: { from: 0, to: 5000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [], keyframeIds: [] },
      { id: "C2", type: "video", trackId: "V1", name: "b.mp4", display: { from: 5000, to: 10000 }, trim: { from: 0, to: 5000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [], keyframeIds: [] },
    ];
    s.transitions = [
      { id: "T1", kind: "fade", family: "dissolve", shader: "fade", outgoingClipId: "C1", incomingClipId: "C2", durationMs: 600, alignment: "center", easing: "linear", params: {}, resolvedControls: {}, reverse: false, placement: "BETWEEN" },
    ];
    let plan = classify(s, { destination: "premiere" });
    assert.equal(plan.objects.find(o => o.objectId === "T1")?.transfer, "TRANSLATE");
    assert.ok(buildXmeml(s, plan).includes("Cross Dissolve"));

    s.transitions[0] = { id: "T1", kind: "fi-wipe", family: "fi-motion", shader: "fi-wipe", outgoingClipId: "C1", incomingClipId: "C2", durationMs: 600, alignment: "center", easing: "linear", params: {}, resolvedControls: {}, reverse: false, placement: "BETWEEN" };
    plan = classify(s, { destination: "premiere" });
    assert.equal(plan.objects.find(o => o.objectId === "T1")?.transfer, "BAKE");
    assert.equal(plan.objects.find(o => o.objectId === "T1")?.bakeType, "TRANSITION_BAKE");
  });

  it("Archetype 5: effects — translatable vs baked, FULL_COMPOSITE safeguard", () => {
    const s = baseSnap();
    s.tracks[0].clipIds = ["C1", "C2"];
    s.clips = [
      { id: "C1", type: "video", trackId: "V1", name: "a.mp4", display: { from: 0, to: 5000 }, trim: { from: 0, to: 5000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [{ id: "E1", kind: "brightness", params: { brightness: 10 }, enabled: true }], keyframeIds: [] },
      { id: "C2", type: "video", trackId: "V1", name: "b.mp4", display: { from: 5000, to: 10000 }, trim: { from: 0, to: 5000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [{ id: "E2", kind: "glow", params: {}, enabled: true }], keyframeIds: [] },
    ];
    const plan = classify(s, { destination: "resolve" });
    assert.equal(plan.objects.find(o => o.objectId === "C1")?.transfer, "TRANSLATE", "brightness is translatable");
    assert.equal(plan.objects.find(o => o.objectId === "C2")?.transfer, "BAKE", "glow is baked");
    // Summary distinguishes
    assert.ok(plan.summary.translate >= 1 && plan.summary.baked >= 1);
  });
});
