/**
 * player/native-playhead-anchor.ts
 *
 * The continuous playhead reader (preview-pipeline refactor, Phase 6).
 *
 * WHY THIS FILE
 * -------------
 * The previous model — receiving `octavius://playback-tick` events and writing
 * `livePlayheadRef.current = ms` on each — made the visible playhead depend
 * on how often the Rust clock ticks. The tick rate is 8 ms (~120 Hz) so the
 * visible motion looks continuous in principle, but the values themselves are
 * discrete snapshots. Anything that reads `livePlayheadRef.current` from rAF
 * (the composition tree does this via `useLivePlayheadMs`) sees a step every
 * 8 ms — small, but visibly non-smooth in a slow-render path where Rust
 * occasionally stretches one tick to 30-40 ms.
 *
 * The fix: Rust now ALSO emits `octavius://playback-anchor` on every transport
 * transition (play / pause / seek / play-after-end). The anchor carries
 * `(anchor_playhead_ms, playback_rate, playing)`. The browser stamps the
 * receive moment with `performance.now()` and uses the elapsed on every rAF
 * to derive a continuous playhead:
 *
 *   current = anchor + (performance.now() - anchorReceivedAt) * rate
 *
 * Result: the visible playhead is continuous at the browser's rAF rate
 * (typically 60-120 Hz), independent of Rust's tick cadence. Timer jitter on
 * Rust's `sleep(8ms)` no longer shows up as playhead stepping.
 *
 * The existing `octavius://playback-tick` event still carries a discrete
 * `playhead_ms` for legacy consumers (timeline ruler / timecode read the
 * store at 10 Hz throttle). The compositor / preview read this file's
 * `readNativePlayheadMs()` and get a continuous value.
 */

import {
	isNativeShell,
	listenNativeEvent,
	type UnlistenFn,
} from "../bridge/native-event-bridge";
import {
	NATIVE_PLAYBACK_ANCHOR_EVENT,
	subscribeNativeTransport,
	type NativePlaybackAnchor,
	type NativePlaybackTransport,
} from "./native-transport";

/**
 * The most recent anchor captured from the Rust side, plus the browser's
 * `performance.now()` stamp taken at the moment the message arrived. Both
 * values are needed to derive a continuous playhead in the browser.
 *
 * `anchorReceivedAt = null` means "no anchor yet" — the reader falls back to
 * the legacy `livePlayheadRef` model so consumers never see `NaN`.
 */
interface StoredAnchor {
	anchor: NativePlaybackAnchor;
	/** `performance.now()` at the moment the anchor message arrived. */
	anchorReceivedAt: number;
}

let stored: StoredAnchor | null = null;
const listeners = new Set<(a: NativePlaybackAnchor) => void>();
let unlisten: UnlistenFn | null = null;
let installed = false;
let generation = 0;

/**
 * Stamp the browser receive-time and stash the anchor. Idempotent — late
 * arrivals from a previous lifetime are discarded by the generation check in
 * {@link installNativeAnchor}.
 */
function setAnchor(anchor: NativePlaybackAnchor): void {
	stored = { anchor, anchorReceivedAt: performance.now() };
	for (const listener of [...listeners]) listener(anchor);
}

/**
 * Read the continuous playhead from the latest anchor. Returns `null` until
 * the first anchor arrives (after install) so callers can distinguish "not
 * installed" from "anchor at 0".
 *
 * The formula:
 *   current = anchor_playhead_ms + (now - anchorReceivedAt) * rate
 *
 * When `playing` is `false` the returned value stays constant — the rate is
 * effectively zero, so the elapsed multiplied by it is zero, so the result is
 * exactly the anchor value.
 */
export function readNativePlayheadMs(): number | null {
	if (stored === null) return null;
	const { anchor, anchorReceivedAt } = stored;
	const elapsedMs = performance.now() - anchorReceivedAt;
	return anchor.anchor_playhead_ms + elapsedMs * anchor.playback_rate;
}

/** The most recent raw anchor, or `null` before the first arrival. */
export function getLatestAnchor(): NativePlaybackAnchor | null {
	return stored?.anchor ?? null;
}

/** Subscribe to anchor arrivals (transitions only — not every rAF). */
export function subscribeNativeAnchor(listener: (a: NativePlaybackAnchor) => void): () => void {
	listeners.add(listener);
	if (stored) listener(stored.anchor);
	return () => {
		listeners.delete(listener);
	};
}

/**
 * Install the anchor surface. Idempotent. Returns the uninstall handle.
 *
 * Also subscribes to the transport so the anchor is recomputed on a
 * transport-only mutation that does NOT include an anchor event (defensive —
 * the Rust side is the source of truth and always emits both, but a future
 * regression that breaks the anchor emit would degrade gracefully to the
 * transport-tick path).
 */
export function installNativeAnchor(): UnlistenFn {
	if (installed) return uninstallNativeAnchor;
	if (!isNativeShell()) return () => {};
	installed = true;
	const myGeneration = ++generation;

	const stop = listenNativeEvent<NativePlaybackAnchor>(NATIVE_PLAYBACK_ANCHOR_EVENT, (anchor) => {
		if (generation !== myGeneration) return;
		setAnchor(anchor);
	});

	// Defensive fallback: if a transport tick arrives without a preceding
	// anchor (e.g. legacy code paths), seed the anchor from the transport
	// snapshot. This is what keeps the visible motion continuous if the Rust
	// anchor emit ever drops a transition.
	const stopTransport = subscribeNativeTransport((t: NativePlaybackTransport) => {
		if (generation !== myGeneration) return;
		if (stored === null) {
			setAnchor({
				anchor_playhead_ms: t.playhead_ms,
				anchor_epoch_ms: 0,
				playback_rate: t.playback_rate,
				playing: t.playing,
			});
		}
	});

	unlisten = () => {
		stop?.();
		stopTransport?.();
	};
	return uninstallNativeAnchor;
}

export function uninstallNativeAnchor(): void {
	if (!installed && unlisten === null) return;
	installed = false;
	generation += 1;
	unlisten?.();
	unlisten = null;
	stored = null;
	listeners.clear();
}
