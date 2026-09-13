/**
 * gain-channels.spec.ts
 * ─────────────────────────────────────────────────────────────────────────────
 * P2 — unlinked per-channel gain routing, rendered through REAL Web Audio.
 *
 * Locks the user-visible contract:
 *   - channelLink ON  → one gain moves L and R together
 *   - channelLink OFF → leftGainDb drives ONLY channel 0, rightGainDb ONLY
 *     channel 1 (splitter → per-channel gains → merger topology)
 *   - a MONO source in unlinked mode must upmix to stereo first, or Right
 *     Gain would be inaudible (the right channel wouldn't exist)
 *
 * These run in the browser via window.__audioTest (Playwright audio config)
 * because Node has no Web Audio implementation.
 */

import { test, expect } from "@playwright/test";

declare global {
  interface Window {
    __audioTest?: {
      loadFixture: (kind: string, opts?: Record<string, any>) => any;
      toAudioBuffer: (fx: any) => AudioBuffer;
      renderEffect: (input: AudioBuffer, kind: string, params?: Record<string, any>, extraTailSec?: number) => Promise<AudioBuffer>;
      getAudioMetrics: (buf: AudioBuffer) => any;
    };
  }
}

/** Channel peaks in dB, per channel, of an AudioBuffer measured in-page. */
async function channelPeakDb(page: import("@playwright/test").Page, buf: AudioBuffer): Promise<[number, number]> {
  return page.evaluate((b) => {
    const peaks: number[] = [];
    for (let ch = 0; ch < b.numberOfChannels; ch++) {
      const d = b.getChannelData(ch);
      let p = 0;
      for (let i = 0; i < d.length; i++) {
        const a = Math.abs(d[i]);
        if (a > p) p = a;
      }
      peaks.push(20 * Math.log10(Math.max(p, 1e-9)));
    }
    return peaks as [number, number];
  }, buf);
}

/** Baseline: render the same fixture DRY (identity params) so assertions
 *  compare against the fixture's own measured peaks, not assumed ones. */
async function dryPeaks(page: import("@playwright/test").Page, fixtureOpts: Record<string, any>): Promise<[number, number]> {
  const dry = await page.evaluate(async (opts) => {
    const at = (window as any).__audioTest;
    const fx = at.loadFixture("stereoLR", opts);
    const input = at.toAudioBuffer(fx);
    return at.renderEffect(input, "amplify-gain", { channelLink: true, gainDb: 0 });
  }, fixtureOpts);
  return channelPeakDb(page, dry);
}

const FIXTURE = { durationSec: 0.2 };

test.describe("Gain per-channel routing", () => {
  test("channelLink OFF: leftGainDb +6 dB affects ONLY the left channel", async ({ page }) => {
    await page.goto("/");
    await page.waitForFunction(() => !!(window as any).__audioTest, null, { timeout: 60_000 });

    const dry = await dryPeaks(page, FIXTURE);
    const out = await page.evaluate(async (opts) => {
      const at = (window as any).__audioTest;
      // Stereo fixture with DIFFERENT L/R content (L = 440 Hz, R = 660 Hz).
      const fx = at.loadFixture("stereoLR", opts);
      const input = at.toAudioBuffer(fx);
      return at.renderEffect(input, "amplify-gain", {
        channelLink: false,
        leftGainDb: 6,
        rightGainDb: 0,
      });
    }, FIXTURE);
    const [lDb, rDb] = await channelPeakDb(page, out);
    // L was boosted +6 dB; R passed through untouched. If the routing bleeds,
    // R will also show ~+6 dB.
    expect(Math.abs(lDb - (dry[0] + 6))).toBeLessThan(0.5);
    expect(Math.abs(rDb - dry[1])).toBeLessThan(0.5);
  });

  test("channelLink OFF: rightGainDb −6 dB affects ONLY the right channel", async ({ page }) => {
    await page.goto("/");
    await page.waitForFunction(() => !!(window as any).__audioTest, null, { timeout: 60_000 });

    const dry = await dryPeaks(page, FIXTURE);
    const out = await page.evaluate(async (opts) => {
      const at = (window as any).__audioTest;
      const fx = at.loadFixture("stereoLR", opts);
      const input = at.toAudioBuffer(fx);
      return at.renderEffect(input, "amplify-gain", {
        channelLink: false,
        leftGainDb: 0,
        rightGainDb: -6,
      });
    }, FIXTURE);
    const [lDb, rDb] = await channelPeakDb(page, out);
    expect(Math.abs(lDb - dry[0])).toBeLessThan(0.5);
    expect(Math.abs(rDb - (dry[1] - 6))).toBeLessThan(0.5);
  });

  test("channelLink ON: one gain moves BOTH channels equally", async ({ page }) => {
    await page.goto("/");
    await page.waitForFunction(() => !!(window as any).__audioTest, null, { timeout: 60_000 });

    const dry = await dryPeaks(page, FIXTURE);
    const out = await page.evaluate(async (opts) => {
      const at = (window as any).__audioTest;
      const fx = at.loadFixture("stereoLR", opts);
      const input = at.toAudioBuffer(fx);
      return at.renderEffect(input, "amplify-gain", {
        channelLink: true,
        gainDb: 6,
      });
    }, FIXTURE);
    const [lDb, rDb] = await channelPeakDb(page, out);
    expect(Math.abs(lDb - (dry[0] + 6))).toBeLessThan(0.5);
    expect(Math.abs(rDb - (dry[1] + 6))).toBeLessThan(0.5);
  });

  test("channelLink OFF on a MONO source: upmix must make Right Gain audible", async ({ page }) => {
    await page.goto("/");
    await page.waitForFunction(() => !!(window as any).__audioTest, null, { timeout: 60_000 });

    const out = await page.evaluate(async () => {
      const at = (window as any).__audioTest;
      // Mono fixture: 1 channel. Unlinked topology must upmix mono → stereo
      // (explicit 2ch "speakers") BEFORE splitting, or R would be silent.
      const fx = at.loadFixture("sine", { freq: 1000, durationSec: 0.2, amplitude: 0.5 });
      const input = at.toAudioBuffer(fx);
      return at.renderEffect(input, "amplify-gain", {
        channelLink: false,
        leftGainDb: 0,
        rightGainDb: -12,
      });
    });
    expect(out.numberOfChannels).toBe(2);
    const [lDb, rDb] = await channelPeakDb(page, out);
    // L: passthrough (−6 dBFS). R: −12 dB more → −18 dBFS. A dead R channel
    // (missing upmix/split wiring) measures −∞ and fails the −18 assertion.
    expect(Math.abs(lDb - -6.02)).toBeLessThan(0.5);
    expect(Math.abs(rDb - -18.06)).toBeLessThan(0.5);
  });
});
