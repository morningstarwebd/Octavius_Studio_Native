/**
 * audio/test-harness/mount.ts
 * ─────────────────────────────────────────────────────────────
 * Dev/test-only mount of window.__audioTest. Imported once from the editor's
 * bootstrap in dev or test mode. Stripped from production builds by the
 * Next.js tree-shaker + the explicit DEV/test gate.
 */

import { mountAudioTestApi } from "./audio-test-api";

declare global {
  interface Window {
    __audioTest?: ReturnType<typeof mountAudioTestApi> extends infer T ? T : never;
    __AUDIO_TEST__?: boolean;
  }
}

let mounted = false;

/**
 * Mount the audio test API if any of the following are true:
 *   - import.meta.env.DEV (Next.js dev mode)
 *   - window.__AUDIO_TEST__ is explicitly true (set by the Playwright harness
 *     before page navigation, so the mount survives any build that drops DEV)
 *   - a query string ?audioTest=1 is present (useful for ad-hoc manual tests)
 */
export function maybeMountAudioTestApi(): void {
  if (typeof window === "undefined") return;
  if (mounted) return;
  if ((window as any).__audioTest) {
    mounted = true;
    return;
  }
  const dev = (() => {
    try {
      return (import.meta as any)?.env?.DEV === true;
    } catch {
      return false;
    }
  })();
  const forced = (window as any).__AUDIO_TEST__ === true;
  const qp = typeof window !== "undefined" && new URLSearchParams(window.location.search).get("audioTest") === "1";
  if (!dev && !forced && !qp) return;
  mountAudioTestApi();
  mounted = true;
}
