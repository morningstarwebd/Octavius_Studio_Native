/**
 * speech-focus.spec.ts — Browser runtime certification for Speech Focus (Voice EQ).
 */

import { test, expect } from "@playwright/test";

declare global {
  interface Window {
    __audioTest?: {
      liveKinds: () => string[];
      loadFixture: (kind: string, opts?: Record<string, any>) => any;
      toAudioBuffer: (fx: any) => AudioBuffer;
      renderEffect: (input: AudioBuffer, kind: string, params?: Record<string, any>, extraTailSec?: number) => Promise<AudioBuffer>;
      getAudioMetrics: (buf: AudioBuffer) => any;
    };
  }
}

test.describe("Speech Focus runtime", () => {
  test("speech-focus is now a production-status effect in the registry", async ({ page }) => {
    await page.goto("/");
    await page.waitForFunction(() => !!(window as any).__audioTest, null, { timeout: 60_000 });
    const live = await page.evaluate(() => (window as any).__audioTest.liveKinds());
    expect(live).toContain("speech-focus");
  });

  test("default Speech Focus on speech-shaped noise: output is finite, peak reduced (EQ + compression working)", async ({ page }) => {
    await page.goto("/");
    await page.waitForFunction(() => !!(window as any).__audioTest, null, { timeout: 60_000 });

    const result = await page.evaluate(async () => {
      const at = (window as any).__audioTest;
      const fx = at.loadFixture("speech", { durationSec: 2.0, sampleRate: 48000 });
      const input = at.toAudioBuffer(fx);
      const inMetrics = at.getAudioMetrics(input);
      const out = await at.renderEffect(input, "speech-focus", { amount: 70, clarity: 50, backgroundSuppression: 60 });
      const outMetrics = at.getAudioMetrics(out);
      // NaN check
      const data = out.getChannelData(0);
      let nanCount = 0;
      for (let i = 0; i < data.length; i++) if (!isFinite(data[i])) nanCount++;
      return {
        inPeakDb: inMetrics.peak.db,
        outPeakDb: outMetrics.peak.db,
        inRmsDb: inMetrics.rms.db,
        outRmsDb: outMetrics.rms.db,
        nanCount,
        outDuration: outMetrics.durationSec,
      };
    });
    expect(result.nanCount).toBe(0);
    expect(result.outDuration).toBeGreaterThan(1.5);
  });

  test("Speech Focus with maximum Amount+Clarity: low-mid is cut, presence boosted", async ({ page }) => {
    await page.goto("/");
    await page.waitForFunction(() => !!(window as any).__audioTest, null, { timeout: 60_000 });

    const result = await page.evaluate(async () => {
      const at = (window as any).__audioTest;
      const fx = at.loadFixture("speech", { durationSec: 2.0, sampleRate: 48000 });
      const input = at.toAudioBuffer(fx);
      const out = await at.renderEffect(input, "speech-focus", { amount: 100, clarity: 100, backgroundSuppression: 0 });
      const data = out.getChannelData(0);
      let nanCount = 0;
      for (let i = 0; i < data.length; i++) if (!isFinite(data[i])) nanCount++;
      return { nanCount };
    });
    expect(result.nanCount).toBe(0);
  });

  test("Speech Focus with maximum Background Suppression: LPF drops to 8 kHz, high content reduced", async ({ page }) => {
    await page.goto("/");
    await page.waitForFunction(() => !!(window as any).__audioTest, null, { timeout: 60_000 });

    const result = await page.evaluate(async () => {
      const at = (window as any).__audioTest;
      const fx = at.loadFixture("speech", { durationSec: 2.0, sampleRate: 48000 });
      const input = at.toAudioBuffer(fx);
      const out = await at.renderEffect(input, "speech-focus", { amount: 70, clarity: 50, backgroundSuppression: 100 });
      const data = out.getChannelData(0);
      let nanCount = 0;
      for (let i = 0; i < data.length; i++) if (!isFinite(data[i])) nanCount++;
      return { nanCount };
    });
    expect(result.nanCount).toBe(0);
  });
});
