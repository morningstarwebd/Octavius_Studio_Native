/**
 * Context plan — decides WHICH blocks `prepareStep` builds, before anything
 * expensive is built.
 *
 * Layer 2 of the Agent X control plane (intent → capability → context → tool
 * availability → model capability). The planner already answered "what may
 * this request touch"; this answers "what does the model need to know to act
 * on it".
 *
 * Cost model:
 *   - `digest`        O(clips + tracks) synchronous walk of the engine store.
 *   - `browser`       `await browserService.status()` — a real async round-trip
 *                     that used to run on EVERY step of EVERY request.
 *   - `personalization` cheap string join.
 *
 * Ordering rule: classify first, plan second, build third. Never build a
 * block that the plan cannot use.
 */

export type ContextMode =
	/** Pure chatter ("hi") — no tool payload, no editor state needed. */
	| "trivial"
	/** Model cannot call functions: chat answer, still grounded in state. */
	| "chat-only"
	/** Normal agent step: tools are attached and the plan is live. */
	| "agent";

export interface ContextPlan {
	/** Inject the live project digest into instructions. */
	digest: boolean;
	/** Await and inject the live browser session block. */
	browser: boolean;
	/** Include the personalization preamble. */
	personalization: boolean;
	/** Human-readable justification, for telemetry and debugging. */
	reason: string;
}

export interface ContextPlanInput {
	mode: ContextMode;
	/** Profile ids from `planCapabilities` (may be empty for chat-only). */
	profiles: readonly string[];
}

/**
 * Decide the context blocks for one provider request.
 *
 * Rules (each is a deliberate over-grant of context, never an under-grant —
 * a missing block silently degrades the answer, an extra one only costs
 * tokens):
 *
 *  1. `trivial` → nothing. A greeting must not pay for editor state.
 *  2. `browser` → only when the plan actually includes `deep_browser`. A plan
 *     with no browser tool cannot act on a live page, so the block is pure
 *     noise. (The tools themselves fetch fresh state when called.)
 *  3. `digest` → everywhere except `trivial`. Chat answers, fallback notices
 *     and editor edits all need to know the playhead/selection/tracks.
 *  4. `browser` never appears without `digest`: project state is the frame of
 *     reference for any web action.
 *  5. `personalization` → always (cheap).
 */
export function planContext(input: ContextPlanInput): ContextPlan {
	const { mode, profiles } = input;
	const wantsBrowser = profiles.includes("deep_browser");

	if (mode === "trivial") {
		return {
			digest: false,
			browser: false,
			personalization: true,
			reason: "trivial chatter: no tool payload, editor state not needed",
		};
	}

	if (mode === "chat-only") {
		return {
			digest: true,
			browser: false,
			personalization: true,
			reason:
				"chat-only model: answer grounded in the project digest, no tools",
		};
	}

	if (wantsBrowser) {
		return {
			digest: true,
			browser: true,
			personalization: true,
			reason: "browser profile planned: inject live session state",
		};
	}

	return {
		digest: true,
		browser: false,
		personalization: true,
		reason: "editor profile planned: inject project digest, skip browser probe",
	};
}
