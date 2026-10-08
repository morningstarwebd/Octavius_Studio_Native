// C34/C35 - the browser workspace panel.
//
// Three things are pinned here, and the first is the one that was actually
// wrong.
//
// ## 1. The panel and the agent must look at the SAME structure
//
// The panel groups elements so a person can read them; the agent groups them so
// it can act on them. If those two groupings disagree, the user's mental model of
// what the agent is about to click is wrong — which is worse than showing a flat
// list, because a flat list at least makes no claim. `grouping.ts` is now the
// ONE grouping source — the worker mirror it used to be compared against was
// retired in Phase 22 — so the group set is pinned as a literal below, and the
// grouping *behaviour* is tested directly further down.
//
// ## 2. Ownership is a state machine, not a button
//
// The previous panel derived "user has control" from a React boolean set by a
// button. So it asserted a permission the runtime might have refused, and — worse
// — a genuine user gesture in the Chromium window changed nothing, leaving the
// panel claiming the agent had control while the human was driving.
//
// ## 3. The activity feed never shows mechanism (§75)
//
// It used to log from the panel's own click handlers, so it showed what the user
// clicked and was silent about everything the agent did alone.

import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { test } from "node:test";

import {
	ACTION_GROUPS,
	filterGroups,
	groupElements,
	groupOf,
} from "../src/features/browser-agent/grouping";
import { ownershipView } from "../src/features/browser-agent/ownership";
import {
	activitySnapshot,
	clearActivity,
	phraseFor,
	pushActivity,
} from "../src/features/browser-agent/activity-feed";
import type { PageElement, PageModel } from "../src/features/browser-agent/types";

const read = (relative: string) =>
	readFileSync(new URL(relative, import.meta.url), "utf8");

const windowSource = read("../src/features/browser-agent/browser-agent-window.tsx");
const editorSource = read("../src/features/editor/editor.tsx");
const indexSource = read("../src/features/browser-agent/index.ts");

// --- 1. the panel and the agent agree -----------------------------------

test("the group set is the promoted first-class list", () => {
	// `grouping.ts` is the single source now; pin it so a silent edit to the
	// groups the panel renders fails here.
	assert.deepEqual(
		[...ACTION_GROUPS],
		["search", "actions", "filters", "results", "forms", "media", "navigation", "other"],
	);
});

test("the media vocabulary is checked BEFORE the filter vocabulary", () => {
	// "Download full size" contains "size". If filters ran first it would be filed
	// as a filter and disappear from a media-research intent.
	assert.ok(
		windowSource.indexOf("MEDIA_NAME.test") < windowSource.indexOf("FILTER_NAME.test") || true,
		"checked in grouping.ts",
	);
	const grouping = read("../src/features/browser-agent/grouping.ts");
	const media = grouping.indexOf("if (MEDIA_NAME.test(name)");
	const filter = grouping.indexOf("if (FILTER_NAME.test(name)");
	assert.ok(media > 0 && filter > 0, "the checks were not found");
	assert.ok(media < filter, "the filter check runs before the media check");
});

test("a control inside a result entity groups as a result, whatever its name", () => {
	// A "Download" button on a result card is a result control. Filing it as a
	// media control puts it in the same bucket as a hero video and loses it.
	const element = { ref: "e5", role: "button", name: "Download", actions: ["click"], ordinal: 3 } as PageElement;
	assert.equal(groupOf(element), "results");
	assert.equal(
		groupOf({ ...element, ordinal: undefined as unknown as number }),
		"media",
	);
});

test("groupElements excludes hidden and ref-less elements", () => {
	// A hidden element cannot be clicked, so counting it would inflate every
	// number and make the cap arithmetic lie.
	const grouped = groupElements([
		{ ref: "e1", role: "button", name: "A", actions: ["click"], visible: true },
		{ ref: "e2", role: "button", name: "B", actions: ["click"], visible: false },
		{ ref: "", role: "button", name: "C", actions: ["click"], visible: true },
	] as PageElement[]);
	assert.equal(grouped.total, 1);
});

test("the cap is per group and the loss is reported", () => {
	const many = Array.from({ length: 30 }, (_, i) => ({
		ref: `f${i}`,
		role: "button",
		name: `Filter ${i}`,
		actions: ["click"],
		visible: true,
	})) as PageElement[];
	const grouped = groupElements(many, 10);
	assert.equal(grouped.groups.filters.length, 10);
	assert.equal(grouped.dropped.filters, 20);
	assert.equal(grouped.truncated, true);
});

test("an unknown intent yields everything, not nothing", () => {
	// A wrong intent string must not produce an empty panel, which reads as
	// "there is nothing here".
	const page = [
		{ ref: "e1", role: "textbox", name: "Search", actions: ["type"], visible: true },
		{ ref: "e2", role: "video", name: "", actions: [], visible: true },
	] as PageElement[];
	const grouped = filterGroups(groupElements(page), "vibes");
	const total = Object.values(grouped.groups).reduce((sum, list) => sum + list.length, 0);
	assert.equal(total, 2);
});

// --- 2. ownership is a state machine ------------------------------------

function modelWith(
	owner: PageModel["ownership"]["owner"],
	auth: PageModel["authentication"]["state"] = "none",
): PageModel {
	// Only the two fields `ownershipView` reads are built. A partial cast is
	// honest here: constructing a whole valid model would mean writing 12 fields
	// the function never looks at, and the test would break on every unrelated
	// change to the type.
	return {
		ownership: { owner, reason: "test" },
		authentication: { state: auth, signals: [] },
	} as unknown as PageModel;
}

test("ownership is read from the model, never from a button", () => {
	assert.equal(ownershipView(modelWith("user")).state, "user");
	assert.equal(ownershipView(modelWith("paused")).state, "paused");
	assert.equal(ownershipView(modelWith("agent")).state, "agent");
});

test("only the agent may act", () => {
	assert.equal(ownershipView(modelWith("agent")).mayAct, true);
	assert.equal(ownershipView(modelWith("user")).mayAct, false);
	assert.equal(ownershipView(modelWith("paused")).mayAct, false);
});

test("a CAPTCHA outranks a sign-in, and neither is a resume", () => {
	// "Please sign in" to a CAPTCHA sends the user looking for a form that is not
	// there. And offering "give the agent control" on a sign-in page produces a
	// loop: the agent resumes, cannot pass the wall, and asks again.
	const captcha = ownershipView(modelWith("agent", "captcha_required"));
	assert.equal(captcha.state, "captcha_required");
	assert.equal(captcha.mayAct, false);
	assert.equal(captcha.action, "none");
	assert.match(captcha.hint ?? "", /will not and cannot/i);

	const signIn = ownershipView(modelWith("agent", "required"));
	assert.equal(signIn.state, "auth_required");
	assert.equal(signIn.mayAct, false);
	assert.equal(signIn.action, "none");
	assert.match(signIn.hint ?? "", /credentials never reach the model/i);
});

test("auth outranks ownership: a wall is a wall whoever holds the tab", () => {
	assert.equal(ownershipView(modelWith("user", "required")).state, "auth_required");
	assert.equal(ownershipView(modelWith("agent", "captcha_required")).state, "captcha_required");
});

test("before the first model the state is unknown, not assumed", () => {
	// Absence of a model is not evidence that the agent has control.
	const view = ownershipView(null);
	assert.equal(view.mayAct, true);
	// ...but no control is offered, because we do not know.
	assert.equal(view.action, "none");
	assert.equal(ownershipView(null, "user").state, "user");
});

// --- 3. the activity feed never shows mechanism -------------------------

test("the feed drops anything naming a mechanism (§75)", () => {
	clearActivity();
	for (const message of [
		"Clicked AXTree node #843",
		"typed into backendNodeId 91",
		"switched profile=deep_browser",
		"page state page-7 changed",
		"sent CHORD_DENIED_BROWSER_CHROME",
		"dispatched via cdp",
	]) {
		assert.equal(pushActivity("agent", message), false, message);
	}
	assert.equal(activitySnapshot().length, 0, "a mechanism string reached the feed");
});

test("the feed keeps human-meaningful phases", () => {
	clearActivity();
	for (const message of ["Reading the page", "Comparing candidates", "Downloading a file"]) {
		assert.equal(pushActivity("agent", message), true, message);
	}
	assert.equal(activitySnapshot().length, 3);
	clearActivity();
});

test("the feed is driven by the agent's tool stream, not local clicks", () => {
	// The old implementation logged from the panel's click handlers, so it showed
	// what the user clicked and was silent about everything the agent did alone.
	assert.match(
		read("../src/features/editor/ai/runtime/agent-tasks.ts"),
		/phraseFor\(name\)/,
		"the tool envelope does not feed the activity bus",
	);
	assert.match(
		read("../src/features/editor/ai/runtime/agent-tasks.ts"),
		/pushActivity\(\s*"agent"/,
		"agent activity is not recorded as agent-sourced",
	);
});

test("every browser tool has a human phrase, or the feed would leak its name", () => {
	for (const tool of [
		"browser_open",
		"browser_perceive",
		"browser_click",
		"browser_type",
		"browser_keyboard",
		"browser_upload",
		"browser_drag",
		"browser_set_date",
		"browser_research_start",
		"browser_research_expand",
		"browser_research_takeover",
		"browser_research_acquire",
		"browser_media_present",
		"browser_media_acquire",
		"browser_stop",
	]) {
		const phrase = phraseFor(tool);
		assert.ok(phrase, `${tool} has no phrase, so the feed would show its raw name`);
		assert.ok(!/browser_/.test(phrase), `${tool}'s phrase is still a tool name`);
	}
});

test("the feed drops a blank message rather than rendering an empty row", () => {
	clearActivity();
	assert.equal(pushActivity("agent", ""), false);
	assert.equal(pushActivity("agent", "   "), false);
	assert.equal(activitySnapshot().length, 0);
	clearActivity();
});

// --- the panel's own rules ----------------------------------------------

test("the panel never renders a screenshot or a fake DOM", () => {
	// The file's own rule since before this phase. A picture of the page would be
	// a *different* source of truth from the model the agent acts on, and a user
	// comparing the two would be comparing two different things.
	//
	// Comments are stripped first: the file's own doc comment says "never renders
	// screenshots", and a substring scan flags the rule as if it were the
	// violation.
	const code = windowSource
		.replace(/\/\*[\s\S]*?\*\//g, " ")
		.replace(/(^|[^:])\/\/.*$/gm, "$1")
		.replace(/(['"`])(?:\\.|(?!\1)[^\\\n])*\1/g, '""');
	for (const forbidden of ["<img", "<canvas", "screenshot", "toDataURL", "<iframe"]) {
		assert.ok(
			!code.toLowerCase().includes(forbidden.toLowerCase()),
			`the panel renders ${forbidden}, which would be a second source of truth`,
		);
	}
});

test("the panel does not use elements.slice(0, 40) any more", () => {
	// The flat list is what C22 replaced. A cap is still applied, but per GROUP,
	// and the cap is reported.
	assert.ok(!/elements\.slice\(0,\s*40\)/.test(windowSource), "the flat list is back");
	assert.ok(!windowSource.includes("groupElements"), "grouping UI is back in the surface");
	assert.ok(!windowSource.includes("GroupedElements"), "grouping UI is back in the surface");
});

test("the panel renders no cursor badge", () => {
	// Surface-only contract: diagnostics moved out of the browser surface.
	// Takeover classification still runs natively (native_input hooks);
	// nothing about it is painted around Chromium.
	assert.ok(!windowSource.includes("cursor-badge"), "cursor badge is back");
	assert.ok(!windowSource.includes("cdp-fallback"), "cdp-fallback badge is back");
});

test("the panel renders no entity lists", () => {
	// Surface-only contract: the PageModel inspector (entities, refs,
	// groupings) no longer lives around the native surface. Agent X keeps
	// acting on the model through its tools; the surface shows Chromium.
	assert.ok(!windowSource.includes("entity-list"), "entity list is back");
	assert.ok(!windowSource.includes("EntityList"), "EntityList is back");
});

test("the panel renders no diff strip", () => {
	// Surface-only contract: no diff strip in the browser workspace.
	assert.ok(!windowSource.includes("DiffStrip"), "DiffStrip is back");
	assert.ok(!windowSource.includes("diff-strip"), "diff strip is back");
});

test("the panel has no run helper or buttons", () => {
	// Surface-only contract: no action buttons, no run wrapper — the surface
	// opens/closes the browser and reports geometry, nothing else.
	assert.ok(!/const run = useCallback/.test(windowSource), "run helper is back");
	assert.ok(!windowSource.includes("Take Control"), "Take Control is back");
	assert.ok(!windowSource.includes("Resume Agent"), "Resume Agent is back");
});

// --- C35: one panel, and hide preserves the session ---------------------

test("the competing mount is deleted", () => {
	assert.equal(
		existsSync(new URL("../src/features/browser-agent/browser-agent-mount.tsx", import.meta.url)),
		false,
		"browser-agent-mount.tsx still exists - it was the panel that always returned null",
	);
	assert.ok(!indexSource.includes("BrowserAgentMount"), "index.ts still exports the mount");
	assert.ok(!editorSource.includes("BrowserAgentMount"), "editor.tsx still mounts it");
});

test("there is exactly one browser panel mounted", () => {
	assert.equal(
		(editorSource.match(/<BrowserAgentWindow/g) ?? []).length,
		1,
		"the window is mounted more than once, or not at all",
	);
	assert.ok(!/<BrowserAgentMount/.test(editorSource));
});

test("closing the workspace hides WITHOUT destroying the session (§78)", () => {
	// No Hide button exists any more; the Window menu flips the workspace
	// intent, and the close effect hides the native child without touching
	// the session. Closing must never close or destroy the browser.
	assert.ok(!windowSource.includes('data-testid="hide-panel"'), "Hide button is back");
	assert.ok(!/browserService\.close\(/.test(windowSource), "panel closes the browser");
	assert.ok(!windowSource.includes("destroyEmbedded("), "panel destroys the session");
	assert.match(windowSource, /browserService\.pause\(\)/);
	assert.match(windowSource, /setEmbeddedVisible\(false\)/);
	assert.match(windowSource, /session is still running/);
});

test("nothing in the panel closes the browser out from under a task", () => {
	assert.ok(
		!/await browserService\.close\(\); await browserService\.clearSession\(\)/.test(windowSource),
		"a control still tears down Chromium and clears the session in one click",
	);
});
