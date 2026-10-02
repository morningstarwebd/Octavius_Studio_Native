// The deterministic research loop (§9.6, §0.F, correction 9).
//
// The rule these tests exist to protect: this module gathers evidence and counts
// honestly. It never ranks, never chooses what to show, and never invents a
// value to fill a gap. A candidate with no source is worse than no candidate,
// because the user cannot tell that it was invented.

import assert from "node:assert/strict";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

import {
	DEFAULT_BUDGET,
	createResearchSession,
	normalizeBudget,
	registrableDomain,
} from "../src/session/research.mjs";

/** A clock the test drives by hand, so the time ceiling is reachable. */
function fakeClock(start = 0) {
	let t = start;
	return {
		now: () => t,
		/** @param {number} ms */
		advance(ms) {
			t += ms;
		},
	};
}

/**
 * An entity whose fields are all verified, as a real perceive emits.
 * @param {string} id
 * @param {Record<string, any>} fields
 */
const entity = (id, fields) => ({
	id,
	fields: Object.fromEntries(
		Object.entries(fields).map(([k, v]) => [k, { value: v, verified: true }]),
	),
});

test("the default budget matches the Rust one exactly", () => {
	// Two definitions of the same ceiling that drift apart is a budget nobody can
	// reason about, and the JS side is the one that refuses first. This reads
	// Rust's `ResearchBudget::default()` rather than restating it, so a change on
	// either side fails here instead of quietly allowing twice the budget.
	const rust = readFileSync("../../apps/desktop/src-tauri/src/browser/research_budget.rs", "utf8");
	const body = rust.split("impl Default for ResearchBudget")[1] ?? "";
	assert.ok(body, "could not find ResearchBudget::default() in the Rust source");

	/** @type {Array<[keyof typeof DEFAULT_BUDGET, string]>} */
	const pairs = [
		["maxSources", "max_sources"],
		["maxPages", "max_pages"],
		["maxTabs", "max_tabs"],
		["maxSearchQueries", "max_search_queries"],
		["maxResearchTimeMs", "max_research_time_ms"],
		["minSourcesBeforePresent", "min_sources_before_present"],
	];
	for (const [key, wire] of pairs) {
		const match = new RegExp(`${wire}:\\s*([0-9_]+)`).exec(body);
		assert.ok(match, `the Rust default no longer sets ${wire}`);
		const rustValue = Number(match[1].replace(/_/g, ""));
		assert.equal(
			DEFAULT_BUDGET[key],
			rustValue,
			`${key}: JS says ${DEFAULT_BUDGET[key]}, Rust says ${rustValue}. The two ceilings must be the same number, or the budget is whichever side runs first.`,
		);
	}
});

test("both budget spellings are accepted", () => {
	// The budget crosses a Tauri boundary and the two sides spell it differently.
	const snake = normalizeBudget({
		max_sources: 1,
		max_pages: 2,
		max_tabs: 3,
		max_search_queries: 4,
		max_research_time_ms: 5,
		min_sources_before_present: 6,
	});
	assert.equal(snake.maxSources, 1);
	assert.equal(snake.minSourcesBeforePresent, 6);
	assert.deepEqual(snake, normalizeBudget({
		maxSources: 1,
		maxPages: 2,
		maxTabs: 3,
		maxSearchQueries: 4,
		maxResearchTimeMs: 5,
		minSourcesBeforePresent: 6,
	}));
});

test("a malformed budget is refused loudly rather than read as unlimited", () => {
	// The silent failure here is the worst one in the system: a misspelled key
	// yields `undefined`, every comparison against it is false, and the one
	// module whose job is enforcing limits enforces none of them.
	assert.throws(() => normalizeBudget({}), /maxSources/);
	assert.throws(() => normalizeBudget({ maxSources: "twenty" }), /maxSources/);
	assert.throws(() => normalizeBudget({ ...DEFAULT_BUDGET, maxPages: Number.NaN }), /maxPages/);
});

test("the intent is deterministic and carries no ranking", () => {
	const session = createResearchSession({});
	const a = session.generateIntent("Find a short documentary about the Aral Sea");
	const b = session.generateIntent("Find a short documentary about the Aral Sea");
	assert.deepEqual(a, b, "the same request must produce the same slots");
	assert.ok(a.terms.includes("aral") && a.terms.includes("documentary"));
	assert.equal(
		a.ranking,
		null,
		"ranking is Agent X's (step 9); this module must leave it visibly unset",
	);
});

test("stopwords are dropped rather than spent as queries", () => {
	const { terms } = createResearchSession({}).generateIntent(
		"what is the best documentary about the Aral Sea",
	);
	assert.ok(!terms.includes("the"), "a stopword retrieves nothing and costs a budgeted page");
	assert.ok(!terms.includes("what"));
	assert.ok(!terms.includes("best"), "an opinion qualifier is not a retrieval term");
	assert.ok(terms.includes("documentary"), "a real term survives");
	assert.ok(terms.includes("aral"));
});

test("a domain is counted once however many pages come from it", () => {
	assert.equal(registrableDomain("https://www.example.com/a"), "example.com");
	assert.equal(registrableDomain("https://blog.example.com/b"), "blog.example.com");
	assert.equal(registrableDomain("not a url"), "not a url");
	assert.equal(registrableDomain(""), null);

	// Twenty pages, one site, one source wearing a hat.
	const clock = fakeClock();
	const session = createResearchSession({ now: clock.now });
	for (let i = 0; i < 5; i += 1) session.admitSource(`https://www.example.com/page-${i}`);
	const report = session.report();
	assert.equal(report.sourcesInspected, 5);
	assert.equal(report.distinctDomains, 1);
	assert.equal(report.coverage, "thin", "one domain is never 'present'");
});

test("coverage is none, then thin, then present - and never skips a step", () => {
	const clock = fakeClock();
	const session = createResearchSession({ now: clock.now, budget: DEFAULT_BUDGET });
	assert.equal(session.coverage(), "none");
	session.admitSource("https://a.example/1");
	assert.equal(session.coverage(), "thin");
	session.admitSource("https://b.example/1");
	assert.equal(session.coverage(), "thin", "two domains is still thin");
	session.admitSource("https://c.example/1");
	assert.equal(session.coverage(), "present", "three distinct domains, per minSourcesBeforePresent");
});

/**
 * Narrow a refusal for assertion. Keeps the test readable without scattering
 * `if (r.ok)` through every case, and fails loudly if a "refusal" is actually
 * an admission - which is the mistake these tests exist to catch.
 * @param {{ok: boolean}} result
 * @param {string} what
 */
function refusal(result, what) {
	assert.equal(result.ok, false, `${what} should have been refused but was admitted`);
	return /** @type {{ok: false, code: string, detail?: string}} */ (result);
}

test("each refusal names the ceiling that stopped it", () => {
	// "You hit a limit" sends someone looking in the wrong place.
	const clock = fakeClock();
	const session = createResearchSession({ now: clock.now });

	assert.deepEqual(session.admitSource(""), { ok: false, code: "EMPTY_SOURCE" });

	assert.equal(session.admitSource("https://a.example/1").ok, true);
	const again = refusal(session.admitSource("https://a.example/1"), "a duplicate");
	assert.equal(again.code, "ALREADY_INSPECTED", "a duplicate is the cheapest refusal to explain");
	assert.equal(again.detail, "https://a.example/1");

	// The query ceiling.
	/** @type {any} */
	let last;
	for (let i = 0; i < DEFAULT_BUDGET.maxSearchQueries + 2; i += 1) last = session.issueQuery();
	const refused = refusal(last, "a query past the ceiling");
	assert.equal(refused.code, "QUERY_CEILING");
	assert.equal(refused.detail, String(DEFAULT_BUDGET.maxSearchQueries));
});

test("the time ceiling stops admission, and the clock is the test's", () => {
	const clock = fakeClock();
	const session = createResearchSession({ now: clock.now });
	clock.advance(DEFAULT_BUDGET.maxResearchTimeMs);
	const refused = refusal(session.admitSource("https://a.example/1"), "a read past the time ceiling");
	assert.equal(refused.code, "RESEARCH_TIME_CEILING");
	assert.equal(refused.detail, String(DEFAULT_BUDGET.maxResearchTimeMs));
});

test("the source ceiling and the page ceiling are distinct", () => {
	// They are different budgets. A report that conflated them would tell the
	// user to raise a limit that was not the one that stopped them.
	const session = createResearchSession({
		budget: { ...DEFAULT_BUDGET, maxSources: 2, maxPages: 5 },
	});
	assert.equal(session.admitSource("https://a.example/1").ok, true);
	assert.equal(session.admitSource("https://b.example/2").ok, true);
	assert.equal(
		refusal(session.admitSource("https://c.example/3"), "a third source").code,
		"SOURCE_CEILING",
	);

	// Now the page ceiling, with sources left to spare.
	const pages = createResearchSession({ budget: { ...DEFAULT_BUDGET, maxSources: 9, maxPages: 2 } });
	assert.equal(pages.admitSource("https://a.example/1").ok, true);
	assert.equal(pages.admitSource("https://b.example/2").ok, true);
	assert.equal(
		refusal(pages.admitSource("https://c.example/3"), "a third page").code,
		"PAGE_CEILING",
	);
});

test("only verified fields become candidate values", () => {
	// An unverified field is the perception layer saying "this might be the
	// title". Promoting it would launder a guess into a fact.
	const session = createResearchSession({});
	session.admitSource("https://a.example/1");
	const result = session.observeSource("https://a.example/1", [
		{
			id: "e1",
			fields: {
				title: { value: "A Documentary", verified: true },
				creator: { value: "Someone", verified: false },
			},
		},
	]);
	assert.equal(result.added, 1);
	const [candidate] = session.evidence();
	assert.equal(candidate.fields.title, "A Documentary");
	assert.equal(candidate.fields.creator, undefined, "an unverified field is not a value");
});

test("an entity with nothing verified contributes nothing", () => {
	const session = createResearchSession({});
	session.admitSource("https://a.example/1");
	const result = session.observeSource("https://a.example/1", [
		{ id: "e1", fields: { title: { value: "Guess", verified: false } } },
	]);
	assert.equal(result.added, 0);
	assert.equal(session.evidence().length, 0);
});

test("the same asset on two sites is one candidate with two sources", () => {
	// Corroboration is information. Dropping the second source would throw away
	// the only signal that says "three sites agree on this".
	const session = createResearchSession({});
	session.admitSource("https://a.example/1");
	session.admitSource("https://b.example/2");
	const fields = { title: "A Documentary", creator: "Someone", duration: 42, resolution: "1080p" };

	const first = session.observeSource("https://a.example/1", [entity("e1", fields)]);
	const second = session.observeSource("https://b.example/2", [entity("e2", fields)]);

	assert.equal(first.added, 1);
	assert.equal(second.added, 0);
	assert.equal(second.merged, 1);
	const evidence = session.evidence();
	assert.equal(evidence.length, 1, "one asset, not two");
	assert.deepEqual(evidence[0].evidence, ["https://a.example/1", "https://b.example/2"]);
});

test("the fingerprint ignores case and whitespace but not identity", () => {
	const session = createResearchSession({});
	const base = { title: "A Documentary", creator: "Someone", duration: 42, resolution: "1080p" };
	const noisy = { title: "  a   documentary ", creator: "SOMEONE", duration: "42", resolution: "1080p" };
	assert.equal(session.fingerprintOf(base), session.fingerprintOf(noisy));

	// Too loose would merge two different videos into one, which is worse than
	// reporting five copies: the user then cannot find the one they wanted.
	const other = { ...base, duration: 43 };
	assert.notEqual(session.fingerprintOf(base), session.fingerprintOf(other));
});

test("diminishing returns fires only on a full window of nothing", () => {
	const clock = fakeClock();
	const session = createResearchSession({ now: clock.now });
	const fields = { title: "One" };

	session.observeSource("https://a.example/1", [entity("e1", fields)]);
	assert.equal(session.diminishingReturns(1), false, "a source that added something is not a return");

	session.observeSource("https://a.example/2", []);
	session.observeSource("https://a.example/3", []);
	assert.equal(session.diminishingReturns(2), true);
	assert.equal(
		session.diminishingReturns(3),
		false,
		"a partial window must not claim a return the history does not support",
	);
});

test("the report separates pages from domains", () => {
	const clock = fakeClock();
	const session = createResearchSession({ now: clock.now });
	for (const url of ["https://a.example/1", "https://a.example/2", "https://b.example/1"]) {
		session.admitSource(url);
	}
	clock.advance(1234);
	const report = session.report();
	assert.equal(report.sourcesInspected, 3);
	assert.equal(report.distinctDomains, 2);
	assert.equal(report.pagesPerceived, 3);
	assert.equal(report.elapsedMs, 1234);
	assert.equal(report.coverage, "thin");
	assert.deepEqual(report.budget, DEFAULT_BUDGET);
});

test("the report never claims a ranking", () => {
	// `evidence()` returns candidates in insertion order and nothing else. A
	// sorted list here would be a ranking by another name.
	const session = createResearchSession({});
	session.observeSource("https://a.example/1", [
		entity("e1", { title: "Zebra" }),
		entity("e2", { title: "Apple" }),
	]);
	const ids = session.evidence().map((c) => c.id);
	assert.deepEqual(ids, ["c1", "c2"], "insertion order, not alphabetical");
});

// ── the structural guarantees, asserted against the whole `session/` tree ──

/**
 * @param {string} dir
 * @returns {string[]}
 */
function sourceFiles(dir) {
	const out = [];
	for (const entry of readdirSync(dir)) {
		const full = join(dir, entry);
		if (statSync(full).isDirectory()) out.push(...sourceFiles(full));
		else if (full.endsWith(".mjs")) out.push(full);
	}
	return out;
}

test("session/** calls no model and reaches no network", () => {
	// §0.F and the C43 contract. The research loop is deterministic by
	// definition: if it could call a model, the same request would not produce
	// the same slots, and a diff between two runs would mean nothing.
	const root = new URL("../src/session/", import.meta.url).pathname.replace(/^\//, "");
	for (const file of sourceFiles(root)) {
		const source = readFileSync(file, "utf8").replace(/\/\*[\s\S]*?\*\//g, " ").replace(/(^|[^:])\/\/.*$/gm, "$1");
		for (const forbidden of ["fetch(", "XMLHttpRequest", "WebSocket", "node:http", "https://"]) {
			assert.ok(
				!source.includes(forbidden),
				`${file} contains ${forbidden}; the research loop must be offline`,
			);
		}
	}
});
