/**
 * player/preview-frame-mailbox.ts
 *
 * F-10: bounded latest-frame mailbox for the WebGPU preview canvas.
 *
 * The Rust producer already coalesces (newest-wins ring + in-flight byte
 * bound in `frame_stream.rs`), but the JS consumer uploaded every frame the
 * Tauri channel delivered, even when several arrivals were already queued
 * behind a busy main thread — N uploads + N upload-acks for what the eye
 * only ever sees as the newest frame.
 *
 * This mailbox sits between channel receipt and GPU upload: receipt stays
 * synchronous (parse, fetch accounting, admission gate in the canvas), and
 * only the presentation leg (upload + ack) is deferred to the next
 * scheduler tick (animation frame by default, matching the one-frame
 * buffer precedent in `native-preview.ts`). Arrivals during the wait
 * replace the pending item; at most ONE frame is ever pending, so pending
 * presentation work is bounded by construction. Superseded items are
 * reported via `onSuperseded` — the canvas uses that to close out its
 * presentation-trace sample; everything else about a superseded frame
 * (fetch accounting) already happened at receipt.
 *
 * The mailbox is identity-agnostic. Generation/session fencing remains the
 * consumer's job: the canvas re-runs its admission gate at delivery time,
 * so a frame superseded by an authority change while pending is dropped,
 * never presented.
 */

export type FrameMailboxScheduler = (deliver: () => void) => () => void;

export interface LatestFrameMailbox<T> {
	/** Store `item` as the pending frame, superseding any previous one. */
	offer(item: T): void;
	/**
	 * Drop the pending frame (teardown) and cancel the scheduled delivery.
	 * Returns the dropped item, or null when nothing was pending, so the
	 * caller can account for it.
	 */
	clear(): T | null;
	/** True while a frame is waiting for the next delivery tick. */
	hasPending(): boolean;
}

export function createLatestFrameMailbox<T>(opts: {
	schedule: FrameMailboxScheduler;
	onDeliver: (item: T) => void;
	onSuperseded?: (item: T) => void;
}): LatestFrameMailbox<T> {
	let pending: T | null = null;
	let scheduled = false;
	let cancelScheduled: (() => void) | null = null;

	const deliver = (): void => {
		scheduled = false;
		cancelScheduled = null;
		const item = pending;
		pending = null;
		if (item !== null) opts.onDeliver(item);
	};

	return {
		offer(item: T): void {
			if (pending !== null) opts.onSuperseded?.(pending);
			pending = item;
			if (!scheduled) {
				scheduled = true;
				cancelScheduled = opts.schedule(deliver);
			}
		},
		clear(): T | null {
			cancelScheduled?.();
			cancelScheduled = null;
			scheduled = false;
			const item = pending;
			pending = null;
			return item;
		},
		hasPending(): boolean {
			return pending !== null;
		},
	};
}

/**
 * Default scheduler: deliver at the next animation frame (presentation
 * cadence), so a burst of arrivals between frames collapses to the newest.
 * Where rAF does not exist (unit tests, SSR), deliver synchronously — the
 * same fallback the native-preview mirror uses.
 */
export function rafFrameScheduler(deliver: () => void): () => void {
	if (typeof requestAnimationFrame === "function") {
		const id = requestAnimationFrame(deliver);
		return () => cancelAnimationFrame(id);
	}
	deliver();
	return () => {};
}
