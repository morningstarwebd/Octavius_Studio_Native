import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { classify } from "../src/classifier/classifier.js";
import type { ExportSnapshot } from "../src/types/snapshot.js";

function makeSnapshot(overrides: Partial<ExportSnapshot> = {}): ExportSnapshot {
  const base: ExportSnapshot = {
    version: 2,
    evaluatorVersion: 1,
    sceneRevision: 1,
    id: "proj-1",
    name: "Test Project",
    fps: 30,
    width: 1920,
    height: 1080,
    durationMs: 10000,
    startFrame: 0,
    endFrame: 300,
    totalFrames: 300,
    background: { type: "color", value: "#000000" },
    tracks: [
      { id: "T1", type: "video", group: "video", name: "V1", order: 0, locked: false, muted: false, hidden: false, clipIds: ["C1"] },
      { id: "T2", type: "audio", group: "audio", name: "A1", order: 1, locked: false, muted: false, hidden: false, clipIds: ["C2"] },
    ],
    clips: [],
    transitions: [],
    keyframesByClip: {},
    fonts: [],
    globalGrading: { enabled: false, params: {} },
    ...overrides,
  };
  return base;
}

function plainVideoClip(id = "C1"): ExportSnapshot["clips"][number] {
  return {
    id,
    type: "video",
    trackId: "T1",
    name: "interview.mp4",
    display: { from: 0, to: 3000 },
    trim: { from: 0, to: 3000 },
    transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 },
    details: { src: "interview.mp4" },
    appliedEffects: [],
    keyframeIds: [],
  };
}

describe("classifier — basic", () => {
  it("plain video clip → NATIVE", () => {
    const snap = makeSnapshot({ clips: [plainVideoClip()] });
    const plan = classify(snap, { destination: "premiere" });
    const d = plan.objects.find((o) => o.objectId === "C1")!;
    assert.equal(d.transfer, "NATIVE");
    assert.equal(d.reason, "plain_clip");
  });

  it("video clip with transform → TRANSLATE", () => {
    const clip = { ...plainVideoClip(), transform: { ...plainVideoClip().transform, x: 100, scaleX: 1.2, scaleY: 1.2 } };
    const snap = makeSnapshot({ clips: [clip] });
    const plan = classify(snap, { destination: "resolve" });
    const d = plan.objects.find((o) => o.objectId === "C1")!;
    assert.equal(d.transfer, "TRANSLATE");
  });

  it("text clip → CLIP_BAKE with alpha", () => {
    const clip: ExportSnapshot["clips"][number] = {
      id: "TX1",
      type: "text",
      trackId: "T1",
      name: "Title",
      display: { from: 0, to: 2000 },
      trim: { from: 0, to: 2000 },
      transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 },
      details: { text: "Hello" },
      appliedEffects: [],
      keyframeIds: [],
    };
    const snap = makeSnapshot({ clips: [clip], tracks: [{ id: "T1", type: "text", group: "text", name: "T1", order: 0, locked: false, muted: false, hidden: false, clipIds: ["TX1"] }] });
    const plan = classify(snap, { destination: "premiere" });
    const d = plan.objects.find((o) => o.objectId === "TX1")!;
    assert.equal(d.transfer, "BAKE");
    assert.equal(d.bakeType, "CLIP_BAKE");
    // textPlans
    assert.equal(plan.textPlans.length, 1);
    assert.equal(plan.textPlans[0].representation, "baked");
  });

  it("caption clip → CLIP_BAKE with dual representation", () => {
    const clip: ExportSnapshot["clips"][number] = {
      id: "CAP1",
      type: "caption",
      trackId: "T1",
      name: "Caption 1",
      display: { from: 0, to: 1500 },
      trim: { from: 0, to: 1500 },
      transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 },
      details: { text: "Hello world", words: [{ word: "Hello", start: 0, end: 500 }, { word: "world", start: 500, end: 1000 }] },
      appliedEffects: [],
      keyframeIds: [],
    };
    const snap = makeSnapshot({ clips: [clip], tracks: [{ id: "T1", type: "caption", group: "subtitle", name: "Subs", order: 0, locked: false, muted: false, hidden: false, clipIds: ["CAP1"] }] });
    const plan = classify(snap, { destination: "premiere" });
    const d = plan.objects.find((o) => o.objectId === "CAP1")!;
    assert.equal(d.transfer, "BAKE");
    assert.equal(plan.textPlans[0].representation, "both");
    assert.ok(d.bakeGroupId);
  });

  it("unsupported effect → CLIP_BAKE", () => {
    const clip = {
      ...plainVideoClip(),
      appliedEffects: [{ id: "E1", kind: "glow", params: {}, enabled: true }],
    };
    const snap = makeSnapshot({ clips: [clip] });
    const plan = classify(snap, { destination: "premiere" });
    const d = plan.objects.find((o) => o.objectId === "C1")!;
    assert.equal(d.transfer, "BAKE");
    assert.ok(d.reason.includes("glow"));
  });

  it("translatable effect → TRANSLATE", () => {
    const clip = {
      ...plainVideoClip(),
      appliedEffects: [{ id: "E1", kind: "brightness", params: { brightness: 10 }, enabled: true }],
    };
    const snap = makeSnapshot({ clips: [clip] });
    const plan = classify(snap, { destination: "premiere" });
    const d = plan.objects.find((o) => o.objectId === "C1")!;
    assert.equal(d.transfer, "TRANSLATE");
  });

  it("overlapping baked clips share a bake group", () => {
    const c1: ExportSnapshot["clips"][number] = {
      id: "TX1", type: "text", trackId: "T1", name: "Title", display: { from: 0, to: 3000 }, trim: { from: 0, to: 3000 },
      transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 },
      details: {}, appliedEffects: [], keyframeIds: [],
    };
    const c2: ExportSnapshot["clips"][number] = {
      id: "ADJ1", type: "adjustment", trackId: "T1", name: "Adj", display: { from: 1000, to: 4000 }, trim: { from: 0, to: 3000 },
      transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 },
      details: {}, appliedEffects: [], keyframeIds: [],
    };
    const snap = makeSnapshot({ clips: [c1, c2], tracks: [{ id: "T1", type: "video", group: "video", name: "V1", order: 0, locked: false, muted: false, hidden: false, clipIds: ["TX1", "ADJ1"] }] });
    const plan = classify(snap, { destination: "resolve" });
    // Overlapping windows [0,3000] and [1000,4000] → one group
    assert.equal(plan.bakeGroups.length, 1);
    assert.equal(plan.objects.find((o) => o.objectId === "TX1")!.bakeGroupId, plan.objects.find((o) => o.objectId === "ADJ1")!.bakeGroupId);
  });

  it("translatable dissolve → TRANSLATE, shader transition → TRANSITION_BAKE", () => {
    const snap = makeSnapshot({
      clips: [plainVideoClip("C1"), { ...plainVideoClip("C2"), display: { from: 3000, to: 6000 } }],
      transitions: [
        { id: "T_diss", kind: "fade", family: "dissolve", shader: "fade", outgoingClipId: "C1", incomingClipId: "C2", durationMs: 500, alignment: "center", easing: "linear", params: {}, resolvedControls: {}, reverse: false, placement: "BETWEEN" },
        { id: "T_shader", kind: "fi-wipe", family: "fi-motion", shader: "fi-wipe", outgoingClipId: "C1", incomingClipId: "C2", durationMs: 800, alignment: "center", easing: "linear", params: {}, resolvedControls: {}, reverse: false, placement: "BETWEEN" },
      ],
    });
    const plan = classify(snap, { destination: "premiere" });
    assert.equal(plan.objects.find((o) => o.objectId === "T_diss")!.transfer, "TRANSLATE");
    const d2 = plan.objects.find((o) => o.objectId === "T_shader")!;
    assert.equal(d2.transfer, "BAKE");
    assert.equal(d2.bakeType, "TRANSITION_BAKE");
  });

  it("coverage invariant: every object has a decision", () => {
    const snap = makeSnapshot({ clips: [plainVideoClip("C1"), plainVideoClip("C2")], transitions: [{ id: "TR1", kind: "fade", family: "dissolve", shader: "fade", outgoingClipId: "C1", incomingClipId: "C2", durationMs: 300, alignment: "center", easing: "linear", params: {}, resolvedControls: {}, reverse: false }] });
    const plan = classify(snap, { destination: "premiere" });
    assert.equal(plan.objects.length, 3);
    assert.equal(plan.summary.total, 3);
  });
});
