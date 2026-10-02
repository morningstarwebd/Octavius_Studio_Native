// The ownership state machine (C34, §141).
//
// ## The rule
//
// Ownership is read from `model.ownership` and `model.authentication`. It is
// **never** inferred from a button swap, from whether a click handler ran, or
// from local component state.
//
// That sounds pedantic until you look at what it prevents. The previous window
// derived "user has control" from a React boolean that was set by a button and
// cleared by another button. So:
//
//   - clicking "Take Control" showed "User control" immediately, before the
//     runtime had accepted anything - so the UI asserted a permission that might
//     have been refused;
//   - a genuine user gesture in the Chromium window changed NOTHING in the panel,
//     because nothing was listening for it, so the panel said "Agent control"
//     while the user was driving.
//
// The second one is the dangerous direction: the UI claiming the agent has control
// when the human does. §5.7 makes the cursor fallback automatic; it does not make
// ownership negotiable.

import type { BrowserAuthState, BrowserOwner, PageModel } from "./types";

/**
 * The five states, in the order they are checked.
 *
 * `captcha_required` outranks `auth_required` because a CAPTCHA is not something
 * a sign-in resolves, and a panel that says "sign in" for a CAPTCHA sends the
 * user to look for a login form that does not exist.
 */
export type OwnershipState =
	| "agent"
	| "user"
	| "paused"
	| "auth_required"
	| "captcha_required";

export interface OwnershipView {
	state: OwnershipState;
	/** One line, safe to show a person. */
	label: string;
	/** What the user can do about it, if anything. */
	hint: string | null;
	/** Whether the agent may act. Derived, never stored. */
	mayAct: boolean;
	/** Which control the panel should offer, if any. */
	action: "resume" | "take_control" | "none";
}

/**
 * Derive the ownership state from the model.
 *
 * @param model the last `PageModel`, or `null` before the first perceive
 * @param fallbackOwner the legacy observation's owner, used only before a model
 *   exists - a `PageModel` is always preferred and its absence is not evidence
 *   that the agent has control
 */
export function ownershipView(
	model: PageModel | null,
	fallbackOwner?: BrowserOwner,
): OwnershipView {
	if (!model) {
		// Before the first perceive the honest answer is "unknown", rendered as
		// agent-control but with no action offered, because we do not know.
		return fallbackOwner === "user"
			? {
					state: "user",
					label: "You have control",
					hint: "The agent will not act until you hand it back.",
					mayAct: false,
					action: "resume",
				}
			: {
					state: "agent",
					label: "Agent control",
					hint: null,
					mayAct: true,
					action: "none",
				};
	}

	// Authentication first. A page the agent cannot pass is a wall regardless of
	// who nominally holds the tab, and telling the user to "resume the agent" on a
	// sign-in page produces a loop.
	if (model.authentication.state === "captcha_required") {
		return {
			state: "captcha_required",
			label: "CAPTCHA — action needed",
			// The hint names the button, because the two steps are a pair: solving
			// the challenge changes nothing until the agent is resumed. Saying
			// "solve it" alone leaves the user staring at a paused agent.
			hint: "Solve the challenge in the browser window, then Resume Agent. The agent will not and cannot attempt it.",
			mayAct: false,
			action: "none",
		};
	}
	if (model.authentication.state === "required") {
		return {
			state: "auth_required",
			label: "Sign-in required",
			hint: "Complete login/MFA in the browser window, then Resume Agent. Your credentials never reach the model.",
			mayAct: false,
			action: "none",
		};
	}

	switch (model.ownership.owner) {
		case "user":
			return {
				state: "user",
				label: "You have control",
				hint: "The agent will not act until you hand it back.",
				mayAct: false,
				action: "resume",
			};
		case "paused":
			return {
				state: "paused",
				label: "Paused",
				hint: "Nothing is being sent to the page.",
				mayAct: false,
				action: "resume",
			};
		default:
			return {
				state: "agent",
				label: "Agent control",
				// A human watching a cursor move needs to know the moves are real.
				// A persistent `cdp-fallback` badge is a diagnostic, not noise: it
				// means a §5.7 guard is failing and the agent is clicking blind.
				hint: null,
				mayAct: true,
				action: "take_control",
			};
	}
}

/** Whether an auth state blocks the agent. Mirrors `blocksAction` in types.ts. */
export function authBlocks(state: BrowserAuthState): boolean {
	return state === "required" || state === "captcha_required";
}
