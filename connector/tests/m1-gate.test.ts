import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { classify } from "../src/classifier/classifier.js";
import { buildXmeml } from "../src/writers/xmeml-writer.js";
import { msToFrames } from "../src/utils/time.js";
import type { ExportSnapshot } from "../src/types/snapshot.js";

function snap(over: Partial<ExportSnapshot>): ExportSnapshot {
  return {
    version: 2, evaluatorVersion: 1, sceneRevision: 1,
    id: "seq-1", name: "Gate", fps: 30, width: 1920, height: 1080,
    durationMs: 10000, startFrame: 0, endFrame: 300, totalFrames: 300,
    background: { type: "color", value: "#000" },
    tracks: [],
    clips: [],
    transitions: [],
    keyframesByClip: {},
    fonts: [], globalGrading: { enabled: false, params: {} },
    ...over,
  };
}

describe("M1 hard gate — frame rounding & NTSC", () => {
  it("NTSC 23.976 → timebase 24 ntsc TRUE", () => {
    const s = snap({ fps: 23.976, tracks: [{ id: "T1", type: "video", group: "video", name: "V1", order: 0, locked: false, muted: false, hidden: false, clipIds: ["C1"] }], clips: [{ id: "C1", type: "video", trackId: "T1", name: "a.mp4", display: { from: 0, to: 1000 }, trim: { from: 0, to: 1000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [], keyframeIds: [] }] });
    const plan = classify(s, { destination: "premiere" });
    const xml = buildXmeml(s, plan);
    assert.ok(xml.includes("<timebase>24</timebase><ntsc>TRUE</ntsc>"), "23.976 must map to 24 TRUE");
    // 1000ms at 23.976 → 24 frames
    assert.equal(msToFrames(1000, 23.976), 24);
  });

  it("NTSC 29.97 → timebase 30 ntsc TRUE, 30 → FALSE", () => {
    for (const [fps, tb, ntsc] of [[29.97, 30, "TRUE"], [30, 30, "FALSE"]] as const) {
      const s = snap({ fps, tracks: [{ id: "T1", type: "video", group: "video", name: "V1", order: 0, locked: false, muted: false, hidden: false, clipIds: ["C1"] }], clips: [{ id: "C1", type: "video", trackId: "T1", name: "a.mp4", display: { from: 0, to: 1000 }, trim: { from: 0, to: 1000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [], keyframeIds: [] }] });
      const xml = buildXmeml(s, classify(s, { destination: "resolve" }));
      assert.ok(xml.includes(`<timebase>${tb}</timebase><ntsc>${ntsc}</ntsc>`));
    }
  });

  it("NTSC 59.94 → timebase 60 ntsc TRUE (Phase 4 D7)", () => {
    const s = snap({ fps: 59.94, tracks: [{ id: "T1", type: "video", group: "video", name: "V1", order: 0, locked: false, muted: false, hidden: false, clipIds: ["C1"] }], clips: [{ id: "C1", type: "video", trackId: "T1", name: "a.mp4", display: { from: 0, to: 1000 }, trim: { from: 0, to: 1000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [], keyframeIds: [] }] });
    const xml = buildXmeml(s, classify(s, { destination: "premiere" }));
    assert.ok(xml.includes("<timebase>60</timebase><ntsc>TRUE</ntsc>"), "59.94 must map to 60 TRUE");
  });

  it("ms→frames rounding is Math.round", () => {
    assert.equal(msToFrames(16, 30), 0); // 0.48 →0
    assert.equal(msToFrames(17, 30), 1); // 0.51 →1
    assert.equal(msToFrames(33, 30), 1);
    assert.equal(msToFrames(34, 30), 1);
    assert.equal(msToFrames(50, 30), 2);
  });
});

describe("M1 hard gate — source/timeline in/out", () => {
  it("in/out = trim frames, start/end = display frames, file duration >= out", () => {
    const s = snap({
      fps: 30,
      tracks: [{ id: "T1", type: "video", group: "video", name: "V1", order: 0, locked: false, muted: false, hidden: false, clipIds: ["C1"] }],
      clips: [{ id: "C1", type: "video", trackId: "T1", name: "clip.mp4", display: { from: 1000, to: 4000 }, trim: { from: 500, to: 3500 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [], keyframeIds: [], sourceDuration: 10 }],
    });
    const xml = buildXmeml(s, classify(s, { destination: "premiere" }));
    // display 1000→3000ms =30→120f, trimmed 500→3500ms =15→105f
    assert.ok(xml.includes("<start>30</start><end>120</end>"));
    assert.ok(xml.includes("<in>15</in><out>105</out>"));
    // file duration = sourceDuration 10s =300f
    assert.ok(xml.includes("<duration>300</duration>"), "file duration should be 300");
  });

  it("missing sourceDuration → file duration estimated as trim.to and >= out", () => {
    const s = snap({
      fps: 30,
      tracks: [{ id: "T1", type: "video", group: "video", name: "V1", order: 0, locked: false, muted: false, hidden: false, clipIds: ["C1"] }],
      clips: [{ id: "C1", type: "video", trackId: "T1", name: "clip.mp4", display: { from: 0, to: 2000 }, trim: { from: 100, to: 2100 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [], keyframeIds: [] }],
    });
    const xml = buildXmeml(s, classify(s, { destination: "resolve" }));
    // trim.to 2100ms →63f, so file duration >=63
    const m = xml.match(/<file[^>]*>[\s\S]*?<duration>(\d+)<\/duration>/);
    assert.ok(m, "file element found");
    const fileDur = Number(m![1]);
    assert.ok(fileDur >= 63, `fileDur ${fileDur} >= 63`);
  });
});

describe("M1 hard gate — track ordering", () => {
  it("tracks sorted by order, video vs audio split", () => {
    const s = snap({
      tracks: [
        { id: "T3", type: "video", group: "video", name: "V2", order: 2, locked: false, muted: false, hidden: false, clipIds: ["C3"] },
        { id: "T1", type: "video", group: "video", name: "V1", order: 0, locked: false, muted: false, hidden: false, clipIds: ["C1"] },
        { id: "T2", type: "audio", group: "audio", name: "A1", order: 1, locked: false, muted: false, hidden: false, clipIds: ["A1"] },
      ],
      clips: [
        { id: "C1", type: "video", trackId: "T1", name: "a.mp4", display: { from: 0, to: 1000 }, trim: { from: 0, to: 1000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [], keyframeIds: [] },
        { id: "A1", type: "audio", trackId: "T2", name: "a.wav", display: { from: 0, to: 1000 }, trim: { from: 0, to: 1000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [], keyframeIds: [] },
        { id: "C3", type: "video", trackId: "T3", name: "b.mp4", display: { from: 0, to: 1000 }, trim: { from: 0, to: 1000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [], keyframeIds: [] },
      ],
    });
    const xml = buildXmeml(s, classify(s, { destination: "premiere" }));
    // Video tracks should be V1 then V2, audio separate
    const v1Idx = xml.indexOf('id="C1"');
    const v2Idx = xml.indexOf('id="C3"');
    assert.ok(v1Idx < v2Idx, "V1 before V2");
    assert.ok(xml.includes('<mediatype>audio</mediatype>'), "audio mediatype present");
  });
});

describe("M1 hard gate — A/V links with correct namespace", () => {
  it("linked video+audio share linkGroupId → correct trackindex per mediatype", () => {
    const s = snap({
      tracks: [
        { id: "VT1", type: "video", group: "video", name: "V1", order: 0, locked: false, muted: false, hidden: false, clipIds: ["V1"] },
        { id: "AT1", type: "audio", group: "audio", name: "A1", order: 1, locked: false, muted: false, hidden: false, clipIds: ["A1"] },
        { id: "AT2", type: "audio", group: "audio", name: "A2", order: 2, locked: false, muted: false, hidden: false, clipIds: [] },
      ],
      clips: [
        { id: "V1", type: "video", trackId: "VT1", name: "vid.mp4", display: { from: 0, to: 2000 }, trim: { from: 0, to: 2000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [], keyframeIds: [], linkGroupId: "LG1" } as unknown as ExportSnapshot["clips"][number],
        { id: "A1", type: "audio", trackId: "AT1", name: "aud.wav", display: { from: 0, to: 2000 }, trim: { from: 0, to: 2000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [], keyframeIds: [], linkGroupId: "LG1" } as unknown as ExportSnapshot["clips"][number],
      ],
    });
    const xml = buildXmeml(s, classify(s, { destination: "resolve" }));
    // V1 should link to A1 with audio trackindex 1 (first audio), not 2 (overall)
    assert.ok(xml.includes("<linkclipref>A1</linkclipref>"));
    assert.ok(xml.includes("<mediatype>audio</mediatype><trackindex>1</trackindex>"), "audio link must be trackindex 1 in audio namespace");
  });
});

describe("M1 hard gate — transforms & flip", () => {
  it("flipX negates scaleX", () => {
    const s = snap({
      tracks: [{ id: "T1", type: "video", group: "video", name: "V1", order: 0, locked: false, muted: false, hidden: false, clipIds: ["C1"] }],
      clips: [{ id: "C1", type: "video", trackId: "T1", name: "a.mp4", display: { from: 0, to: 1000 }, trim: { from: 0, to: 1000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: true, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [], keyframeIds: [] }],
    });
    const xml = buildXmeml(s, classify(s, { destination: "premiere" }));
    // flipX → Scale X -100
    assert.ok(xml.includes("Scale X") && xml.includes("-100"), "flipX should emit -100");
  });

  it("file dimensions match snapshot, not hardcoded 1920", () => {
    const s = snap({ width: 1280, height: 720, tracks: [{ id: "T1", type: "video", group: "video", name: "V1", order: 0, locked: false, muted: false, hidden: false, clipIds: ["C1"] }], clips: [{ id: "C1", type: "video", trackId: "T1", name: "a.mp4", display: { from: 0, to: 1000 }, trim: { from: 0, to: 1000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [], keyframeIds: [] }] });
    const xml = buildXmeml(s, classify(s, { destination: "premiere" }));
    assert.ok(xml.includes("<width>1280</width><height>720</height>"));
  });
});

describe("M1 hard gate — transition placement & pathurl", () => {
  it("center/start/end alignments produce correct start/end", () => {
    const base = snap({
      tracks: [{ id: "T1", type: "video", group: "video", name: "V1", order: 0, locked: false, muted: false, hidden: false, clipIds: ["C1", "C2"] }],
      clips: [
        { id: "C1", type: "video", trackId: "T1", name: "a.mp4", display: { from: 0, to: 3000 }, trim: { from: 0, to: 3000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [], keyframeIds: [] },
        { id: "C2", type: "video", trackId: "T1", name: "b.mp4", display: { from: 3000, to: 6000 }, trim: { from: 0, to: 3000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [], keyframeIds: [] },
      ],
      transitions: [],
    });
    // center 600ms at cut 3000ms → 82/98 at 30fps (half 9)
    const sCenter = { ...base, transitions: [{ id: "T1", kind: "fade", family: "dissolve", shader: "fade", outgoingClipId: "C1", incomingClipId: "C2", durationMs: 600, alignment: "center" as const, easing: "linear" as const, params: {}, resolvedControls: {}, reverse: false, placement: "BETWEEN" as const }] };
    let xml = buildXmeml(sCenter, classify(sCenter, { destination: "premiere" }));
    assert.ok(xml.includes("<transitionitem>") && xml.includes("<alignment>center</alignment>"));

    const sStart = { ...base, transitions: [{ id: "T1", kind: "fade", family: "dissolve", shader: "fade", outgoingClipId: "C1", incomingClipId: "C2", durationMs: 600, alignment: "start" as const, easing: "linear" as const, params: {}, resolvedControls: {}, reverse: false, placement: "BETWEEN" as const }] };
    xml = buildXmeml(sStart, classify(sStart, { destination: "premiere" }));
    // start: [90,108] at 30fps (cut 90)
    assert.ok(xml.includes("<start>90</start><end>108</end>"));

    const sEnd = { ...base, transitions: [{ id: "T1", kind: "fade", family: "dissolve", shader: "fade", outgoingClipId: "C1", incomingClipId: "C2", durationMs: 600, alignment: "end" as const, easing: "linear" as const, params: {}, resolvedControls: {}, reverse: false, placement: "BETWEEN" as const }] };
    xml = buildXmeml(sEnd, classify(sEnd, { destination: "premiere" }));
    assert.ok(xml.includes("<start>72</start><end>90</end>"));
  });

  it("pathurl uses package dir and filenames are sanitized (always hash-prefixed)", () => {
    const s = snap({
      tracks: [{ id: "T1", type: "video", group: "video", name: "V1", order: 0, locked: false, muted: false, hidden: false, clipIds: ["C1"] }],
      clips: [{ id: "C1", type: "video", trackId: "T1", name: "my video (1).mp4", display: { from: 0, to: 1000 }, trim: { from: 0, to: 1000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [], keyframeIds: [] }],
    });
    const xml = buildXmeml(s, classify(s, { destination: "resolve" }), { mediaDir: "media", bakedDir: "baked" });
    // Always <hash8>_<sanitized> per W1 decision
    assert.match(xml, /file:\/\/localhost\/media\/[0-9a-f]{8}_my_video__1_\.mp4/);
    const pathurls2 = [...xml.matchAll(/<pathurl>(.*?)<\/pathurl>/g)].map((m) => m[1]);
    for (const p of pathurls2) assert.ok(!p.includes(" "), "pathurl must not contain spaces");
    for (const p of pathurls2) assert.ok(!p.includes("("), "pathurl must be sanitized");
    // No unescaped spaces in pathurl overall
    assert.ok(!xml.includes("pathurl>file://localhost/media/my video"));
  });
});

describe("M1 invariant — xmeml pathurl == manifest packagePath", () => {
  it("every xmeml pathurl has a matching manifest media packagePath", async () => {
    const { buildPackage } = await import("../src/package/package-builder.js");
    const s = snap({
      fps: 30, width: 1920, height: 1080, durationMs: 6000,
      tracks: [
        { id: "T1", type: "video", group: "video", name: "V1", order: 0, locked: false, muted: false, hidden: false, clipIds: ["C1", "C2"] },
        { id: "T2", type: "audio", group: "audio", name: "A1", order: 1, locked: false, muted: false, hidden: false, clipIds: ["A1"] },
      ],
      clips: [
        { id: "C1", type: "video", trackId: "T1", name: "interview.mov", display: { from: 0, to: 3000 }, trim: { from: 0, to: 3000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: { assetRef: "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", fileName: "interview.mov" }, appliedEffects: [], keyframeIds: [] },
        { id: "C2", type: "video", trackId: "T1", name: "interview.mov", display: { from: 3000, to: 6000 }, trim: { from: 0, to: 3000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: { assetRef: "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", fileName: "interview.mov" }, appliedEffects: [], keyframeIds: [] },
        { id: "A1", type: "audio", trackId: "T2", name: "music.wav", display: { from: 0, to: 6000 }, trim: { from: 0, to: 6000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: { assetRef: "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", fileName: "music.wav" }, appliedEffects: [], keyframeIds: [] },
      ],
      transitions: [],
    });
    const plan = classify(s, { destination: "premiere" });
    const pkg = buildPackage(s, plan);
    const pathurls = [...pkg.xmeml.matchAll(/<pathurl>(.*?)<\/pathurl>/g)].map((m) => m[1].replace("file://localhost/", ""));
    const manifestPaths = new Set(pkg.manifest.media.map((m) => m.packagePath).concat(pkg.manifest.bakes.map((b) => b.file)));
    for (const p of pathurls) {
      assert.ok(manifestPaths.has(p), `xmeml pathurl ${p} must exist in manifest`);
    }
    // Dedup: two clips sharing same mediaId → one manifest media entry
    assert.equal(pkg.manifest.media.length, 2, "deduped to 2 media entries (interview + music)");
    // All media packagePaths are hash-prefixed
    for (const m of pkg.manifest.media) assert.match(m.packagePath, /^media\/[0-9a-f]{8}_/);
  });
});

describe("M1 hard gate — reference fixture compatibility", () => {
  it("generated XML is structurally compatible with Premiere/Resolve fixtures", async () => {
    const { readFileSync, existsSync } = await import("node:fs");
    const { join } = await import("node:path");
    const fixturesDir = join(process.cwd(), "connector/fixtures");
    // If fixtures not present (CI without checkout), skip
    if (!existsSync(join(fixturesDir, "premiere-reference.xml"))) return;
    const prem = readFileSync(join(fixturesDir, "premiere-reference.xml"), "utf-8");
    const res = readFileSync(join(fixturesDir, "resolve-reference.xml"), "utf-8");
    // Both fixtures must be valid xmeml v5 with required tags
    for (const ref of [prem, res]) {
      assert.ok(ref.includes('<?xml version="1.0"'));
      assert.ok(ref.includes("<xmeml version=\"5\">"));
      assert.ok(ref.includes("<sequence"));
      assert.ok(ref.includes("<clipitem"));
      assert.ok(ref.includes("<file"));
      assert.ok(ref.includes("<pathurl>file://localhost/"));
    }
    // Our writer for same logical snapshot should contain same essential tags
    const s = snap({
      tracks: [{ id: "T1", type: "video", group: "video", name: "V1", order: 0, locked: false, muted: false, hidden: false, clipIds: ["C1", "C2"] }],
      clips: [
        { id: "C1", type: "video", trackId: "T1", name: "a.mp4", display: { from: 0, to: 3000 }, trim: { from: 0, to: 3000 }, transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [], keyframeIds: [] },
        { id: "C2", type: "video", trackId: "T1", name: "b.mp4", display: { from: 3000, to: 6000 }, trim: { from: 500, to: 3500 }, transform: { x: 50, y: -20, scaleX: 1.1, scaleY: 1.1, rotate: 5, opacity: 0.8, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }, details: {}, appliedEffects: [{ id: "E1", kind: "brightness", params: { brightness: 10 }, enabled: true }], keyframeIds: [] },
      ],
      transitions: [{ id: "TR1", kind: "fade", family: "dissolve", shader: "fade", outgoingClipId: "C1", incomingClipId: "C2", durationMs: 500, alignment: "center", easing: "linear", params: {}, resolvedControls: {}, reverse: false, placement: "BETWEEN" }],
    });
    const xml = buildXmeml(s, classify(s, { destination: "premiere" }));
    // Import simulation: our XML must have same structural guarantees as fixtures
    for (const must of ["<xmeml version=\"5\">", "<sequence", "<media><video>", "<clipitem", "<file", "<pathurl>", "<sourcetrack>", "<transitionitem>", "Cross Dissolve"]) {
      assert.ok(xml.includes(must), `missing ${must}`);
    }
    // Simulate relinking: every <file><pathurl> should be file://localhost/media/ or baked/
    const pathurls = [...xml.matchAll(/<pathurl>(.*?)<\/pathurl>/g)].map((m) => m[1]);
    assert.ok(pathurls.length >= 2);
    for (const p of pathurls) assert.ok(p.startsWith("file://localhost/media/") || p.startsWith("file://localhost/baked/"), `pathurl ${p} must be package-relative`);
  });
});
