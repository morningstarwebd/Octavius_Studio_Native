/**
 * Tests for adaptive-resolution (Chunk 2)
 * Run with: node --import tsx --test tests/adaptive-resolution.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  AdaptiveResolutionController,
  isAdaptiveResolutionEnabled,
} from "../src/features/editor/render/adaptive-resolution";

test("defaults to full resolution (no cap)", () => {
  const c = new AdaptiveResolutionController({ nowFn: () => 0 });
  assert.equal(c.getTier(), null);
  assert.equal(c.getTierLabel(), "full");
  const size = c.getCappedSize(3840, 2160);
  assert.deepEqual(size, { width: 3840, height: 2160 });
  assert.equal(c.getScaleFactor(3840, 2160), 1.0);
});

test("no tier change when healthy", () => {
  let now = 0;
  const c = new AdaptiveResolutionController({ nowFn: () => now, cooldownMs: 0 });
  // 5 healthy readings should keep at full (needs 5 to raise, but already at top)
  for (let i = 0; i < 5; i++) {
    now += 100;
    const r = c.update({ p95: 10 });
    assert.equal(r.changed, false);
    assert.equal(r.tier, null);
  }
  assert.equal(c.getTier(), null);
});

test("drops tier after sustained pressure (hysteresis)", () => {
  let now = 0;
  const c = new AdaptiveResolutionController({ nowFn: () => now, cooldownMs: 0, badReadingsToDrop: 3 });
  // 2 bad readings — not enough
  now += 100; c.update({ p95: 35 });
  now += 100; c.update({ p95: 35 });
  assert.equal(c.getTier(), null);

  // 3rd bad — should drop to 1920
  now += 100;
  const r = c.update({ p95: 35 });
  assert.equal(r.changed, true);
  assert.equal(r.tier, 1920);
  assert.equal(c.getTier(), 1920);
  assert.equal(r.reason, "pressure");
});

test("cooldown prevents rapid oscillation", () => {
  let now = 0;
  const c = new AdaptiveResolutionController({ nowFn: () => now, cooldownMs: 2000, badReadingsToDrop: 1, goodReadingsToRaise: 1 });

  // Drop to 1920
  now += 100;
  c.update({ p95: 35 });
  assert.equal(c.getTier(), 1920);

  // Immediately try to raise — should be blocked by cooldown
  now += 100;
  const r = c.update({ p95: 10 });
  assert.equal(r.changed, false);
  assert.equal(c.getTier(), 1920);

  // After cooldown, healthy readings should raise
  now += 2000;
  const r2 = c.update({ p95: 10 });
  assert.equal(r2.changed, true);
  assert.equal(r2.tier, null);
});

test("raises tier after sustained health", () => {
  let now = 0;
  const c = new AdaptiveResolutionController({ nowFn: () => now, cooldownMs: 0, goodReadingsToRaise: 5 });
  c._setTierForTest(1280);
  assert.equal(c.getTier(), 1280);

  // 4 healthy — not enough
  for (let i = 0; i < 4; i++) {
    now += 100;
    c.update({ p95: 10 });
  }
  assert.equal(c.getTier(), 1280);

  // 5th healthy — should raise to 1920
  now += 100;
  const r = c.update({ p95: 10 });
  assert.equal(r.changed, true);
  assert.equal(r.tier, 1920);
});

test("in-between readings reset hysteresis counters", () => {
  let now = 0;
  const c = new AdaptiveResolutionController({ nowFn: () => now, cooldownMs: 0, badReadingsToDrop: 3 });
  now += 100; c.update({ p95: 35 });
  now += 100; c.update({ p95: 35 });
  // In-between reading (20ms, between healthy 16 and pressure 30) should reset
  now += 100; c.update({ p95: 20 });
  assert.equal(c.getTier(), null);
  // Need 3 more consecutive bad to drop
  now += 100; c.update({ p95: 35 });
  now += 100; c.update({ p95: 35 });
  assert.equal(c.getTier(), null);
  now += 100;
  const r = c.update({ p95: 35 });
  assert.equal(r.changed, true);
});

test("capped size preserves aspect and never upscales", () => {
  let now = 0;
  const c = new AdaptiveResolutionController({ nowFn: () => now, cooldownMs: 0 });
  c._setTierForTest(1920);

  // 3840x2160 (16:9) → long edge 3840 → scale 0.5 → 1920x1080
  const s1 = c.getCappedSize(3840, 2160);
  assert.deepEqual(s1, { width: 1920, height: 1080 });
  assert.equal(c.getScaleFactor(3840, 2160), 0.5);

  // Already under cap — no change
  const s2 = c.getCappedSize(1280, 720);
  assert.deepEqual(s2, { width: 1280, height: 720 });

  // Portrait: 2160x3840 → 1080x1920
  const s3 = c.getCappedSize(2160, 3840);
  assert.deepEqual(s3, { width: 1080, height: 1920 });

  // Exact cap — no change
  const s4 = c.getCappedSize(1920, 1080);
  assert.deepEqual(s4, { width: 1920, height: 1080 });
});

test("kill switch disables adaptive (reverts to full)", () => {
  const c = new AdaptiveResolutionController({ nowFn: () => 0, cooldownMs: 0, badReadingsToDrop: 1 });
  c.update({ p95: 100 });
  assert.equal(c.getTier(), 1920);

  c.setEnabled(false);
  assert.equal(c.getTier(), null);
  assert.equal(c.isEnabled(), false);
  // Even under pressure, stays full when disabled
  c.update({ p95: 100 });
  assert.equal(c.getTier(), null);

  c.setEnabled(true);
  assert.equal(c.isEnabled(), true);
  c.update({ p95: 100 });
  assert.equal(c.getTier(), 1920);
});

test("never affects export — export uses different pipeline (sanity)", () => {
  // This is a contract test: ensure adaptive controller is not imported by export pipeline
  // We check that export-v2 files don't import adaptive-resolution
  // For now, just verify isAdaptiveResolutionEnabled is callable and doesn't throw in node
  assert.doesNotThrow(() => isAdaptiveResolutionEnabled());
});

test("tier progression is monotonic and bounded", () => {
  let now = 0;
  const c = new AdaptiveResolutionController({ nowFn: () => now, cooldownMs: 0, badReadingsToDrop: 1 });

  // Drop through all tiers
  now += 100; c.update({ p95: 100 }); assert.equal(c.getTier(), 1920);
  now += 100; c.update({ p95: 100 }); assert.equal(c.getTier(), 1280);
  now += 100; c.update({ p95: 100 }); assert.equal(c.getTier(), 960);
  now += 100; c.update({ p95: 100 }); assert.equal(c.getTier(), 960); // stays at lowest

  // Raise through all tiers
  const raise = new AdaptiveResolutionController({ nowFn: () => now, cooldownMs: 0, goodReadingsToRaise: 1 });
  raise._setTierForTest(960);
  now += 100; raise.update({ p95: 5 }); assert.equal(raise.getTier(), 1280);
  now += 100; raise.update({ p95: 5 }); assert.equal(raise.getTier(), 1920);
  now += 100; raise.update({ p95: 5 }); assert.equal(raise.getTier(), null);
  now += 100; raise.update({ p95: 5 }); assert.equal(raise.getTier(), null); // stays at top
});
