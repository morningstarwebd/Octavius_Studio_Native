/**
 * Verification helpers (locked plan 07.3, INVARIANT I).
 *
 * The contract: a mutating tool does not get to assert that it worked. It
 * re-reads real state after the mutation and compares it against the
 * postcondition the user actually asked for. `verified: true` must always be
 * the result of that comparison.
 *
 *   "make it 2x"          → playbackRate === 2
 *   "put it on V2 at 10s" → trackId === "V2" && from === 10000
 *   captions              → subtitle-track clips exist for the asset
 *   silence removal       → clip duration matches the cut plan
 */
export interface VerifyResult<T = unknown> {
	verified: boolean;
	/** The value actually read back from state (null when unavailable). */
	actual: T | null;
	/** Why verification failed, for the agent's own diagnostics. */
	reason?: string;
}

/**
 * Re-read a value from state and compare it against the requested
 * postcondition. Any throw, missing value or mismatch is a FAILURE — never a
 * silent pass.
 */
export function verifyPostcondition<T>(
	actual: T | undefined | null,
	predicate: (value: T) => boolean,
): VerifyResult<T> {
	if (actual === undefined || actual === null) {
		return {
			verified: false,
			actual: null,
			reason: "postcondition could not be re-read from state",
		};
	}
	try {
		return predicate(actual)
			? { verified: true, actual }
			: {
					verified: false,
					actual,
					reason: "state does not match the requested postcondition",
				};
	} catch (err) {
		return {
			verified: false,
			actual,
			reason: err instanceof Error ? err.message : String(err),
		};
	}
}

/** Numeric comparison with a tolerance, for times and rates. */
export function near(actual: number, expected: number, toleranceMs = 1): boolean {
	return Number.isFinite(actual) && Math.abs(actual - expected) <= toleranceMs;
}

/** The standard mutating-tool result shape. */
export interface MutationResult {
	ok: true;
	verified: boolean;
	changed: boolean;
	[key: string]: unknown;
}
