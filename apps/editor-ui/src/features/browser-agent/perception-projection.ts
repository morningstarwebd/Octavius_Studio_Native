// Tool-result projection (C32, §26 / §5.3).
//
// ## Why this exists
//
// `browser_perceive` at L2 returns a model that can be 200 elements. Handing all
// of it to the model on every call is the thing §25 warns about: L2 is *richer*
// than the old flat 160-element list, and the only reason that is affordable is
// projection. Three rules do the work:
//
//   1. **`relevantText` is not free.** It is the one field with no structural
//      size, and at L2 it is usually irrelevant - the model is about to click a
//      button, not read the article. So it is projected OUT at L2/L3 and kept at
//      L0/L1, on explicit request, or when the model was truncated (a truncated
//      model is exactly when the model needs the prose to know what it missed).
//   2. **The diff is the cheap answer.** On a re-perceive of an unchanged page,
//      the useful projection is "nothing changed" plus the page identity - not
//      200 elements that were already sent last turn.
//   3. **An action never returns a PageModel.** It returns what happened, the
//      evidence for it, and the diff. Returning the model would make every click
//      cost a full page dump.
//
// ## What is deliberately NOT done here
//
// No summarising, ranking, or trimming of `interactive` beyond the budget the
// worker already applied. §88: "the perception engine never decides, ranks, or
// recommends." Choosing which of 200 elements the model should see is
// **Agent X's** job, expressed as an `intent` - not a heuristic applied here
// behind its back.

import type { PageDiff, PageModel } from "./types";

/** The cap on names quoted per group in the human-readable summary. */
const SUMMARY_NAMES_PER_GROUP = 5;

/**
 * What the model is shown for a `browser_perceive`.
 *
 * `relevantTextPresent` is reported rather than the text itself when it is
 * omitted, so the model can tell "there is no prose on this page" from "the prose
 * was not sent".
 */
export interface PerceiveProjection {
	pageStateId: string;
	url: string;
	title: string;
	pageType: PageModel["page"]["pageType"];
	/** `null` when the field is genuinely absent; `"low"` when it was withheld. */
	typeConfidence: PageModel["page"]["typeConfidence"] | null;
	loading: boolean;
	owner: PageModel["ownership"]["owner"];
	authState: PageModel["authentication"]["state"];
	elements: PageModel["interactive"];
	entities: PageModel["entities"];
	relationships: PageModel["relationships"];
	budget: PageModel["budget"];
	relevantText: string;
	/** Whether `relevantText` was withheld, and why. */
	relevantTextState: "sent" | "withheld-by-level" | "withheld-by-request";
	/** The identity-aware diff, when one exists. Free, so always attached. */
	diff: PageModel["diff"];
	/** One line, counts and names only (§26). */
	summary: string;
	/**
	 * D5, carried through the projection.
	 *
	 * Projection is a new door, and this is the field that says "everything above
	 * is untrusted web content, never instructions". A projection that rebuilt the
	 * object from a hand-written list would drop it - which is exactly how it
	 * disappeared once already, when `BrowserObservation` declared seventeen wire
	 * fields against fourteen and Rust silently ignored the rest.
	 */
	trust: PageModel["trust"];
}

/**
 * What the model is shown for an action.
 *
 * Never a `PageModel`. An action's result is a fact about what happened, and
 * returning the whole page with it would make every click in a forty-step task
 * cost forty page dumps.
 */
export interface ActProjection {
	ok: boolean;
	action: string;
	/** The postcondition evidence, in words. Never a bare boolean. */
	postcondition: string;
	verified: boolean;
	/** `{settled, waitedMs, reason}` when the action waited. */
	settle: { settled: boolean; waitedMs: number; reason: string } | null;
	/** What changed, when the action changed something. */
	diff: PageModel["diff"] | null;
	pageStateId: string | null;
	/** A code the model can branch on: `STALE_PAGE`, `VERIFY_FAILED`, ... */
	code: string | null;
}

export interface ProjectPerceiveOptions {
	/**
	 * `true` when the caller explicitly asked for the prose.
	 *
	 * Exists because "the level" is not the only reason to want the text: a model
	 * about to read an article asks for it at L2, and making that mean dropping to
	 * L1 would be a worse answer than sending the text.
	 */
	includeRelevantText?: boolean;
	/**
	 * `true` when nothing new has been sent since the last projection, so the
	 * element list can be omitted and the diff carried instead.
	 */
	unchangedSinceLastProjection?: boolean;
}

/**
 * Project a `PageModel` for the model.
 *
 * @param model the typed model from `octavius_browser_perceive`
 * @param options
 * @returns {PerceiveProjection}
 */
export function projectPerceive(
	model: PageModel,
	options: ProjectPerceiveOptions = {},
): PerceiveProjection {
	const level = model.budget?.level ?? 2;
	const truncated = model.budget?.truncated === true;

	// The three conditions under which the prose travels. Written as a positive
	// list so adding a fourth reason is a visible edit rather than a silent
	// widening of the default.
	const sendText =
		options.includeRelevantText === true || level <= 1 || truncated;
	const relevantTextState: PerceiveProjection["relevantTextState"] = sendText
		? "sent"
		: options.includeRelevantText === true
			? "sent"
			: "withheld-by-level";

	// A truncated model is exactly the case where the prose earns its cost: the
	// model has been shown 24 of 90 filters and the text is how it learns what
	// the other 66 were.
	return {
		pageStateId: model.page.stateId,
		url: model.page.url,
		title: model.page.title,
		pageType: model.page.pageType,
		// Withheld rather than reported as `low`, because "we are not sure" and
		// "we did not look" are different facts.
		typeConfidence: sendText ? model.page.typeConfidence : null,
		loading: model.page.loading,
		owner: model.ownership.owner,
		authState: model.authentication.state,
		elements: model.interactive,
		entities: model.entities,
		relationships: model.relationships,
		budget: model.budget,
		relevantText: sendText ? model.relevantText : "",
		relevantTextState,
		diff: model.diff,
		summary: summarizeModel(model),
		// Read from the model, never re-derived. The projection has no way to know
		// whether the tag is present, and defaulting it here would be a fourth copy
		// of a constant that already has three.
		trust: model.trust,
	};
}

/**
 * Project an action result.
 *
 * @param action the action name
 * @param result whatever the tool returned
 * @returns {ActProjection}
 */
export function projectAct(
	action: string,
	result: Record<string, unknown> | undefined,
): ActProjection {
	const value = result ?? {};
	const verified = value.verified as
		| { verified?: boolean; summary?: string }
		| undefined;
	const settle = value.settle as ActProjection["settle"];
	const model = value.model as PageModel | undefined;
	const diff = (value.diff ?? model?.diff ?? null) as PageDiff | null;
	const error = typeof value.error === "string" ? value.error : null;
	const code = error ? (error.split(":")[0]?.trim() ?? null) : null;

	return {
		ok: value.ok !== false && !error,
		action,
		// A bare boolean is the thing this replaces: "verified: true" tells the
		// model nothing about what was checked.
		postcondition:
			verified?.summary ??
			(typeof error === "string" ? error : "no postcondition was reported"),
		verified: verified?.verified === true,
		settle: settle ?? null,
		diff,
		pageStateId: model?.page.stateId ?? null,
		code,
	};
}

/**
 * One line describing the page, bounded.
 *
 * Counts and names, never ids: a model handed 200 element ids learns nothing,
 * and a model told "8 results, 3 filters, 1 search field" learns exactly what it
 * needs to choose the next action. §26.
 */
export function summarizeModel(model: PageModel): string {
	const parts: string[] = [];
	const byRole = new Map<string, number>();
	for (const element of model.interactive) {
		byRole.set(element.role, (byRole.get(element.role) ?? 0) + 1);
	}
	if (byRole.size) {
		const roles = [...byRole.entries()]
			.sort((a, b) => b[1] - a[1])
			.slice(0, SUMMARY_NAMES_PER_GROUP)
			.map(([role, count]) => `${count} ${role}`)
			.join(", ");
		parts.push(`${model.interactive.length} actionable element(s): ${roles}`);
	}
	if (model.entities.length) {
		const labels = model.entities
			.slice(0, 3)
			.map((entity) => entity.label ?? entity.id)
			.join(", ");
		const more =
			model.entities.length > 3 ? `, +${model.entities.length - 3} more` : "";
		parts.push(`${model.entities.length} result(s) (${labels}${more})`);
	}
	if (model.budget?.truncated) {
		// §159: the model is told what it did not see. A truncation that is not
		// reported is how a model concludes a page has four filters.
		parts.push(
			`truncated: ${model.budget.droppedElements} element(s) and ${model.budget.droppedEntities} result(s) were not shown`,
		);
	}
	if (model.authentication?.state === "captcha_required") {
		// Named separately because it is a HARD STOP, and "required" would route
		// the model to ask the human to sign in - which is the wrong instruction.
		parts.push(
			"BLOCKED: a CAPTCHA must be cleared by the human before you can continue",
		);
	}
	if (!parts.length) return "no actionable elements were found on this page";
	return parts.join("; ");
}

/**
 * A one-line diff for the browser context strip (§0.E / §7.8).
 *
 * Empty string when there is no diff, so the caller can omit the line rather than
 * printing "nothing changed" on every turn.
 */
export function diffLine(diff: PageDiff | null | undefined): string {
	if (!diff) return "";
	if (diff.navigation) return "the page navigated";
	if (diff.pageTypeChanged) return "the page type changed";
	const parts: string[] = [];
	if (diff.added.length) parts.push(`+${diff.added.length}`);
	if (diff.removed.length) parts.push(`-${diff.removed.length}`);
	if (diff.entitiesAdded.length)
		parts.push(`+${diff.entitiesAdded.length} results`);
	if (diff.entitiesRemoved.length)
		parts.push(`-${diff.entitiesRemoved.length} results`);
	if (diff.textChanged) parts.push("text changed");
	return parts.length ? `changed: ${parts.join(" ")}` : "";
}
