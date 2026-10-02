// C32 - the tool-result projection.
//
// ## The rule being pinned
//
// `relevantText` is the one field in the model with no structural size, and at L2
// it is usually irrelevant - the model is about to click a button, not read an
// article. So it is projected OUT at L2/L3 and kept under three conditions:
// L0/L1, an explicit request, or a truncated model.
//
// The third is the interesting one and the easiest to get wrong: a truncated model
// is exactly when the prose earns its cost, because the model has been shown 24
// of 90 filters and the text is how it learns what the other 66 were.

import assert from "node:assert/strict";
import { test } from "node:test";

import {
	diffLine,
	projectAct,
	projectPerceive,
	summarizeModel,
} from "../src/features/browser-agent/perception-projection";
import type { PageModel } from "../src/features/browser-agent/types";

function element(index: number, role = "button") {
	return {
		ref: `e${index}`,
		role,
		name: `Control ${index}`,
		value: null,
		credential: "none" as const,
		actions: ["click"],
		enabled: true,
		visible: true,
		confidence: "high" as const,
		bounds: { x: index, y: 0, width: 80, height: 24, centerX: index + 40, centerY: 12 },
		frameId: null,
		ordinal: null,
	};
}

function model(overrides: Partial<PageModel> = {}): PageModel {
	return {
		session: { sessionId: "s1", surfaceId: "f1" },
		tab: { id: "t1", index: 0, total: 1 },
		page: {
			stateId: "page-3",
			url: "https://example.com/results",
			origin: "https://example.com",
			title: "Results",
			pageType: "SEARCH_RESULTS",
			typeConfidence: "high",
			loading: false,
			lifecycle: "ready",
		},
		scroll: { y: 0, height: 4000, viewport: 800, atBottom: false },
		navigation: { canGoBack: true, canGoForward: false, url: "https://example.com/results" },
		authentication: { state: "none", signals: [] },
		ownership: { owner: "agent", reason: "default" },
		interactive: [element(1), element(2, "textbox")],
		entities: [
			{ id: "result_01", ordinal: 1, label: "First", fields: {}, refs: {} },
			{ id: "result_02", ordinal: 2, label: "Second", fields: {}, refs: {} },
		],
		relationships: [],
		relevantText: "A very long article body that costs a great many tokens.",
		diff: null,
		budget: {
			level: 2,
			axScanned: 240,
			elementsEmitted: 2,
			entitiesEmitted: 2,
			truncated: false,
			droppedElements: 0,
			droppedEntities: 0,
		},
		trust: "untrusted-web-content",
		...overrides,
	};
}

// --- relevantText -------------------------------------------------------

test("relevantText is ABSENT at L2", () => {
	const projected = projectPerceive(model());
	assert.equal(projected.relevantText, "", "L2 shipped the article body");
	assert.equal(projected.relevantTextState, "withheld-by-level");
});

test("relevantText is PRESENT at L1", () => {
	const projected = projectPerceive(
		model({ budget: { ...model().budget, level: 1 } }),
	);
	assert.equal(projected.relevantTextState, "sent");
	assert.match(projected.relevantText, /article body/);
});

test("relevantText is PRESENT at L0", () => {
	const projected = projectPerceive(
		model({ budget: { ...model().budget, level: 0 } }),
	);
	assert.equal(projected.relevantTextState, "sent");
});

test("relevantText is PRESENT at L3 on an untruncated model only if asked", () => {
	const level3 = model({ budget: { ...model().budget, level: 3 } });
	assert.equal(projectPerceive(level3).relevantTextState, "withheld-by-level");
	assert.equal(
		projectPerceive(level3, { includeRelevantText: true }).relevantTextState,
		"sent",
	);
});

test("a TRUNCATED model ships the text even at L2", () => {
	// The case that is easiest to omit and the most valuable: the model has seen
	// 24 of 90 filters, and the prose is how it learns what the rest were.
	const truncated = model({
		budget: {
			...model().budget,
			truncated: true,
			droppedElements: 66,
			droppedEntities: 3,
		},
	});
	const projected = projectPerceive(truncated);
	assert.equal(projected.relevantTextState, "sent");
	assert.match(projected.relevantText, /article body/);
	// And the loss is stated, because §159 requires it.
	assert.match(projected.summary, /truncated/);
	assert.match(projected.summary, /66 element/);
	assert.match(projected.summary, /3 result/);
});

test("typeConfidence is withheld with the text, not faked as low", () => {
	// "we are not sure" and "we did not look" are different facts, and collapsing
	// them teaches the model to trust a number we never computed.
	const projected = projectPerceive(model());
	assert.equal(projected.typeConfidence, null);
	assert.equal(
		projectPerceive(model({ budget: { ...model().budget, level: 1 } })).typeConfidence,
		"high",
	);
});

// --- what is always carried ---------------------------------------------

test("the page state, the elements and the budget always travel", () => {
	// These are what a ref is *relative to*. Withholding them would make the
	// projection useless rather than cheaper.
	const projected = projectPerceive(model());
	assert.equal(projected.pageStateId, "page-3");
	assert.equal(projected.elements.length, 2);
	assert.equal(projected.budget.axScanned, 240);
	assert.equal(projected.entities.length, 2);
	assert.equal(projected.owner, "agent");
	assert.equal(projected.authState, "none");
});

test("the diff is always attached, because it costs nothing", () => {
	// The whole reason there is no perception level 4: the diff is free, so
	// gating it behind a level the model must know to ask for only teaches it to
	// over-request.
	const withDiff = model({
		diff: {
			added: ["e9"],
			removed: [],
			changed: [],
			textChanged: false,
			navigation: false,
			pageTypeChanged: false,
			entitiesAdded: [],
			entitiesRemoved: [],
		},
	});
	assert.equal(projectPerceive(withDiff).diff?.added.length, 1);
});

test("the trust tag survives projection", () => {
	// A projection that dropped it would reintroduce D5 through a different door.
	const projected = projectPerceive(model()) as unknown as Record<string, unknown>;
	assert.equal(projected.trust, "untrusted-web-content");
});

// --- the summary --------------------------------------------------------

test("the summary is counts and names, never a re-dump", () => {
	const summary = summarizeModel(model());
	assert.match(summary, /2 actionable element/);
	assert.match(summary, /2 result/);
	assert.ok(summary.length < 400, `the summary is ${summary.length} characters`);
});

test("a CAPTCHA is called out as a hard stop, not as a sign-in", () => {
	// The wrong instruction here sends a model into a loop of asking the user to
	// log in to a page that has no login form.
	const summary = summarizeModel(
		model({ authentication: { state: "captcha_required", signals: ["iframe:recaptcha"] } }),
	);
	assert.match(summary, /CAPTCHA/);
	assert.match(summary, /human/);
	assert.ok(!/sign in/i.test(summary), "a CAPTCHA was described as a sign-in");
});

test("an empty page says so rather than rendering nothing", () => {
	assert.equal(
		summarizeModel(model({ interactive: [], entities: [] })),
		"no actionable elements were found on this page",
	);
});

// --- action projection --------------------------------------------------

test("an action never returns a PageModel", () => {
	// Returning one would make every click in a forty-step task cost forty page
	// dumps, which is the opposite of what projection is for.
	const projected = projectAct("browser_click", {
		ok: true,
		model: model(),
		verified: { verified: true, summary: "the page navigated to /results" },
	}) as unknown as Record<string, unknown>;
	assert.equal(projected.elements, undefined);
	assert.equal(projected.interactive, undefined);
	assert.equal(projected.relevantText, undefined);
	assert.equal(projected.postcondition, "the page navigated to /results");
	assert.equal(projected.verified, true);
});

test("an unverified action says WHY, not just false", () => {
	const projected = projectAct("browser_check", {
		ok: true,
		verified: { verified: false, summary: "the checkbox is still unchecked after clicking it" },
	});
	assert.equal(projected.verified, false);
	// A bare `verified: false` tells the model nothing about what to do next.
	assert.match(projected.postcondition, /still unchecked/);
});

test("a failed action's code is extracted for branching", () => {
	const projected = projectAct("browser_click", {
		ok: false,
		error: "STALE_PAGE: the page changed since this ref was issued",
	});
	assert.equal(projected.ok, false);
	assert.equal(projected.code, "STALE_PAGE");
});

test("a settle is carried through so the model knows it waited", () => {
	const projected = projectAct("browser_click", {
		ok: true,
		settle: { settled: true, waitedMs: 700, reason: "settled" },
	});
	assert.equal(projected.settle?.waitedMs, 700);
});

test("an unrecognised result does not throw", () => {
	for (const input of [undefined, null, {}, { ok: true }]) {
		const projected = projectAct("browser_click", input as never);
		assert.equal(projected.ok, true);
		assert.ok(projected.postcondition.length > 0);
	}
});

// --- the diff line ------------------------------------------------------

test("the diff line is empty when there is nothing to say", () => {
	// A line that is always the same is a line the model learns to skip - and
	// then it also skips the turn it changes.
	assert.equal(diffLine(null), "");
	assert.equal(diffLine(undefined), "");
	assert.equal(
		diffLine({
			added: [],
			removed: [],
			changed: [],
			textChanged: false,
			navigation: false,
			pageTypeChanged: false,
			entitiesAdded: [],
			entitiesRemoved: [],
		}),
		"",
	);
});

test("the diff line names a navigation rather than counting elements", () => {
	assert.equal(
		diffLine({
			added: [],
			removed: [],
			changed: [],
			textChanged: false,
			navigation: true,
			pageTypeChanged: false,
			entitiesAdded: [],
			entitiesRemoved: [],
		}),
		"the page navigated",
	);
});

test("the diff line counts what changed", () => {
	assert.equal(
		diffLine({
			added: ["e1", "e2"],
			removed: ["e3"],
			changed: [],
			textChanged: false,
			navigation: false,
			pageTypeChanged: false,
			entitiesAdded: ["result_09"],
			entitiesRemoved: [],
		}),
		"changed: +2 -1 +1 results",
	);
});
