/**
 * player/native-preview-scrub.ts
 *
 * GATE 1.3 (follow-up) — the on-demand frame path.
 *
 * THE GAP THIS CLOSES
 * -------------------
 * `octavius://preview-frame` only streams while the transport is **playing** (the
 * Rust render loop is gated on `preview.enabled && playing`). So the moment the
 * user pauses — or scrubs while paused — the monitor keeps showing the last frame
 * from the last playing moment. A preview that freezes when you pause is not a
 * preview you can compare anything against.
 *
 * `octavius_render_frame` exists for exactly this (lib.rs: "Scrub/seek frames are
 * requested on demand"). This module is what requests them.
 *
 * WHEN A FRAME IS REQUESTED
 * -------------------------
 * Event-driven, never polled. The trigger is a **transport snapshot that is not
 * playing**, which covers every case in one rule:
 *   - pause (via the command or the clock's final tick) → the exact frame at the
 *     pause position, replacing the approximate last-streamed one;
 *   - seek while paused → the frame at the new position;
 *   - step-frame while paused → same;
 *   - enabling preview while already paused → the toggle calls `refreshNow()`.
 * While playing, nothing is requested: the stream is already delivering frames,
 * and an on-demand request would render the same pixels a second time.
 *
 * COALESCING — why not one request per playhead change
 * ----------------------------------------------------
 * A drag-scrub emits a seek per pointer move. Requesting a frame for each would
 * queue dozens of full renders the user never sees, and they could arrive out of
 * order. So at most **one request is in flight**, and while it is, only the
 * **latest** target is remembered — intermediate positions are dropped because
 * only the newest is worth rendering. That also bounds the queue at one by
 * construction, so a slow render cannot back up.
 *
 * WHAT IT DOES NOT DO
 * -------------------
 * It never writes the playhead, the store or the project — it only produces
 * pixels, through the mirror's single writer. There is no timer here and no
 * second clock: the requested time always comes from the transport's own snapshot
 * or from the authoritative playhead ref.
 */

import { isNativeShell } from "../bridge/native-event-bridge";
import { livePlayheadRef } from "./live-playhead";
import {
	NATIVE_BUILD_REV,
	type NativePreviewImage,
	isNativePreviewInstalled,
	publishNativePreviewImage,
	retryNativePreviewStream,
} from "./native-preview";
import {
	cancelInFlightNativePreviewRender,
	isNativePreviewEnabled,
	requestNativeFrame,
} from "./native-preview-driver";
import {
	getNativeTransport,
	type NativePlaybackTransport,
} from "./native-transport";

/**
 * Matches the Rust `RENDER_SUPERSEDED_MESSAGE`: a newer preview request made
 * this one obsolete mid-flight. Benign by design — a newer frame is on its
 * way, so nothing is published and nothing is reported.
 */
export const SUPERSEDED_RENDER_MESSAGE = "preview render superseded by newer request" as const;

/** Slices whose mutation can change program-monitor pixels. */
const RENDER_RELEVANT_SLICES = new Set([
	"clips",
	"tracks",
	"sequences",
	"transitions",
	"effects",
	"keyframesByClip",
	"fonts",
	"mediaAssets",
	"background",
	"globalGrading",
	"project",
]);

/**
 * True when a `project-changed` payload can alter rendered pixels. Transport
 * mirrors (`ui`, selection, zoom) never do.
 */
export function isRenderRelevantChange(changed: readonly string[]): boolean {
	return changed.some((slice) => RENDER_RELEVANT_SLICES.has(slice));
}

/** Everything the scrubber touches, injectable so the coalescing is testable. */
export interface NativePreviewScrubDeps {
	/** Render one frame at `timeMs`. Resolves `null` outside the shell. */
	requestFrame: (timeMs: number) => Promise<NativePreviewImage | null>;
	/** Hand the pixels to the mirror. */
	publish: (image: NativePreviewImage) => void;
	/** Whether the render loop is on. */
	isEnabled: () => boolean;
	/** Whether the mirror is still installed. */
	isInstalled: () => boolean;
	/** The authoritative playhead, for the explicit "refresh now" path. */
	playheadMs: () => number;
	/** Whether the native transport is playing. While playing, the stream owns pixels. */
	isPlaying?: () => boolean;
	/** Retry a failed live subscription. Called at most once per transport transition. */
	retryStream?: () => void;
	/** Called when a request rejects. */
	onError?: (err: unknown) => void;
	/**
	 * Out-of-band cancel for the in-flight render (optional, so the pure
	 * coalescing tests inject only the core deps). The shell supersedes an
	 * in-flight render only when the preview generation moves; without this a
	 * slow request (bad media decode) would block the queued newest target
	 * until it settles on its own. Fired at most once per queued wait.
	 */
	cancelInFlight?: () => void;
}

export interface NativePreviewScrubber {
	/** Request a frame at `timeMs`, coalescing with anything in flight. */
	refreshAt(timeMs: number): void;
	/**
	 * React to an applied transport snapshot. Requests a frame **only when it is
	 * not playing**, which is the whole trigger rule.
	 */
	noteTransport(transport: NativePlaybackTransport): void;
	/** Request a frame at the current authoritative playhead. */
	refreshNow(): void;
	/** True while a request is in flight (diagnostics and tests). */
	isBusy(): boolean;
}

export function createNativePreviewScrubber(
	deps: NativePreviewScrubDeps,
): NativePreviewScrubber {
	/** The target waiting behind the in-flight request. `null` = nothing queued. */
	let queuedMs: number | null = null;
	let inFlight = false;
	let requestEpoch = 0;
	let lastStreamRetrySequence: number | null = null;
	/** One cancel per queued wait: see the `inFlight` branch of `refreshAt`. */
	let cancelSent = false;

	function invalidateRequests(): void {
		requestEpoch += 1;
		queuedMs = null;
	}

	async function drain(firstMs: number): Promise<void> {
		inFlight = true;
		let target: number | null = firstMs;
		try {
			while (target !== null) {
				const startedEpoch = requestEpoch;
				// Each issued request can be cancelled at most once (by a newer
				// target queued while it runs); re-arm that per request here.
				cancelSent = false;
				// D1: shell-only console trace (proof or not) — what was asked.
				if (isNativeShell()) {
					console.log(`[octavius-diag ${NATIVE_BUILD_REV}] scrub requesting frame at ${target}`);
				}
				let image: NativePreviewImage | null = null;
				try {
					image = await deps.requestFrame(target);
				} catch (err) {
					// A superseded render is the coordinator working as designed
					// (a newer request won) — drop it silently and let the
					// queued/newer target proceed. Tauri rejections arrive as
					// either an `Error` or a raw string, so check both.
					const message =
						err instanceof Error ? err.message : typeof err === "string" ? err : "";
					if (message.includes(SUPERSEDED_RENDER_MESSAGE)) {
						target = queuedMs;
						queuedMs = null;
						continue;
					}
					// I.3 — surface it rather than swallowing it, and stop instead of
					// spinning on a pipe that is rejecting every call.
					deps.onError?.(err);
					break;
				}
				if (startedEpoch !== requestEpoch) {
					target = queuedMs;
					queuedMs = null;
					continue;
				}
				// A request can outlive Play, a newer scrub, preview off, or teardown.
				// Check all of those AT PUBLISH TIME: the `await` above lets any of
				// them slip in between, and publishing then would repaint a stale
				// frame over live playback or a released monitor.
				if (isNativeShell()) {
					console.log(
						`[octavius-diag ${NATIVE_BUILD_REV}] scrub frame back`,
						image
							? `${image.width}x${image.height} skipped=${(image.skipped_sources ?? []).length}`
							: "null",
						image && !deps.isEnabled() ? "(suppressed: disabled mid-flight)" : "",
					);
				}
				if (image && deps.isEnabled() && !(deps.isPlaying?.() ?? false)) deps.publish(image);
				target = queuedMs;
				queuedMs = null;
			}
		} finally {
			// Clear the queue even on the error path: a target captured before a
			// failure must not be resurrected by the next call.
			queuedMs = null;
			inFlight = false;
		}
	}

	/**
	 * Request a frame at `timeMs`, coalescing with anything in flight.
	 *
	 * A plain closure rather than a method so the returned object can be
	 * destructured or passed as a callback without losing its receiver.
	 */
	function refreshAt(timeMs: number): void {
		// Two cheap gates. Without the enabled check the scrub would render frames
		// the user switched off; without the installed check it would render into
		// a mirror that is gone.
		if (!deps.isEnabled() || !deps.isInstalled()) return;
		// Play owns pixels through the live stream. Invalidate a paused request
		// before leaving, so its late response cannot overwrite live playback.
		if (deps.isPlaying?.() ?? false) {
			invalidateRequests();
			return;
		}
		// Every accepted target is its own epoch. A later Play, scrub, refresh,
		// or disable invalidates earlier responses before they can publish.
		invalidateRequests();

		if (inFlight) {
			// Latest wins: drop the intermediate position this call replaced.
			queuedMs = timeMs;
			// Cancel the in-flight render ONCE per queued wait: the bump makes
			// it reject benignly so the newest target starts now instead of
			// after a slow decode settles. Further moves while it dies just
			// replace the queued target — no second cancel.
			if (!cancelSent) {
				cancelSent = true;
				deps.cancelInFlight?.();
			}
			return;
		}
		void drain(timeMs);
	}

	return {
		refreshAt,

		noteTransport(transport: NativePlaybackTransport): void {
			// While playing the stream is authoritative and already delivering; an
			// on-demand request would render the same pixels twice. Invalidate
			// any paused request so a late response cannot overwrite the stream.
			// A failed subscription is also retried here, once per transition, so
			// playback itself restores live delivery instead of leaving it silent.
			if (transport.playing) {
				invalidateRequests();
				if (lastStreamRetrySequence !== transport.sequence) {
					lastStreamRetrySequence = transport.sequence;
					deps.retryStream?.();
				}
				return;
			}
			refreshAt(transport.playhead_ms);
		},

		refreshNow(): void {
			if (deps.isPlaying?.() ?? false) return;
			refreshAt(deps.playheadMs());
		},

		isBusy: () => inFlight,
	};
}

/**
 * The production scrubber. Every dependency is the real one, so outside the
 * Tauri shell `isEnabled()` is false and this is inert.
 */
export const nativePreviewScrubber: NativePreviewScrubber =
	createNativePreviewScrubber({
		requestFrame: requestNativeFrame,
		publish: publishNativePreviewImage,
		isEnabled: isNativePreviewEnabled,
		isInstalled: isNativePreviewInstalled,
		playheadMs: () => livePlayheadRef.current,
		isPlaying: () => getNativeTransport()?.playing ?? false,
		retryStream: retryNativePreviewStream,
		onError: (err) => {
			console.error("[octavius] native preview scrub failed; the monitor keeps its last frame", err);
		},
		cancelInFlight: cancelInFlightNativePreviewRender,
	});

/** Request a frame at the current authoritative playhead. */
export function refreshNativePreviewNow(): void {
	nativePreviewScrubber.refreshNow();
}

/**
 * React to an applied native transport snapshot.
 *
 * Called from the one place a transport is applied (`applyNativeTransport`), so
 * it covers every route into a paused state — command, seek, step, or the clock's
 * own final tick — without a second subscription.
 */
export function noteNativePreviewTransport(transport: NativePlaybackTransport): void {
	nativePreviewScrubber.noteTransport(transport);
}
