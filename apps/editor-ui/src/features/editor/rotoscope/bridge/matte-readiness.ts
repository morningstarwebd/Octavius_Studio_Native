/**
 * Whether a matte staging pass is in flight.
 *
 * The native preview resolves mattes from disk with `missingMatte: "fail"`,
 * so requesting a frame while the revision it references is still being
 * transferred renders an error instead of the mask. The preview scrubber asks
 * this before issuing a paused frame; the stager clears it and refreshes the
 * monitor once the pass settles (staged or failed — a failure must be visible,
 * not frozen).
 *
 * A leaf module on purpose: both sides import it, so it must not import them.
 */

let pending = false;

export function markMatteStagingPending(value: boolean): void {
	pending = value;
}

export function isMatteStagingPending(): boolean {
	return pending;
}
