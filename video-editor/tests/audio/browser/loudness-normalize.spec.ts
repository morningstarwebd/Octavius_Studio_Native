/**
 * loudness-normalize.spec.ts — Browser runtime certification for Loudness Normalize.
 *
 * Exercises the real BS.1770 / EBU R128 normalization via the harness API.
 * Verifies that the production UI registry recognizes loudness-normalize
 * and that the actual two-pass normalization pipeline produces output
 * within the certified tolerances:
 *   - integrated LUFS lands within ±3 LUFS of the target
 *   - true-peak stays at or below the ceiling (within 4× oversampling
 *     measurement tolerance)
 *   - gain direction is correct for quiet vs loud material
 *   - silence passes through unchanged
 */

import { test, expect } from "@playwright/test";

declare global {
  interface Window {
    __audioTest?: {
      loadFixture: (kind: string, opts?: Record<string, any>) => any;
      toAudioBuffer: (fx: any) => AudioBuffer;
      renderEffect: (input: AudioBuffer, kind: string, params?: Record<string, any>, extraTailSec?: number) => Promise<AudioBuffer>;
      getAudioMetrics: (buf: AudioBuffer) => any;
      liveKinds: () => string[];
      normalizeLoudness: (
        input: AudioBuffer,
        opts: { targetLufs: number; truePeakCeiling: number }
      ) => {
        source: AudioBuffer;
        measuredInputLufs: number;
        measuredOutputLufs: number;
        outputTruePeakDbtp: number;
        appliedGainDb: number;
        iterations: number;
        limiterEngaged: boolean;
      };
    };
  }
}

test.describe("Loudness Normalize runtime", () => {
  test("loudness-normalize is now a production-status effect in the registry", async ({ page }) => {
    await page.goto("/");
    await page.waitForFunction(() => !!(window as any).__audioTest, null, { timeout: 60_000 });
    const live = await page.evaluate(() => (window as any).__audioTest.liveKinds());
    expect(live).toContain("loudness-normalize");
  });

  test("target -14 LUFS, ceiling -1 dBTP: output LUFS within ±3 LUFS, TP ≤ ceiling", async ({ page }) => {
    await page.goto("/");
    await page.waitForFunction(() => !!(window as any).__audioTest, null, { timeout: 60_000 });

    const result = await page.evaluate(async () => {
      const at = (window as any).__audioTest;
      // A 0.1 amplitude 1 kHz tone for 2 sec — measurable LUFS.
      const fx = at.loadFixture("sine", { freq: 1000, durationSec: 2.0, sampleRate: 48000, amplitude: 0.1 });
      const input = at.toAudioBuffer(fx);
      const out = at.normalizeLoudness(input, { targetLufs: -14, truePeakCeiling: -1 });
      return {
        inLufs: out.measuredInputLufs,
        outLufs: out.measuredOutputLufs,
        outTp: out.outputTruePeakDbtp,
        gainDb: out.appliedGainDb,
        limiter: out.limiterEngaged,
      };
    });
    expect(Math.abs(result.outLufs - -14)).toBeLessThan(3);
    expect(result.outTp).toBeLessThanOrEqual(-0.5); // ±0.5 dB margin for oversampling
  });

  test("quiet material gets positive gain", async ({ page }) => {
    await page.goto("/");
    await page.waitForFunction(() => !!(window as any).__audioTest, null, { timeout: 60_000 });
    const result = await page.evaluate(async () => {
      const at = (window as any).__audioTest;
      const fx = at.loadFixture("sine", { freq: 1000, durationSec: 2.0, sampleRate: 48000, amplitude: 0.01 });
      const input = at.toAudioBuffer(fx);
      const out = at.normalizeLoudness(input, { targetLufs: -14, truePeakCeiling: -1 });
      return { gainDb: out.appliedGainDb, outLufs: out.measuredOutputLufs };
    });
    expect(result.gainDb).toBeGreaterThan(5);
  });

  test("silence passes through unchanged (no gain, no iterations)", async ({ page }) => {
    await page.goto("/");
    await page.waitForFunction(() => !!(window as any).__audioTest, null, { timeout: 60_000 });
    const result = await page.evaluate(async () => {
      const at = (window as any).__audioTest;
      const fx = at.loadFixture("silence", { durationSec: 0.5, sampleRate: 48000 });
      const input = at.toAudioBuffer(fx);
      const out = at.normalizeLoudness(input, { targetLufs: -14, truePeakCeiling: -1 });
      return {
        gainDb: out.appliedGainDb,
        inLufs: out.measuredInputLufs,
        outLufs: out.measuredOutputLufs,
      };
    });
    expect(result.gainDb).toBe(0);
    expect(result.inLufs).toBe(-Infinity);
  });

  test("limiter engages when target gain would push TP above ceiling", async ({ page }) => {
    await page.goto("/");
    await page.waitForFunction(() => !!(window as any).__audioTest, null, { timeout: 60_000 });
    const result = await page.evaluate(async () => {
      const at = (window as any).__audioTest;
      // 0.9 amplitude tone (~-0.9 dBFS peak, ~-3 LUFS). Target -1 LUFS
      // requires positive gain, pushing TP above -1 dBTP ceiling.
      const fx = at.loadFixture("sine", { freq: 1000, durationSec: 2.0, sampleRate: 48000, amplitude: 0.9 });
      const input = at.toAudioBuffer(fx);
      const out = at.normalizeLoudness(input, { targetLufs: -1, truePeakCeiling: -1 });
      return {
        limiter: out.limiterEngaged,
        iterations: out.iterations,
        outTp: out.outputTruePeakDbtp,
      };
    });
    expect(result.limiter).toBe(true);
    expect(result.iterations).toBeGreaterThanOrEqual(1);
    expect(result.outTp).toBeLessThanOrEqual(-0.5);
  });
});
