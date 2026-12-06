/**
 * research-intake.test.ts
 *
 * The regression that made a research task unrecoverable, stated as behaviour.
 *
 * The production sequence, exactly as it failed:
 *
 * ```
 * USER   "I need desert dune footage"
 * AGENT  "free or paid? vertical or wide?"          <- prose; no tool call, no record
 * USER   "free, vertical, duration doesn't matter"
 *        ↓ NEW MODEL TURN, NEW RUN
 * planner sees only the answer  →  editor_core  →  67 tools
 *        ↓
 * model reasons 209 events, emits no text and no tool call
 *        ↓ AI_REASONING_ONLY
 * ```
 *
 * Every test below is one clause of that story. They are deliberately written
 * against the *store and the parser*, not against the hook, because the store is
 * where the two structural defects lived: the intent was keyed by run id (so it
 * could not survive into the next run by construction), and one answer string
 * was written into every missing field at once.
 *
 * RUN: node --import tsx --test tests/research-intake.test.ts
 */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import {
	REQUIRED_CONSTRAINTS,
	__resetResearchIntakeForTests,
	answerOpenIntent,
	applyReply,
	closeResearchIntent,
	getOpenResearchIntent,
	isResolved,
	looksLikeConstraintAnswer,
	openResearchIntent,
	renderIntentBlock,
	resolveConstraints,
} from "../src/features/editor/ai/runtime/research-intake";
import { TOOL_PROFILES } from "../src/features/editor/ai/tools/tool-profiles";

const REQUEST = "I need desert dune footage";

function fresh() {
	__resetResearchIntakeForTests();
}

/** The real reply from the failing run. */
const REPLY = "free, vertical, duration doesn't matter";

// ── the reply that lost the task ─────────────────────────────────

test("INTAKE: one reply answers three constraints separately", () => {
	// THE core defect. `mergePendingAnswer` wrote a single string into EVERY
	// missing field, so `aspect` would have become the whole sentence
	// "free, vertical, duration doesn't matter". Three clauses, three fields.
	const { values } = resolveConstraints(REPLY);
	assert.equal(values.license, "free");
	assert.equal(values.aspect, "9:16");
	assert.equal(values.duration, "any");
	// Resolution resolves to `any` rather than to a guess. "doesn't matter" is a
	// bare dismissal and this parser cannot attribute it to one field, so it
	// neuters every constraint it could apply to. `any` is the safe reading: it
	// excludes nothing and invents nothing, whereas defaulting to "1080p" would
	// silently filter out perfectly good footage.
	assert.equal(values.resolution, "any");
	assert.notEqual(
		values.resolution,
		"1080p",
		"an unstated resolution must never be invented",
	);
});

test("INTAKE: a synonym answers the same field", () => {
	// Users do not speak in the prompt's vocabulary, and the intake must not
	// re-ask because a word was unfamiliar.
	const portrait = resolveConstraints("portrait only, no watermark, royalty free");
	assert.equal(portrait.values.aspect, "9:16");
	assert.equal(portrait.values.license, "free");

	const wide = resolveConstraints("landscape 16:9 in 4k");
	assert.equal(wide.values.aspect, "16:9");
	assert.equal(wide.values.resolution, "4K");

	const square = resolveConstraints("square 1:1 for instagram");
	assert.equal(square.values.aspect, "1:1");

	const paid = resolveConstraints("paid is fine, budget is no problem");
	assert.equal(paid.values.license, "paid");
});

test("INTAKE: 'duration doesn't matter' is an ANSWER, not a non-answer", () => {
	// The difference between a working intake and an endless one. A stated
	// absence of a requirement is a decision; leaving the field open would make
	// the agent ask again, forever, about something the user just dismissed.
	fresh();
	const intent = openResearchIntent({ originalRequest: REQUEST });
	assert.deepEqual(intent.missing, [...REQUIRED_CONSTRAINTS]);

	const after = applyReply(intent, REPLY);
	assert.ok(
		isResolved(after.intent),
		`still unanswered: ${after.intent.missing.join(", ")}`,
	);
	assert.equal(after.intent.resolved.duration, "any");
	assert.deepEqual(after.intent.missing, []);
});

test("INTAKE: a partial reply still resolves, because silence is 'any'", () => {
	fresh();
	const intent = openResearchIntent({ originalRequest: REQUEST });
	const after = applyReply(intent, "free");
	assert.ok(isResolved(after.intent));
	assert.equal(after.intent.resolved.license, "free");
	assert.equal(after.intent.resolved.aspect, "any");
	assert.equal(after.intent.resolved.resolution, "any");
	assert.equal(after.intent.resolved.duration, "any");
});

test("INTAKE: an answered field is never silently revised", () => {
	fresh();
	const intent = openResearchIntent({
		originalRequest: REQUEST,
		resolved: { license: "free" },
	});
	const after = applyReply(intent, "actually paid is fine");
	assert.equal(
		after.intent.resolved.license,
		"free",
		"a second answer to an answered question must not quietly change the task",
	);
	assert.deepEqual(after.resolvedNow, []);
});

// ── surviving the run boundary ────────────────────────────────────

test("INTAKE: the intent outlives the run that created it", () => {
	// The structural defect. Pending tasks were keyed by run id and cleared in
	// `onFinish`/`onError`, so a question asked in run 1 was structurally
	// unreachable in run 2 — where the answer necessarily arrives. Nothing about
	// a run completing means the user changed their mind.
	fresh();
	const intent = openResearchIntent({ originalRequest: REQUEST });
	assert.ok(getOpenResearchIntent(), "the intent is open");

	// Simulate the end of the creating run: no clear-on-finish exists here.
	assert.equal(
		getOpenResearchIntent()?.originalRequest,
		REQUEST,
		"ending a run must not destroy the task the user is about to answer",
	);

	// The answer turn, a different run, sees it.
	const answered = answerOpenIntent(REPLY);
	assert.ok(answered, "the answer must find the intent it belongs to");
	assert.equal(answered.intent.originalRequest, REQUEST);
	assert.ok(isResolved(answered.intent));
	assert.equal(getOpenResearchIntent()?.id, intent.id, "same intent, not a new one");
});

test("INTAKE: the answer cannot shrink the task's capability", () => {
	// The exact production failure: the answer text planned as editor_core.
	fresh();
	const intent = openResearchIntent({
		originalRequest: REQUEST,
		requiredProfiles: ["editor_core", "deep_browser"],
	});
	assert.ok(intent.requiredProfiles.includes("deep_browser"));

	const after = applyReply(intent, REPLY);
	assert.ok(
		after.intent.requiredProfiles.includes("deep_browser"),
		"the required capability comes from the task, not from the answer's wording",
	);
	// And the answer's own words contain no research signal at all, which is
	// precisely why re-planning from them produced editor_core.
	assert.equal(/desert|dune|footage|search|find/.test(REPLY), false);
});

// ── the tool surface ──────────────────────────────────────────────

test("INTAKE: a continuation gets the research surface, not the editor", () => {
	// Not a preference: this is the payload that produced `AI_REASONING_ONLY`.
	const research = TOOL_PROFILES.research_only;
	assert.ok(Array.isArray(research) && research.length > 0);
	assert.ok(
		research.length <= 15,
		`the research surface is ${research.length} tools; a continuation should not carry the editor`,
	);
	assert.ok(research.includes("browser_research_start"));
	assert.ok(research.includes("browser_stop"), "the person must be able to abandon the run");
	assert.equal(
		research.some((name) => name.startsWith("browser_click")),
		false,
		"low-level primitives invite the hand-driven improvisation the contract forbids",
	);
	for (const name of research) {
		assert.ok(
			!TOOL_PROFILES.editor_core.includes(name),
			`${name} is an editor_core tool and does not belong in a research continuation`,
		);
	}
});

test("INTAKE: the research surface is every name the coordinator actually registers", () => {
	// A typo here would silently shrink the surface, because the profile is
	// filtered against the catalog.
	const catalog = readFileSync(
		"src/features/editor/ai/tools/tool-profiles.ts",
		"utf8",
	);
	for (const name of TOOL_PROFILES.research_only) {
		assert.ok(catalog.includes(`"${name}"`), `${name} must be spelled out in the profile`);
	}
});

// ── the machine block ─────────────────────────────────────────────

test("INTAKE: the continuation is told the task, not asked to rediscover it", () => {
	fresh();
	const intent = openResearchIntent({
		originalRequest: REQUEST,
		requiredProfiles: ["editor_core", "deep_browser"],
		resolved: { license: "free", aspect: "9:16" },
	});
	const block = renderIntentBlock(intent);
	assert.match(block, /desert dune footage/, "the original request must be present");
	assert.match(block, /same task/i);
	assert.match(block, /license=free/);
	assert.match(block, /aspect=9:16/);
	// Unanswered fields are named, so the model asks about those and nothing else.
	assert.match(block, /still unanswered: resolution, duration/);
	assert.match(block, /do not start searching/i);

	// Once settled, the block switches to "go", with no further questions.
	const settled = applyReply(intent, REPLY).intent;
	const done = renderIntentBlock(settled);
	assert.ok(isResolved(settled));
	assert.doesNotMatch(done, /still unanswered/);
	assert.match(done, /Do not ask another question/i);
	assert.match(done, /browser_research_start/);
});

// ── a new task still wins ─────────────────────────────────────────

test("INTAKE: a new request is never hijacked by an open intent", () => {
	// The failure mode this module could have introduced. An open intent must
	// never answer a question nobody asked, because that is worse than losing the
	// original one.
	fresh();
	const intent = openResearchIntent({ originalRequest: REQUEST });
	assert.equal(
		looksLikeConstraintAnswer(REPLY, intent),
		true,
		"the real answer must be recognised as an answer",
	);
	assert.equal(
		looksLikeConstraintAnswer(
			"actually forget that, find me a photo of a lighthouse harbour at sunset",
			intent,
		),
		false,
		"a new task in the same conversation must not be treated as a constraint answer",
	);
});

test("INTAKE: an intent can be closed explicitly", () => {
	fresh();
	const intent = openResearchIntent({ originalRequest: REQUEST });
	assert.ok(getOpenResearchIntent());
	closeResearchIntent(intent.id);
	assert.equal(
		getOpenResearchIntent(),
		null,
		"closing must actually clear the open slot",
	);
	assert.equal(answerOpenIntent(REPLY), null, "a closed intent must not be answerable");
});

test("INTAKE: opening a second intent supersedes the first", () => {
	fresh();
	const first = openResearchIntent({ originalRequest: REQUEST });
	const second = openResearchIntent({ originalRequest: "find me a lighthouse" });
	assert.equal(getOpenResearchIntent()?.id, second.id);
	assert.equal(
		getOpenResearchIntent()?.originalRequest,
		"find me a lighthouse",
		"merging a new request into an old task would search for the wrong thing",
	);
	assert.notEqual(first.id, second.id);
});
// ── routing: open-browser is not research, and research_only is actually used ──


test("ROUTING: the research phase is composed from research_only, not the grant", () => {
	// THE live failure: 113 tools where 11 were intended. The grant is
	// monotonically growing and was already holding `editor_core` from the turn
	// that opened the browser, so composing from the grant handed over all 67
	// editor tools plus the coordinator.
	const src = readFileSync(
		"src/features/editor/ai/hooks/use-agent-chat.ts",
		"utf8",
	);
	// AX-4: the branch condition is now `if (intent && !pending)` — a live
	// clarification pending outranks the research intent. The body contract
	// (compose from research_only, never the grow-only grant) is unchanged.
	const intentBranch = src.slice(
		src.indexOf("if (intent && !pending) {"),
		src.indexOf("if (intent && !pending) {") + 2600,
	);
	assert.match(
		intentBranch,
		/composeToolNames\(\[\s*"research_only"/,
		"the research phase must compose from research_only alone",
	);
	// It must NOT compose from the escalated grant in that branch.
	assert.ok(
		!/composeToolNames\(\s*profiles as ToolProfileId\[\]/.test(intentBranch),
		"composing from the grow-only grant reintroduces editor_core and the 113-tool payload",
	);
	// The grant is still seeded, so the task is still *allowed* what it needs.
	assert.match(
		intentBranch,
		/escalateGrant\(/,
		"the intent must still grant its required profiles",
	);
});

test("ROUTING: a retrieval request still opens an intake, whatever its phrasing", async () => {
	// The regression this guards is the one a naive fix introduces. Measured
	// against the real predicates, BOTH deterministic browser-first overrides are
	// `false` for these — they reach the weighted scorer instead, which grants
	// `media`. Gating the intake on those two alone stopped the intake for the
	// very request that started all of this.
	const { planCapabilities, isBrowserFirstResearchRequest, isWebMediaResearchRequest } =
		await import("../src/features/editor/ai/tools/capability-planner");
	for (const request of [
		"Search for desert dune footage",
		"find desert dune footage",
		"I need desert dune footage",
		"search the web for desert dune footage",
		"open the browser and search for desert dune footage",
	]) {
		const plan = planCapabilities(request, null);
		const retrieval =
			isBrowserFirstResearchRequest(request) ||
			isWebMediaResearchRequest(request) ||
			plan.profiles.includes("media");
		assert.ok(
			retrieval && plan.profiles.includes("deep_browser"),
			`"${request}" must open a research intake, got ${JSON.stringify(plan.profiles)}`,
		);
	}
});

test("ROUTING: opening the browser is not a retrieval request", async () => {
	// And the converse, so neither direction can be broken by the other.
	const { planCapabilities, isBrowserFirstResearchRequest, isWebMediaResearchRequest } =
		await import("../src/features/editor/ai/tools/capability-planner");
	for (const open of [
		"Open the browser",
		"open the browser",
		"show me the browser",
		"launch the browser",
	]) {
		const plan = planCapabilities(open, null);
		const retrieval =
			isBrowserFirstResearchRequest(open) ||
			isWebMediaResearchRequest(open) ||
			plan.profiles.includes("media");
		assert.equal(
			retrieval,
			false,
			`"${open}" must not open a research intake (plan ${JSON.stringify(plan.profiles)})`,
		);
		// It still gets a browser — that is the whole point of the request.
		assert.ok(
			plan.profiles.includes("deep_browser"),
			`"${open}" must still open the browser`,
		);
	}
});

test("AX-4: a resolved intent closes cleanly and stops being the open intent", () => {
	fresh();
	const intent = openResearchIntent({
		originalRequest: REQUEST,
		resolved: { license: "free", aspect: "vertical", resolution: "any", duration: "any" },
	});
	assert.ok(isResolved(intent), "setup: every constraint settled");
	assert.equal(getOpenResearchIntent()?.id, intent.id);
	// The close the send path now performs for a settled intent: afterwards
	// a later unrelated request ("trim the selected clip") is planned
	// normally instead of being governed by the finished research task.
	closeResearchIntent(intent.id);
	assert.equal(getOpenResearchIntent(), null, "closed intent no longer captures the conversation");
});
