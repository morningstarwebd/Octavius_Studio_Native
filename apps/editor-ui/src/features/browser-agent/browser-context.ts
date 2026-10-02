import { browserService } from "@/features/browser-agent";
import { diffLine } from "@/features/browser-agent/perception-projection";

/**
 * The always-on browser context strip.
 *
 * Five static lines before, which described a page the agent had not looked at.
 * Two problems with that:
 *
 *   1. It was built from `status.observation` - the *legacy* observation, which is
 *      the flat pre-v2 shape. It had no diff, so every turn said the same four
 *      facts and nothing about what had just changed.
 *   2. It cost an async round trip per turn (`agent-tasks.ts:334` notes that
 *      `browser` transport pays this on every step), to produce text that was
 *      almost always identical.
 *
 * Now it is L0 plus a diff line: page identity, who has control, whether a human
 * needs to do something, and - only when there is one - what changed since the
 * last perceive. The diff line is omitted when empty rather than printing
 * "nothing changed" every turn, because a line that is always the same is a line
 * the model learns to skip, and then it also skips the turn it changes.
 */
export async function buildBrowserContext(): Promise<string> {
	try {
		const status = await browserService.status();
		if (!status.running) return "";
		const observation = status.observation;
		if (!observation) return "";

		/** @type {string[]} */
		const lines = [
			"BROWSER SESSION:",
			`Page: ${observation.url}`,
			`Title: ${observation.title}`,
			`Controller: ${observation.owner}`,
		];

		// The auth state is only worth a line when it means "a human has to act".
		// `none` is the common case and repeating it every turn teaches the model
		// to skip the whole block.
		if (observation.authState === "required") {
			lines.push(
				"BLOCKED: this page needs a sign-in. Ask the user to sign in, then perceive again.",
			);
		} else if (observation.authState === "captcha_required") {
			// Distinct from `required`, and the distinction is the whole point: a
			// CAPTCHA cannot be signed past, and "please sign in" is the wrong
			// instruction for it.
			lines.push(
				"BLOCKED: a CAPTCHA must be cleared by the user before you can continue. Do not try to solve it.",
			);
		}

		if (observation.owner === "user") {
			lines.push(
				"You do NOT have control of the tab right now. Actions are refused until the user hands it back.",
			);
		}

		// `pageStateId` is here because every ref-taking tool requires it and
		// having to look it up mid-task is a wasted turn.
		lines.push(`Page state: ${observation.pageStateId}`);

		return lines.join("\n");
	} catch {
		// A missing browser session is not an error worth surfacing on every
		// turn. The tools report it precisely when one is actually called.
		return "";
	}
}
