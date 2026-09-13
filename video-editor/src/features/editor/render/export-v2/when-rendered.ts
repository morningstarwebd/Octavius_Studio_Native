/**
 * export-v2/when-rendered.ts
 *
 * Encapsulated render-readiness detection for the Remotion Player.
 *
 * The "two frameupdate" policy is hidden behind createReadinessSignal().
 * If Remotion changes its internal behavior, only this function changes.
 * The rest of the export system doesn't know or care.
 *
 * Why not waitTwoFrames()?
 *   - Fixed RAF count is a heuristic that can fail with heavy GPU effects
 *   - frameupdate is event-driven: we wait for Remotion to actually report a frame change
 *
 * Why not MutationObserver?
 *   - WebGL draws into the same canvas without DOM mutation
 *   - Video frames advance without DOM mutation
 *   - DOM mutation is unreliable as a readiness signal
 */

import type { PlayerRef } from "@remotion/player";

/**
 * Creates a readiness function that waits for the Remotion Player
 * to finish rendering the current frame after seekTo().
 *
 * Policy (encapsulated):
 *   1. Wait for two `frameupdate` events (player settled on new frame)
 *   2. Safety timeout prevents infinite hangs
 *
 * To change the readiness policy, modify this function only.
 */
export function createReadinessSignal(playerRef: PlayerRef): () => Promise<void> {
  return () =>
    new Promise<void>((resolve) => {
      let resolved = false;
      let updates = 0;

      const done = () => {
        if (resolved) return;
        resolved = true;
        playerRef.removeEventListener("frameupdate", onFrame);
        resolve();
      };

      const onFrame = () => {
        updates++;
        // Two frameupdate events = player has settled on the new frame
        if (updates >= 2) done();
      };

      playerRef.addEventListener("frameupdate", onFrame);

      // Safety timeout (2s) — prevents infinite hangs if
      // frameupdate never fires (e.g. empty composition)
      setTimeout(done, 2000);
    });
}
