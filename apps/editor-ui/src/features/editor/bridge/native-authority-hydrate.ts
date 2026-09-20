/**
 * bridge/native-authority-hydrate.ts
 *
 * Shared post-gesture hydration for native-authority flows (plan V2
 * Phases 2–3 cutover: undo, redo, paste, open).
 *
 * SEQUENCE (every step is load-bearing):
 *   1. TS-local `LOAD_PROJECT` with `skipHistory` — the Rust reducer rejects
 *      LoadProject by design, so a facade round-trip would be a pointless
 *      IPC returning false. `skipHistory` keeps the dead TS stacks from
 *      growing (they are reset next).
 *   2. `resetHistory()` — the TS stacks describe edits the native store has
 *      already superseded; keeping them would let a later local undo restore
 *      a state neither store owns.
 *   3. Keyframe re-hydration (module mirror outside the project JSON shape).
 *   4. Clock sync — undo/redo/paste rewrite playhead-adjacent truth outside
 *      the transport commands.
 *   5. Audio freshness reset — the mixed buffer describes the pre-hydrate
 *      project; the next play must re-render.
 *   6. History snapshot refresh — undo/redo buttons read native truth in
 *      the shell. Rejections propagate to the caller (Lock 7 reporting).
 */

import { engineStore } from "../engine/engine-core";
import { hydrateFromProject } from "../store/use-keyframe-store";
import { syncStoreTruthToNativeClock } from "../player/native-transport-driver";
import { markNativeAudioStale } from "../player/native-audio-driver";
import { refreshNativeHistoryState } from "./native-history-state";

/**
 * Apply Rust project truth to the local stores after a native-authority
 * gesture. Resolves after the history snapshot refreshes.
 */
export async function hydrateFromNativeProject(
	project: Record<string, unknown>,
): Promise<void> {
	engineStore.dispatch(
		{ type: "LOAD_PROJECT", payload: { project } } as never,
		{ skipHistory: true },
	);
	engineStore.resetHistory();
	const keyframes = (project as { keyframesByClip?: Record<string, never> })
		.keyframesByClip;
	hydrateFromProject(keyframes as never);
	syncStoreTruthToNativeClock();
	markNativeAudioStale();
	await refreshNativeHistoryState();
}
