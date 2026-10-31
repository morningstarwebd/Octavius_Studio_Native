/**
 * Matte runtime behaviour on the browser side:
 *  - luminance fold matches the Rust mask semantics;
 *  - a matte layer renders as an embedded image and ignores feather/affine;
 *  - the three-clock resolver mirrors `clip_eval::source_time`.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  defaultMatteSemantics,
  matteCoverage,
  matteLuminanceRgba,
} from "../src/features/editor/player/mask/matte-luminance";
import { getCombinedMaskStyle } from "../src/features/editor/player/mask/layer-spec";
import {
  matteFrameIndex,
  matteTimeSeconds,
  resolveMaskTimes,
} from "../src/features/editor/player/mask/matte-time";

const near = (a: number, b: number, eps = 1e-9) => Math.abs(a - b) < eps;

function matteMask(extra: Record<string, unknown> = {}) {
  return {
    id: "m1",
    name: "m1",
    enabled: true,
    type: "rectangle",
    shape: "rectangle",
    centerX: 0,
    centerY: 0,
    radiusX: 0,
    radiusY: 0,
    x: 0,
    y: 0,
    width: 0,
    height: 0,
    cornerRadius: 0,
    points: [],
    closed: true,
    feather: 24,
    opacity: 100,
    expansion: 0,
    inverted: false,
    matteSetId: "set-a",
    ...extra,
  };
}

test("matte luminance applies invert/opacity exactly like the native fold", () => {
  const s = defaultMatteSemantics();
  assert.equal(matteCoverage(255, s), 1);
  assert.equal(matteCoverage(0, s), 0);
  assert.ok(near(matteCoverage(0, { ...s, opacity: 0.5 }), 0.5));
  assert.ok(near(matteCoverage(255, { ...s, inverted: true }), 0));
  assert.ok(near(matteCoverage(0, { ...s, inverted: true }), 1));
  // Matte alpha "inverted" flips before mask semantics, as in the wire contract.
  assert.ok(near(matteCoverage(255, { ...s, alpha: "inverted" }), 0));
  // Subtract paints the complement.
  assert.ok(near(matteCoverage(255, { ...s, subtract: true }), 0));
  assert.ok(near(matteCoverage(0, { ...s, subtract: true }), 1));
});

test("luminance RGBA is opaque white-scaled and quantized", () => {
  const rgba = matteLuminanceRgba(new Uint8Array([0, 128, 255]), defaultMatteSemantics());
  assert.equal(rgba.length, 12);
  assert.deepEqual(Array.from(rgba.slice(0, 4)), [0, 0, 0, 255]);
  assert.deepEqual(Array.from(rgba.slice(4, 8)), [128, 128, 128, 255]);
  assert.deepEqual(Array.from(rgba.slice(8, 12)), [255, 255, 255, 255]);
});

test("a matte layer embeds its frame and ignores feather", () => {
  const style = getCombinedMaskStyle([matteMask()] as any, 320, 180, "clip-1", {
    matteHref: () => "data:image/png;base64,AAAA",
  });
  const svg = decodeURIComponent(style.maskImage!.replace(/^url\("data:image\/svg\+xml,/, "").replace(/"\)$/, ""));
  assert.ok(svg.includes('<image href="data:image/png;base64,AAAA"'));
  assert.ok(svg.includes('preserveAspectRatio="none"'));
  assert.ok(!svg.includes("feGaussianBlur"), "matte coverage has no feather band");
  assert.ok(svg.includes("mix-blend-mode: lighten"));
});

test("a loading matte paints the transparent placeholder, never a stale frame", () => {
  const svgOf = (mask: any) =>
    decodeURIComponent(
      getCombinedMaskStyle([mask], 320, 180, "clip-1").maskImage!
        .replace(/^url\("data:image\/svg\+xml,/, "")
        .replace(/"\)$/, ""),
    );
  // Normal opacity 100: coverage 0 → visibility 0 → black.
  assert.ok(svgOf(matteMask()).includes("rgb(0,0,0)"));
  // Inverted opacity 100: coverage 0 → visibility 1 → white.
  assert.ok(svgOf(matteMask({ inverted: true })).includes("white"));
  // Subtract paints the complement of the placeholder (white).
  assert.ok(svgOf(matteMask({ combine: "subtract" })).includes("white"));
});

test("geometry and matte entries share the stack's combine/seed rules", () => {
  const stack = [
    matteMask({ id: "m1", combine: "subtract" }),
    { ...matteMask({ id: "m2", matteSetId: undefined, inverted: true }), type: "oval", centerX: 50, centerY: 50, radiusX: 20, radiusY: 20, combine: "lighten" },
  ];
  const style = getCombinedMaskStyle(stack as any, 320, 180, "clip-1", { matteHref: () => "data:x" });
  const svg = decodeURIComponent(style.maskImage!.replace(/^url\("data:image\/svg\+xml,/, "").replace(/"\)$/, ""));
  // First mask is subtract → the union seed is white.
  assert.ok(/<rect width="320" height="180" fill="white"\/>/.test(svg));
  assert.ok(svg.includes("<ellipse"));
  assert.ok(svg.includes('<image href="data:x"'));
});

test("source clock: trim, speed, reverse, LUT and clamp match the Rust mapping", () => {
  const trim = { from: 20_000, to: 80_000 };
  const base = { clipMs: 5_000, timelineMs: 5_000, trim, details: {} as Record<string, unknown> };

  assert.ok(near(resolveMaskTimes(base).sourceMs, 25_000));
  assert.ok(near(resolveMaskTimes({ ...base, details: { timeRemap: 200 } }).sourceMs, 30_000));
  assert.ok(
    near(
      resolveMaskTimes({ ...base, trim: { from: 0, to: 60_000 }, details: { reverse: true } }).sourceMs,
      55_000,
    ),
  );
  assert.ok(
    near(
      resolveMaskTimes({
        ...base,
        trim: { from: 20_000, to: 50_000 },
        details: { timeRemap: 400 },
        clipMs: 10_000,
      }).sourceMs,
      50_000,
    ),
  );
});

test("keyframed speed integrates the same LUT the player uses", () => {
  const speedTrack = {
    property: "timeRemap",
    defaultValue: 100,
    keyframes: [
      { id: "k0", time: 0, value: 100, interpolation: "linear" as const },
      { id: "k1", time: 1000, value: 200, interpolation: "linear" as const },
    ],
  };
  const times = resolveMaskTimes({
    clipMs: 500,
    timelineMs: 500,
    trim: { from: 20_000, to: 80_000 },
    details: {},
    speedTrack,
  });
  assert.ok(near(times.sourceMs, 20_625));
});

test("matte timestamps honour the domain and the pinned override", () => {
  const times = { clipMs: 500, sourceMs: 3_000, timelineMs: 4_500 };
  assert.equal(matteTimeSeconds(matteMask() as any, times), 0.5);
  assert.equal(matteTimeSeconds(matteMask({ matteTimeDomain: "source" }) as any, times), 3);
  assert.equal(matteTimeSeconds(matteMask({ matteTimeDomain: "timeline" }) as any, times), 4.5);
  assert.equal(matteTimeSeconds(matteMask({ mattePtsUs: 250_000 }) as any, times), 0.25);
  assert.equal(matteFrameIndex(1.05, 10, 20), 11);
  assert.equal(matteFrameIndex(99, 10, 20), 19);
});
