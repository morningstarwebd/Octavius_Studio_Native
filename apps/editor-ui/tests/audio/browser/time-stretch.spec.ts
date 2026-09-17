/**
 * time-stretch.spec.ts — Browser runtime certification for Time Stretch.
 *
 * Exercises the real AudioContext + WSOLA path via window.__audioTest's
 * applyTimeStretch. Asserts duration, pitch preservation, and the
 * preservePitch=false native-playbackRate path.
 *
 * This is the second tier of certification (after Node unit tests in
 * tests/wsola.test.ts and tests/time-stretch-apply.test.ts).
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
      applyTimeStretch: (
        input: AudioBuffer,
        params: { speedPct: number; preservePitch: boolean; quality?: "draft" | "balanced" | "high" }
      ) => { source: AudioBuffer; durationSec: number; playbackRate: number; prerendered: boolean };
    };
  }
}

test.describe("Time Stretch runtime", () => {
  test("time-stretch is now a production-status effect in the registry", async ({ page }) => {
    await page.goto("/");
    await page.waitForFunction(() => !!(window as any).__audioTest, null, { timeout: 60_000 });
    const live = await page.evaluate(() => (window as any).__audioTest.liveKinds());
    expect(live).toContain("time-stretch");
  });

  test("preservePitch=true, 50% speed: duration ~2× input, pitch preserved", async ({ page }) => {
    await page.goto("/");
    await page.waitForFunction(() => !!(window as any).__audioTest, null, { timeout: 60_000 });

    const result = await page.evaluate(async () => {
      const at = (window as any).__audioTest;
      const fx = at.loadFixture("sine", { freq: 440, durationSec: 1.0, sampleRate: 48000, amplitude: 0.7 });
      const input = at.toAudioBuffer(fx);
      const inMetrics = at.getAudioMetrics(input);
      const out = at.applyTimeStretch(input, { speedPct: 50, preservePitch: true, quality: "balanced" });
      const outMetrics = at.getAudioMetrics(out.source);
      return {
        inDuration: inMetrics.durationSec,
        outDuration: out.durationSec,
        inPitch: inMetrics.pitch.hz,
        outPitch: outMetrics.pitch.hz,
        outConf: outMetrics.pitch.confidence,
        prerendered: out.prerendered,
        playbackRate: out.playbackRate,
      };
    });

    expect(result.prerendered).toBe(true);
    expect(result.playbackRate).toBe(1);
    // Duration: 1 sec input, 50% speed → 2 sec output (±5%).
    expect(result.outDuration).toBeGreaterThan(1.9);
    expect(result.outDuration).toBeLessThan(2.1);
    // Pitch preserved within ±15 Hz.
    expect(result.outPitch).toBeGreaterThan(425);
    expect(result.outPitch).toBeLessThan(455);
  });

  test("preservePitch=true, 200% speed: duration ~0.5× input, pitch preserved", async ({ page }) => {
    await page.goto("/");
    await page.waitForFunction(() => !!(window as any).__audioTest, null, { timeout: 60_000 });

    const result = await page.evaluate(async () => {
      const at = (window as any).__audioTest;
      const fx = at.loadFixture("sine", { freq: 440, durationSec: 1.0, sampleRate: 48000, amplitude: 0.7 });
      const input = at.toAudioBuffer(fx);
      const out = at.applyTimeStretch(input, { speedPct: 200, preservePitch: true, quality: "balanced" });
      const outMetrics = at.getAudioMetrics(out.source);
      return {
        outDuration: out.durationSec,
        outPitch: outMetrics.pitch.hz,
      };
    });
    expect(result.outDuration).toBeGreaterThan(0.45);
    expect(result.outDuration).toBeLessThan(0.55);
    // Faster playback is harder for autocorrelation; ±30 Hz tolerance.
    expect(result.outPitch).toBeGreaterThan(410);
    expect(result.outPitch).toBeLessThan(470);
  });

  test("preservePitch=false, 50% speed: source unchanged, playbackRate=0.5, no pre-render", async ({ page }) => {
    await page.goto("/");
    await page.waitForFunction(() => !!(window as any).__audioTest, null, { timeout: 60_000 });

    const result = await page.evaluate(async () => {
      const at = (window as any).__audioTest;
      const fx = at.loadFixture("sine", { freq: 440, durationSec: 1.0, sampleRate: 48000, amplitude: 0.7 });
      const input = at.toAudioBuffer(fx);
      const out = at.applyTimeStretch(input, { speedPct: 50, preservePitch: false });
      return {
        prerendered: out.prerendered,
        playbackRate: out.playbackRate,
        durationSec: out.durationSec,
        sameSource: out.source === input,
      };
    });
    expect(result.prerendered).toBe(false);
    expect(result.playbackRate).toBe(0.5);
    expect(result.sameSource).toBe(true);
    // Duration: 1 sec / 0.5 = 2 sec (the playbackRate interpretation).
    expect(result.durationSec).toBeGreaterThan(1.9);
    expect(result.durationSec).toBeLessThan(2.1);
  });

  test("quality=high vs quality=draft: both produce valid (non-NaN) output", async ({ page }) => {
    await page.goto("/");
    await page.waitForFunction(() => !!(window as any).__audioTest, null, { timeout: 60_000 });

    const result = await page.evaluate(async () => {
      const at = (window as any).__audioTest;
      const fx = at.loadFixture("sine", { freq: 440, durationSec: 1.0, sampleRate: 48000, amplitude: 0.7 });
      const input = at.toAudioBuffer(fx);
      const draft = at.applyTimeStretch(input, { speedPct: 50, preservePitch: true, quality: "draft" });
      const high = at.applyTimeStretch(input, { speedPct: 50, preservePitch: true, quality: "high" });
      const scanForNaN = (buf: AudioBuffer) => {
        const data = buf.getChannelData(0);
        for (let i = 0; i < data.length; i++) {
          if (!isFinite(data[i])) return i;
        }
        return -1;
      };
      return {
        draftNaN: scanForNaN(draft.source),
        highNaN: scanForNaN(high.source),
      };
    });
    expect(result.draftNaN).toBe(-1);
    expect(result.highNaN).toBe(-1);
  });
});
