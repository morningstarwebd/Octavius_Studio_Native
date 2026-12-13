/**
 * native-preview-correctness.test.ts
 *
 * Contracts that the native-preview / editor-panel implementation owns:
 *
 *   1. Zoom Fit math — `pixelsPerSecond = zoom × 100`, so
 *      `zoom = targetWidthPx / (100 × durationSeconds)`. The retired formula
 *      divided by 1000 and produced a constant 200 px span regardless of the
 *      duration: the whole project fitted into a sliver of the viewport,
 *      ten times too far out.
 *
 *   2. Effect instance ids — one collision-resistant factory for every
 *      creation site. Two effects created inside the same millisecond must
 *      not share an id (the engine's UPDATE_EFFECT reducer DROPS an effect
 *      whose id already exists, so the user's second effect was silently
 *      lost), and a generic effect must never carry the `{kind}_` prefix
 *      that marks an adjustment instance (otherwise an adjustment write
 *      captures and rewrites an unrelated generic effect of the same kind).
 *
 *   3. Gaussian Blur `repeatEdgePixels` — one canonical default across the
 *      catalogue and the panel.
 *
 *   4. An unconfigured Lumetri effect resolves to the CANONICAL NEUTRAL
 *      look, not to a hard-coded sepia tint.
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
  fitZoom,
  zoomSpanPx,
  zoomToPixelsPerMs,
  ZOOM_MIN,
  ZOOM_MAX,
  ZOOM_FIT_TARGET_PX,
} from "../src/features/editor/engine/time-scale";
import { newEffectId } from "../src/features/editor/engine/engine-core";
import {
  GAUSSIAN_BLUR_REPEAT_EDGE_DEFAULT,
  getEffectDef,
} from "../src/features/editor/data/video-effects";

// ─── 1. Zoom Fit math ────────────────────────────────────────────────────────

test("the zoom model is pixelsPerSecond = zoom × 100", () => {
  // `zoomToPixelsPerMs(zoom) = zoom / 10` and the ruler turns that into
  // `pixelsPerSecond = pixelsPerMs × 1000`, so `pixelsPerSecond = zoom × 100`.
  for (const zoom of [0.01, 0.1, 1, 2, 100]) {
    assert.equal(zoomToPixelsPerMs(zoom) * 1000, zoom * 100);
  }
});

test("Fit puts the whole duration into the target width", () => {
  for (const durationMs of [1_000, 10_000, 60_000, 600_000]) {
    const zoom = fitZoom(durationMs);
    const span = zoomSpanPx(durationMs, zoom);
    assert.ok(
      Math.abs(span - ZOOM_FIT_TARGET_PX) <= 1,
      `duration ${durationMs}ms must span ~${ZOOM_FIT_TARGET_PX}px, got ${span}px (zoom ${zoom})`,
    );
  }
});

test("a Fit below the minimum zoom is clamped, never silently wrong", () => {
  // A one-hour project cannot be squeezed into 2000 px at the minimum zoom
  // (1 px/s ⇒ 3600 px). The Fit must clamp to ZOOM_MIN and show MORE than
  // the target — never less, and never a wrong scale.
  const durationMs = 3_600_000;
  const zoom = fitZoom(durationMs);
  assert.equal(zoom, ZOOM_MIN);
  const span = zoomSpanPx(durationMs, zoom);
  assert.ok(span >= ZOOM_FIT_TARGET_PX, `the clamped fit must not crop the project (${span}px)`);
});

test("the retired Fit formula was exactly ten times too far out", () => {
  // The old formula was `targetWidth / (durationSeconds * 1000)`, which made
  // the span a constant 200 px no matter the duration.
  const durationMs = 30_000;
  const retiredZoom = ZOOM_FIT_TARGET_PX / ((durationMs / 1000) * 1000);
  assert.equal(zoomSpanPx(durationMs, retiredZoom), 200);
  assert.equal(zoomSpanPx(durationMs, fitZoom(durationMs)), ZOOM_FIT_TARGET_PX);
});

test("Fit is representable inside the zoom bounds", () => {
  // A 10 s project fitted into 2000 px needs zoom = 2 (200 px/s). The old
  // ZOOM_MAX of 1 made that impossible, so the fit was clamped away.
  const zoom = fitZoom(10_000);
  assert.ok(zoom > 1, `a 10 s fit needs zoom > 1, got ${zoom}`);
  assert.ok(zoom <= ZOOM_MAX, "the fit must stay inside the zoom bounds");
  assert.ok(zoom >= ZOOM_MIN, "the fit must stay inside the zoom bounds");
});

test("Fit of an empty or degenerate timeline is the minimum zoom", () => {
  assert.equal(fitZoom(0), ZOOM_MIN);
  assert.equal(fitZoom(-1000), ZOOM_MIN);
  assert.equal(fitZoom(Number.NaN), ZOOM_MIN);
});

// ─── 2. Effect instance ids ─────────────────────────────────────────────────

test("two effects created in the same millisecond never share an id", () => {
  // The retired sites minted `${kind}_${Date.now()}`. With a frozen clock
  // both ids were identical, and the engine dropped the second effect.
  const frozenNow = Date.now();
  const originalNow = Date.now;
  Date.now = () => frozenNow;
  try {
    const a = newEffectId("brightness");
    const b = newEffectId("brightness");
    assert.notEqual(a, b, "two creates in the same millisecond must not collide");
  } finally {
    Date.now = originalNow;
  }
});

test("the effect id factory is injectable so ids are deterministic in tests", () => {
  assert.equal(newEffectId("blur", () => "fixed"), "effect_blur_fixed");
});

test("a generic effect id never carries the adjustment prefix", () => {
  // `{kind}_` marks an instance owned by the quick-Adjustments panel
  // (`adjustment-effects.ts::isOwnedAdjustment`). A generic effect must not
  // be captured by an adjustment write.
  const id = newEffectId("brightness");
  assert.ok(!id.startsWith("brightness_"), `generic id must not start with "brightness_": ${id}`);
  assert.ok(id.includes("brightness"), "the id still names its kind");
  assert.ok(id.startsWith("effect_"), "generic ids share one scheme");
});

// ─── 3. Gaussian Blur repeat-edge default ───────────────────────────────────

test("the Gaussian Blur repeat-edge default is true everywhere", () => {
  // The Rust evaluator maps a MISSING value to 1.0 (true) and the browser
  // GPU wrapper does `!== false ? 1 : 0` — also true. The panel fallback
  // said false, so the panel and the renderers disagreed.
  assert.equal(GAUSSIAN_BLUR_REPEAT_EDGE_DEFAULT, true);
  const def = getEffectDef("gaussian-blur");
  assert.ok(def, "the gaussian-blur effect must exist in the catalogue");
  const control = def!.controls.find((c) => c.key === "repeatEdgePixels");
  assert.ok(control, "gaussian-blur must declare repeatEdgePixels");
  assert.equal(control!.default, GAUSSIAN_BLUR_REPEAT_EDGE_DEFAULT);
});

// ─── 4. Neutral Lumetri fallback ────────────────────────────────────────────

test("an unconfigured Lumetri effect resolves to the neutral look", () => {
  const def = getEffectDef("ocx-color-grade");
  assert.ok(def, "the lumetri-color effect must exist in the catalogue");
  const built = def!.buildFilter({});
  const filter = built.filter ?? "";
  assert.ok(
    !filter.includes("sepia"),
    `an empty Lumetri effect must not apply a sepia tint, got "${filter}"`,
  );
  assert.ok(
    !filter.includes("saturate"),
    `an empty Lumetri effect must not apply a saturation lift, got "${filter}"`,
  );
});
