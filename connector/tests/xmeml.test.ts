import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { classify } from "../src/classifier/classifier.js";
import { buildXmeml } from "../src/writers/xmeml-writer.js";
import { buildSrt } from "../src/writers/srt-writer.js";
import type { ExportSnapshot } from "../src/types/snapshot.js";

function makeSnapshot(): ExportSnapshot {
  return {
    version: 2, evaluatorVersion: 1, sceneRevision: 1,
    id: "seq-1", name: "My Sequence", fps: 30, width: 1920, height: 1080,
    durationMs: 6000, startFrame: 0, endFrame: 180, totalFrames: 180,
    background: { type: "color", value: "#000" },
    tracks: [
      { id: "T1", type: "video", group: "video", name: "V1", order: 0, locked: false, muted: false, hidden: false, clipIds: ["C1", "C2"] },
      { id: "T2", type: "audio", group: "audio", name: "A1", order: 1, locked: false, muted: false, hidden: false, clipIds: [] },
    ],
    clips: [
      { id: "C1", type: "video", trackId: "T1", name: "a.mp4", display: { from: 0, to: 3000 }, trim: { from: 0, to: 3000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: { src: "a.mp4" }, appliedEffects: [], keyframeIds: [] },
      { id: "C2", type: "video", trackId: "T1", name: "b.mp4", display: { from: 3000, to: 6000 }, trim: { from: 500, to: 3500 }, transform: { x: 50, y: -20, scaleX: 1.1, scaleY: 1.1, rotate: 5, opacity: 0.8, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: { src: "b.mp4" }, appliedEffects: [{ id: "E1", kind: "brightness", params: { brightness: 10 }, enabled: true }], keyframeIds: [] },
    ],
    transitions: [
      { id: "TR1", kind: "fade", family: "dissolve", shader: "fade", outgoingClipId: "C1", incomingClipId: "C2", durationMs: 500, alignment: "center", easing: "linear", params: {}, resolvedControls: {}, reverse: false, placement: "BETWEEN" },
    ],
    keyframesByClip: {},
    fonts: [], globalGrading: { enabled: false, params: {} },
  };
}

describe("xmeml writer", () => {
  it("produces valid xmeml v5 with clipitems including transform", () => {
    const snap = makeSnapshot();
    const plan = classify(snap, { destination: "premiere" });
    const xml = buildXmeml(snap, plan);
    assert.ok(xml.startsWith('<?xml version="1.0"'));
    assert.ok(xml.includes("<xmeml version=\"5\">"));
    assert.ok(xml.includes("<sequence"));
    assert.ok(xml.includes('<clipitem id="C1"'));
    assert.ok(xml.includes('<clipitem id="C2"'));
    // Transform → Motion filter
    assert.ok(xml.includes("<name>Motion</name>"));
    // Opacity 0.8 → Opacity filter with 80
    assert.ok(xml.includes("<name>Opacity</name>") && xml.includes("<value>80</value>"));
    // Brightness effect → Brightness &amp; Contrast filter
    assert.ok(xml.includes("Brightness") && xml.includes("Contrast"));
    // Transition → Cross Dissolve
    assert.ok(xml.includes("Cross Dissolve"));
    // Duration = totalFrames
    assert.ok(xml.includes("<duration>180</duration>"));
  });

  it("baked clip is referenced via baked/ path", () => {
    const snap = makeSnapshot();
    // Add a text clip that will be baked
    snap.clips.push({
      id: "TX1", type: "text", trackId: "T1", name: "Title", display: { from: 1000, to: 2500 }, trim: { from: 0, to: 1500 },
      transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 },
      details: { text: "Hello" }, appliedEffects: [], keyframeIds: [],
    });
    snap.tracks[0].clipIds.push("TX1");
    const plan = classify(snap, { destination: "resolve" });
    const xml = buildXmeml(snap, plan);
    assert.ok(xml.includes("baked/R-"));
    assert.ok(xml.includes('<clipitem id="TX1"'));
  });
});

describe("srt writer", () => {
  it("produces srt from caption clips sorted by time", () => {
    const snap: ExportSnapshot = {
      version: 2, evaluatorVersion: 1, sceneRevision: 1, id: "p1", name: "P", fps: 30, width: 1920, height: 1080,
      durationMs: 5000, startFrame: 0, endFrame: 150, totalFrames: 150,
      background: { type: "color", value: "#000" },
      tracks: [{ id: "T1", type: "caption", group: "subtitle", name: "Subs", order: 0, locked: false, muted: false, hidden: false, clipIds: ["CAP1", "CAP2"] }],
      clips: [
        { id: "CAP2", type: "caption", trackId: "T1", name: "Second", display: { from: 2000, to: 3000 }, trim: { from: 0, to: 1000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: { text: "Second caption" }, appliedEffects: [], keyframeIds: [] },
        { id: "CAP1", type: "caption", trackId: "T1", name: "First", display: { from: 500, to: 1500 }, trim: { from: 0, to: 1000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: { text: "First caption" }, appliedEffects: [], keyframeIds: [] },
      ],
      transitions: [], keyframesByClip: {}, fonts: [], globalGrading: { enabled: false, params: {} },
    };
    const srt = buildSrt(snap);
    // Should be sorted: First (500ms) before Second (2000ms)
    const firstIdx = srt.indexOf("First caption");
    const secondIdx = srt.indexOf("Second caption");
    assert.ok(firstIdx < secondIdx);
    assert.ok(srt.includes("00:00:00,500 --> 00:00:01,500"));
    assert.ok(srt.includes("00:00:02,000 --> 00:00:03,000"));
  });

  it("returns empty string when no captions", () => {
    const snap: ExportSnapshot = {
      version: 2, evaluatorVersion: 1, sceneRevision: 1, id: "p1", name: "P", fps: 30, width: 1920, height: 1080,
      durationMs: 2000, startFrame: 0, endFrame: 60, totalFrames: 60,
      background: { type: "color", value: "#000" },
      tracks: [{ id: "T1", type: "video", group: "video", name: "V1", order: 0, locked: false, muted: false, hidden: false, clipIds: ["C1"] }],
      clips: [{ id: "C1", type: "video", trackId: "T1", name: "a.mp4", display: { from: 0, to: 2000 }, trim: { from: 0, to: 2000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [], keyframeIds: [] }],
      transitions: [], keyframesByClip: {}, fonts: [], globalGrading: { enabled: false, params: {} },
    };
    assert.equal(buildSrt(snap), "");
  });
});

describe("xmeml pixel aspect (D9)", () => {
  it("declares square by default and the sequence PAR when set", () => {
    const snap = makeSnapshot();
    const square = buildXmeml(snap, classify(snap, { destination: "premiere" }));
    assert.ok(square.includes("<anamorphic>FALSE</anamorphic><pixelaspectratio>square</pixelaspectratio>"));
    snap.pixelAspect = { num: 8, den: 9 };
    const par = buildXmeml(snap, classify(snap, { destination: "premiere" }));
    assert.ok(par.includes("<anamorphic>TRUE</anamorphic><pixelaspectratio>8:9</pixelaspectratio>"));
  });
});
