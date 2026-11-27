/**
 * The unified encoder registry and the opt-in backend name must survive the
 * Rust → TypeScript wire boundary. An unknown backend must not be invented.
 */
import test from "node:test";
import assert from "node:assert/strict";

import { coerceCapabilities } from "../src/features/editor/render/export/export-capabilities";
import { coerceConfig, defaultConfig } from "../src/features/editor/render/export/export-config";

test("encoder registry rows keep their evidence level and capabilities", () => {
  const caps = coerceCapabilities({
    ffmpegVersion: "9.0.2",
    containers: ["mp4"],
    videoEncoders: { h264: "libx264" },
    audioEncoders: { aac: "aac" },
    hw: { detected: [], verified: [] },
    qualityScales: {},
    presets: [],
    encoders: [
      {
        codec: "h264",
        backend: "ner-h264enc",
        evidence: "verified",
        profiles: ["baseline", "main", "high"],
        pixelFormats: ["yuv420p"],
        bitDepths: [8],
        chromaFormats: ["420"],
        rateControls: ["cq", "cbr", "vbr"],
        multipass: true,
        alpha: false,
        hdr: false,
        maxWidth: 4096,
        maxHeight: 2160,
        maxFpsNum: 60,
        maxFpsDen: 1,
      },
    ],
  });
  const native = caps.encoders?.find((e) => e.backend === "ner-h264enc");
  assert.ok(native, "native encoder row must survive coercion");
  assert.equal(native.evidence, "verified");
  assert.equal(native.multipass, true);
  assert.deepEqual(native.pixelFormats, ["yuv420p"]);
  assert.equal(native.hdr, false);
});

test("absent registry means no backend capability, never an assumed one", () => {
  const caps = coerceCapabilities({ ffmpegVersion: "9.0.2" });
  assert.equal(caps.encoders, undefined);
});

test("canonical config preserves only known backend names", () => {
  const native = coerceConfig({
    ...defaultConfig(),
    video: { ...defaultConfig().video, backend: "native-h264" },
  });
  assert.equal(native.video.backend, "native-h264");

  const junk = coerceConfig({
    ...defaultConfig(),
    video: { ...defaultConfig().video, backend: "magic-unknown-encoder" },
  });
  assert.equal(junk.video.backend, undefined);
});
