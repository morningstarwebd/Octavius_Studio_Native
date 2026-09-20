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

import { livePlayheadRef } from "./live-playhead";
import { isNativeShell } from "../bridge/native-event-bridge";
import {
	isNativePreviewInstalled,
	NATIVE_BUILD_REV,
	publishNativePreviewImage,
	type NativePreviewImage,
} from "./native-preview";
import { isNativePreviewEnabled, requestNativeFrame } from "./native-preview-driver";
import type { NativePlaybackTransport } from "./native-transport";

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
	/** Called when a request rejects. */
	onError?: (err: unknown) => void;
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

	async function drain(firstMs: number): Promise<void> {
		inFlight = true;
		let target: number | null = firstMs;
		try {
			while (target !== null) {
				// D1: shell-only console trace (proof or not) — what was asked.
				if (isNativeShell()) {
					console.log(`[octavius-diag ${NATIVE_BUILD_REV}] scrub requesting frame at ${target}`);
				}
				let image: NativePreviewImage | null = null;
				try {
					image = await deps.requestFrame(target);
				} catch (err) {
					// I.3 — surface it rather than swallowing it, and stop instead of
					// spinning on a pipe that is rejecting every call.
					deps.onError?.(err);
					break;
				}
				// A request can outlive the user switching preview off or tearing the
				// surface down. P1: re-check the gate AT PUBLISH TIME, not just at
				// request time — `refreshAt` already gated the request, but the
				// `await` above lets a disable slip in between, and publishing
				// then would repaint a stale frame over a monitor the user has
				// released (Native OFF must mean zero native pixels).
				if (isNativeShell()) {
					console.log(
						`[octavius-diag ${NATIVE_BUILD_REV}] scrub frame back`,
						image
							? `${image.width}x${image.height} skipped=${(image.skipped_sources ?? []).length}`
							: "null",
						image && !deps.isEnabled() ? "(suppressed: disabled mid-flight)" : "",
					);
				}
				if (image && deps.isEnabled()) deps.publish(image);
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

		if (inFlight) {
			// Latest wins: drop the intermediate position this call replaced.
			queuedMs = timeMs;
			return;
		}
		void drain(timeMs);
	}

	return {
		refreshAt,

		noteTransport(transport: NativePlaybackTransport): void {
			// While playing the stream is authoritative and already delivering; an
			// on-demand request would render the same pixels twice.
			if (transport.playing) return;
			refreshAt(transport.playhead_ms);
		},

		refreshNow(): void {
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
		onError: (err) => {
			console.error("[octavius] native preview scrub failed; the monitor keeps its last frame", err);
		},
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
