import { defineConfig, devices } from "@playwright/test";

/**
 * Playwright config for runtime audio certification.
 *
 * Boots a dev server with __AUDIO_TEST__ forced on, drives the editor with
 * headless Chromium, and exercises the window.__audioTest API against a real
 * AudioContext / OfflineAudioContext / AudioWorklet.
 *
 * Usage:
 *   npx playwright install chromium --with-deps
 *   npx playwright test --config=playwright.audio.config.ts
 */
export default defineConfig({
  testDir: "./tests/audio/browser",
  fullyParallel: false, // sequential — worklets contend for the audio thread
  workers: 1,
  retries: 0,
  reporter: [["list"], ["json", { outputFile: "playwright-audio-report.json" }]],
  timeout: 120_000,
  expect: { timeout: 15_000 },
  use: {
    baseURL: "http://127.0.0.1:3100",
    trace: "retain-on-failure",
    screenshot: "only-on-failure",
    video: "retain-on-failure",
  },
  projects: [
    {
      name: "chromium",
      use: {
        ...devices["Desktop Chrome"],
        launchOptions: {
          args: [
            "--autoplay-policy=no-user-gesture-required",
            "--use-fake-ui-for-media-stream",
            // SwiftShader for software WebGL2 — parity tests need it
            "--use-gl=angle",
            "--use-angle=swiftshader",
            "--enable-unsafe-swiftshader",
          ],
        },
      },
    },
  ],
  webServer: {
    command: "npm run dev -- -p 3100",
    url: "http://127.0.0.1:3100",
    timeout: 180_000,
    reuseExistingServer: !process.env.CI,
    env: {
      NEXT_PUBLIC_AUDIO_TEST: "1",
    },
  },
});
