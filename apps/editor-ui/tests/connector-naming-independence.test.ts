/**
 * tests/connector-naming-independence.test.ts
 *
 * STAGE A PROOF: catalog display names never reach connector interchange.
 *
 * Method: one deterministic project fixture → classify → buildXmeml +
 * buildManifest. The pre-change outputs are captured as goldens BEFORE the
 * rename (UPDATE_CONNECTOR_BASELINE=1) and compared byte-for-byte afterwards.
 * The clock is frozen because the manifest embeds generatedAt timestamps.
 *
 * Scope limitation: no Tier 1 renamed effect is XMEML-translatable. This test
 * proves display-name non-leakage and classification stability for the
 * fixture. It does not prove every renamed effect's export behavior and is not
 * a full export architecture audit.
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";

import {
  classify,
  buildXmeml,
  buildManifest,
} from "../../../connector/src/index";
import type { ExportSnapshot } from "../../../connector/src/types/snapshot";

const FIXTURE_DIR = path.join(process.cwd(), "tests", "fixtures", "naming");
const XML_PATH = path.join(FIXTURE_DIR, "connector-before.xml");
const MANIFEST_PATH = path.join(FIXTURE_DIR, "connector-before.manifest.json");
const RENAMES_PATH = path.join(FIXTURE_DIR, "approved-stage-a-renames.json");
const UPDATE = process.env.UPDATE_CONNECTOR_BASELINE === "1";

const FIXED_MS = Date.UTC(2026, 0, 1, 0, 0, 0);

/** Terms the connector emits as destination-NLE protocol constants. */
const PROTOCOL_VOCAB = new Set([
  "Motion", "Opacity", "Brightness & Contrast", "Saturation", "Gaussian Blur",
  "Cross Dissolve", "Brightness", "Contrast", "Radius",
]);

/** Freeze `new Date()` and `Date.now()` so both generations are comparable. */
function frozen<T>(fn: () => T): T {
  const Original = globalThis.Date;
  const Fixed = class extends Original {
    constructor(...args: any[]) {
      if (args.length === 0) super(FIXED_MS);
      else super(...(args as []));
    }
    static now() {
      return FIXED_MS;
    }
  };
  (globalThis as any).Date = Fixed;
  try {
    return fn();
  } finally {
    (globalThis as any).Date = Original;
  }
}

const transform = {
  x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1,
  flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5,
};

const snapshot: ExportSnapshot = {
  version: 2,
  evaluatorVersion: 1,
  sceneRevision: 1,
  id: "proj_naming_fixture",
  name: "Naming Independence Fixture",
  fps: 30,
  width: 1280,
  height: 720,
  durationMs: 4000,
  startFrame: 0,
  endFrame: 120,
  totalFrames: 120,
  background: { type: "color", value: "#000000" },
  tracks: [
    { id: "trk_v1", type: "video", group: "video", name: "V1", order: 0, locked: false, muted: false, hidden: false, clipIds: ["clip_renamed", "clip_blur"] },
    { id: "trk_a1", type: "audio", group: "audio", name: "A1", order: 1, locked: false, muted: false, hidden: false, clipIds: ["clip_audio"] },
    { id: "trk_t1", type: "text", group: "text", name: "T1", order: 2, locked: false, muted: false, hidden: false, clipIds: ["clip_text"] },
  ],
  clips: [
    {
      id: "clip_renamed", type: "video", trackId: "trk_v1", name: "Clip A",
      display: { from: 0, to: 2000 }, trim: { from: 0, to: 2000 }, transform,
      details: { src: "asset://fixture/clip.mp4", mediaId: "sha256:fixture-a", fileName: "clip.mp4" },
      appliedEffects: [
        { id: "fx_lumetri", kind: "ocx-color-grade", params: { basicCorrection: { light: { exposure: 1 } } }, enabled: true },
      ],
      keyframeIds: [],
    },
    {
      id: "clip_blur", type: "video", trackId: "trk_v1", name: "Clip B",
      display: { from: 2000, to: 4000 }, trim: { from: 0, to: 2000 }, transform,
      details: { src: "asset://fixture/clip.mp4", mediaId: "sha256:fixture-b", fileName: "clip.mp4" },
      appliedEffects: [
        { id: "fx_blur", kind: "gaussian-blur", params: { radius: 5 }, enabled: true },
      ],
      keyframeIds: [],
    },
    {
      id: "clip_audio", type: "audio", trackId: "trk_a1", name: "Audio A",
      display: { from: 0, to: 4000 }, trim: { from: 0, to: 4000 }, transform,
      details: { src: "asset://fixture/audio.wav", mediaId: "sha256:fixture-audio", fileName: "audio.wav" },
      appliedEffects: [
        { id: "fx_volume", kind: "volume", params: { volume: 80 }, enabled: true },
      ],
      keyframeIds: [],
    },
    {
      id: "clip_text", type: "text", trackId: "trk_t1", name: "Text A",
      display: { from: 0, to: 1000 }, trim: { from: 0, to: 1000 }, transform,
      details: { text: "Hello", src: "text://Hello" },
      appliedEffects: [],
      keyframeIds: [],
    },
  ],
  transitions: [
    {
      id: "tr_1", kind: "cross-dissolve", family: "dissolve", shader: "cross-dissolve",
      outgoingClipId: "clip_renamed", incomingClipId: "clip_blur",
      durationMs: 500, alignment: "center", easing: "linear",
      params: {}, resolvedControls: {}, reverse: false, placement: "BETWEEN",
    },
  ],
  keyframesByClip: {},
  fonts: [],
  globalGrading: { enabled: false, params: {} },
};

function generate() {
  return frozen(() => {
    const plan = classify(snapshot, { destination: "premiere" });
    const xml = buildXmeml(snapshot, plan);
    const manifest = JSON.stringify(buildManifest(snapshot, plan), null, 2);
    return { xml, manifest };
  });
}

test("connector XML and manifest are stable across display renames", () => {
  const { xml, manifest } = generate();

  if (UPDATE) {
    fs.mkdirSync(FIXTURE_DIR, { recursive: true });
    fs.writeFileSync(XML_PATH, xml, "utf8");
    fs.writeFileSync(MANIFEST_PATH, manifest, "utf8");
    return;
  }

  assert.ok(fs.existsSync(XML_PATH) && fs.existsSync(MANIFEST_PATH), "missing connector goldens");
  assert.equal(xml, fs.readFileSync(XML_PATH, "utf8"), "project.xml changed");
  assert.equal(manifest, fs.readFileSync(MANIFEST_PATH, "utf8"), "manifest.json changed");
});

test("no approved Octavius display label leaks into connector output", () => {
  const { xml, manifest } = generate();
  const renames = JSON.parse(fs.readFileSync(RENAMES_PATH, "utf8")) as {
    effects: { old: string; new: string }[];
    categoryLabels: { old: string; new: string }[];
  };
  const banned = [
    ...renames.effects.flatMap((r) => [r.old, r.new]),
    ...renames.categoryLabels.flatMap((r) => [r.old, r.new]),
    "Film Impact",
    "FI:",
    // Destination-NLE protocol vocabulary is not Octavius branding: the XMEML
    // writer legitimately emits Motion/Opacity/etc. filters.
  ].filter((label) => !PROTOCOL_VOCAB.has(label));
  for (const label of banned) {
    assert.ok(!xml.includes(label), `label leaked into XML: ${label}`);
    assert.ok(!manifest.includes(label), `label leaked into manifest: ${label}`);
  }
});
