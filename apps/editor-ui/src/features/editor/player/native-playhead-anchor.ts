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
 * `(sequence, anchor_playhead_ms, playback_rate, playing)`. The browser stamps the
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

function anchorSequence(value: unknown): number | null {
	return typeof value === "number" && Number.isFinite(value) ? value : null;
}

/**
 * Stamp the browser receive-time and stash the anchor. Idempotent — late
 * arrivals from a previous lifetime are discarded by the generation check in
 * {@link installNativeAnchor}.
 *
 * Sequenced transitions are also ordered here: an anchor carrying an older
 * transport sequence than the stored anchor is stale and must not move the
 * authoritative playhead backward. The newest generation may arrive through
 * either the anchor event or a newer command/tick snapshot, so equal
 * sequences refresh the baseline. Anchors without a sequence are accepted
 * for compatibility with older payloads.
 */
function setAnchor(anchor: NativePlaybackAnchor): boolean {
	const sequence = anchorSequence(anchor.sequence);
	const current = stored ? anchorSequence(stored.anchor.sequence) : null;
	if (sequence !== null && current !== null && sequence < current) {
		return false;
	}
	stored = { anchor, anchorReceivedAt: performance.now() };
	for (const listener of [...listeners]) listener(anchor);
	return true;
}

/**
 * Adopt a sequenced transport snapshot as the authoritative anchor when it is
 * newer than the stored anchor. Responses, ticks, and transition events
 * travel on separate asynchronous paths; sequencing is what prevents a late
 * snapshot from overwriting a newer transition.
 */
export function adoptTransportAnchor(anchor: NativePlaybackAnchor): boolean {
	return setAnchor(anchor);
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
 * treated as zero regardless of the stored playback rate.
 */
/**
 * Pure anchor derivation, extracted so the rAF clock and tests can evaluate
 * any timestamp — not just the instant of the call.
 */
export function deriveAnchorPlayheadMs(
	anchor: NativePlaybackAnchor,
	receivedAtMs: number,
	nowMs: number,
): number {
	const elapsedMs = nowMs - receivedAtMs;
	const rate = anchor.playing ? anchor.playback_rate : 0;
	const raw = anchor.anchor_playhead_ms + elapsedMs * rate;
	// Paused: the engine only folds while advancing, and `pause` already froze
	// the WRAPPED position into the anchor, so return it untouched. Folding a
	// paused anchor could otherwise make a seek outside the loop jump on read.
	if (!anchor.playing) return raw;
	// Same predicate and fold as `PlaybackEngine::loop_wrap` (engine.rs):
	// usable loop = enabled AND a non-empty range; overshoot is preserved as
	// `in + (raw - out) % span`, so the out-point frame is neither skipped nor
	// repeated. A missing/NaN field fails the `span > 0` check and falls back to
	// linear extrapolation instead of producing NaN.
	const span = anchor.loop_out_ms - anchor.loop_in_ms;
	if (!anchor.loop_enabled || !(span > 0)) return raw;
	if (raw < anchor.loop_out_ms) return raw;
	return Math.max(0, anchor.loop_in_ms + ((raw - anchor.loop_out_ms) % span));
}

/**
 * Read the continuous playhead at an explicit timestamp. `null` until the
 * first anchor arrives, so callers can distinguish "not installed" from
 * "anchor at 0".
 */
export function readNativePlayheadAt(nowMs: number): number | null {
	if (stored === null) return null;
	const { anchor, anchorReceivedAt } = stored;
	const derived = deriveAnchorPlayheadMs(anchor, anchorReceivedAt, nowMs);
	// Preview-stall clamp: extrapolation must not run unboundedly ahead of
	// actually presented frames. While playing, cap the derived position at
	// the last presented PTS plus a small allowance (two frame intervals,
	// clamped). Healthy playback presents lead frames ahead of the derived
	// position, so the cap does not bind; a stalled preview freezes the
	// playhead near the last presented frame instead of drifting away.
	if (!anchor.playing || presentedFrame === null) return derived;
	const intervalMs = presentedFrame.timestampMs - presentedFrame.prevTimestampMs;
	const allowanceMs =
		intervalMs > 0 && intervalMs < 1000
			? Math.min(120, Math.max(16, intervalMs * 2))
			: 100;
	return Math.min(derived, presentedFrame.timestampMs + allowanceMs);
}

/** Last actually presented frame PTS (ms), fed by the WebGPU canvas. */
let presentedFrame: { timestampMs: number; prevTimestampMs: number } | null = null;

/** Record a presented frame so the playhead reader can clamp to preview. */
export function notePresentedFrame(timestampUs: number): void {
	const timestampMs = timestampUs / 1000;
	presentedFrame = {
		timestampMs,
		prevTimestampMs: presentedFrame ? presentedFrame.timestampMs : timestampMs,
	};
}

/** Snapshot returned by {@link freezeAnchorAtCurrentPosition} for rollback. */
export interface FrozenAnchorSnapshot {
	anchor: NativePlaybackAnchor;
	derivedMs: number;
}

/**
 * Freeze the extrapolated playhead at its current derived position by
 * adopting a paused anchor with the same sequence. Used at pause intent
 * time so the visible playhead stops immediately instead of extrapolating
 * until the authoritative pause response arrives. Returns the pre-freeze
 * anchor plus derived position for rollback on intent failure.
 */
export function freezeAnchorAtCurrentPosition(): FrozenAnchorSnapshot | null {
	if (!stored || !stored.anchor.playing) return null;
	const derivedMs = deriveAnchorPlayheadMs(
		stored.anchor,
		stored.anchorReceivedAt,
		performance.now(),
	);
	const prevAnchor = stored.anchor;
	stored = {
		anchor: { ...prevAnchor, anchor_playhead_ms: derivedMs, playing: false },
		anchorReceivedAt: performance.now(),
	};
	for (const listener of [...listeners]) listener(stored.anchor);
	return { anchor: prevAnchor, derivedMs };
}

/** Roll back a freeze: resume extrapolation from the frozen position. */
export function restoreFrozenAnchor(snapshot: FrozenAnchorSnapshot | null): void {
	if (!snapshot) return;
	stored = {
		anchor: { ...snapshot.anchor, anchor_playhead_ms: snapshot.derivedMs },
		anchorReceivedAt: performance.now(),
	};
	for (const listener of [...listeners]) listener(stored.anchor);
}

export function readNativePlayheadMs(): number | null {
	return readNativePlayheadAt(performance.now());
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
				sequence: t.sequence,
				anchor_playhead_ms: t.playhead_ms,
				anchor_epoch_ms: 0,
				playback_rate: t.playback_rate,
				playing: t.playing,
				loop_enabled: t.loop_enabled,
				loop_in_ms: t.loop_in_ms,
				loop_out_ms: t.loop_out_ms,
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
	presentedFrame = null;
	listeners.clear();
}
