/**
 * harness.spec.ts
 * ─────────────────────────────────────────────────────────────
 * Smoke test for the audio runtime certification harness.
 *
 * Boots the editor, drives a deterministic 1 kHz sine fixture through
 * window.__audioTest.renderEffect('amplify-gain', { gainDb: 6 }), and asserts:
 *   - the harness API is mounted
 *   - the offline render returns a real AudioBuffer
 *   - rendered peak tracks the expected 6 dB gain (input × 10^(6/20) ≈ 2x)
 *   - peak-to-peak time matches the input duration
 *
 * If this fails, no further runtime certification can be trusted.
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
    };
  }
}

test.describe("Audio certification harness", () => {
  test("window.__audioTest is mounted in dev", async ({ page }) => {
    await page.goto("/");
    // Wait for harness mount.
    await page.waitForFunction(() => !!(window as any).__audioTest, null, { timeout: 60_000 });
  });

  test("amplify-gain +6 dB on 1 kHz sine: output peak ≈ input peak × 10^(6/20)", async ({ page }) => {
    await page.goto("/");
    await page.waitForFunction(() => !!(window as any).__audioTest, null, { timeout: 60_000 });

    // Drive the entire pipeline inside the page so we exercise the real
    // AudioContext path. Capture a structured result back to the test.
    const result = await page.evaluate(async () => {
      const at = (window as any).__audioTest;
      // 1 kHz sine, 0.2 s, amplitude 0.5 → peak ≈ -6 dBFS = 0.5 linear.
      const fixture = at.loadFixture("sine", { freq: 1000, durationSec: 0.2, amplitude: 0.5 });
      const inputBuffer = at.toAudioBuffer(fixture);
      const inMetrics = at.getAudioMetrics(inputBuffer);
      const out = await at.renderEffect(inputBuffer, "amplify-gain", { gainDb: 6, channelLink: true });
      const outMetrics = at.getAudioMetrics(out);
      return {
        inPeakDb: inMetrics.peak.db,
        outPeakDb: outMetrics.peak.db,
        inDuration: inMetrics.durationSec,
        outDuration: outMetrics.durationSec,
        gainDb: outMetrics.peak.db - inMetrics.peak.db,
        liveKinds: at.liveKinds(),
      };
    });

    // Input: 0.5 linear → -6.02 dBFS.
    expect(Math.abs(result.inPeakDb - -6.02)).toBeLessThan(0.5);
    // +6 dB gain applied → output peak should be ~0 dBFS.
    expect(Math.abs(result.gainDb - 6)).toBeLessThan(0.5);
    // Duration preserved.
    expect(Math.abs(result.inDuration - result.outDuration)).toBeLessThan(0.01);
    // Amplify-gain is in the production set.
    expect(result.liveKinds).toContain("amplify-gain");
  });
});
