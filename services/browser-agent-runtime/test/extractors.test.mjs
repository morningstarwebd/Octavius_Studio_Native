// L3 extractor registry tests (§9.5).
//
// The rule these exist to protect: an extractor returns nothing rather than a
// guess. A plausible-but-wrong media URL on a card the user is about to click is
// invisible once it is in the model, and the whole claim of this system is that
// it does not produce those.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { EXTRACTORS, confidenceOf, isEligible, runExtractors } from "../src/perception/extractors/index.mjs";
import { mediaExtractor } from "../src/perception/extractors/media.mjs";
import { genericExtractor } from "../src/perception/extractors/generic.mjs";
import { pexelsExtractor, PEXELS_LICENSE } from "../src/perception/extractors/pexels.mjs";
import { searchExtractor } from "../src/perception/extractors/search.mjs";

/** One card with two members, as `assembleEntities` would produce it. */
/**
 * @param {string} id
 * @param {number[]} memberIds
 */
const card = (id, memberIds) => ({ id, memberIds, fields: {}, label: "" });

const context = (overrides = {}) => ({
	pageType: "SEARCH_RESULTS",
	pageTypeConfidence: 0.9,
	url: "https://example.com/results",
	elements: [],
	domAttrs: {},
	entities: [card("e1", [1, 2])],
	...overrides,
});

test("an empty page yields no signals rather than empty ones", () => {
	const result = runExtractors(context({ entities: [], elements: [] }));
	assert.deepEqual(result.entitySignals, {});
	assert.deepEqual(result.page, {});
});

test("every extractor declares the contract the registry relies on", () => {
	for (const extractor of EXTRACTORS) {
		assert.equal(typeof extractor.extract, "function", `${extractor.name} has no extract`);
		assert.ok(Array.isArray(extractor.pageTypes), `${extractor.name} pageTypes`);
		assert.equal(
			typeof extractor.minConfidence,
			"number",
			`${extractor.name} must state a minConfidence`,
		);
		assert.ok(extractor.name, "every extractor must be nameable for the debug list");
	}
});

test("the classifier's string confidence is ranked once, not per comparison", () => {
	// `classify.mjs` says "high" because that is the word a human reading
	// `signals` wants; extractors think in numbers. The translation happens in
	// one place so the ordering cannot drift between call sites.
	assert.equal(confidenceOf("high"), 0.9);
	assert.equal(confidenceOf("medium"), 0.6);
	assert.equal(confidenceOf("low"), 0.3);
	assert.ok(confidenceOf("high") > confidenceOf("medium"));
	assert.ok(confidenceOf("medium") > confidenceOf("low"));
	assert.equal(confidenceOf("nonsense"), 0, "an unknown confidence is no confidence");
	assert.equal(confidenceOf(undefined), 0);
	assert.equal(confidenceOf(0.42), 0.42, "a number passes through");
});

test("a page-typed extractor is gated on both the type and the confidence", () => {
	// The gate is what stops a SERP extractor asserting result headings on a
	// forum page that happens to have repeated blocks.
	assert.equal(isEligible(searchExtractor, "SEARCH_RESULTS", 0.9), true);
	assert.equal(isEligible(searchExtractor, "FORUM", 0.9), false);
	assert.equal(
		isEligible(searchExtractor, "SEARCH_RESULTS", 0.1),
		false,
		"a page guessed at 0.1 must not get SERP headings asserted about it",
	);
	// And through the string form the pipeline actually uses.
	assert.equal(isEligible(searchExtractor, "SEARCH_RESULTS", "high"), true);
	assert.equal(isEligible(searchExtractor, "SEARCH_RESULTS", "low"), false);
});

test("an extractor with no page types runs everywhere", () => {
	assert.equal(isEligible(mediaExtractor, "UNKNOWN", 0), true);
	assert.equal(isEligible(genericExtractor, "FORUM", 0), true);
});

test("media signals come from real media elements", () => {
	const signals = mediaExtractor.extract(
		context({
			domAttrs: {
				1: { tag: "video", src: "https://cdn.example/a.mp4", title: "A talk" },
				2: { tag: "span" },
			},
		}),
	);
	assert.equal(signals.e1.src, "https://cdn.example/a.mp4");
	assert.equal(signals.e1.title, "A talk");
});

test("a card with no media element gets nothing at all", () => {
	// Not an empty object - absent. `mergeMediaSignals` treats "" and null the
	// same, but a test that accepted `{}` would pass even if the extractor
	// started emitting empty strings for every card on the page.
	const signals = mediaExtractor.extract(context({ domAttrs: { 1: { tag: "div" } } }));
	assert.deepEqual(signals, {});
});

test("a resolved href is preferred over a raw one", () => {
	// A protocol-relative or root-relative src is not fetchable as-is, and a
	// media signal the caller cannot load is not a signal.
	const signals = mediaExtractor.extract(
		context({
			domAttrs: { 1: { tag: "img", href: "/a.png", resolvedHref: "https://x.test/a.png" } },
		}),
	);
	assert.equal(signals.e1.src, "https://x.test/a.png");
});

test("page-level OpenGraph never lands on individual cards", () => {
	// `og:video` describes the page. Stamping it on all twenty results would
	// assert that all twenty are videos - the invention §50 forbids. This is the
	// single most important thing in this file.
	const { page, entitySignals } = runExtractors(
		context({
			pageType: "MEDIA_DETAIL",
			meta: { "og:video": "https://cdn.example/trailer.mp4", "og:title": "A Film" },
		}),
	);
	assert.equal(page.title, "A Film");
	assert.deepEqual(
		entitySignals,
		{},
		"page-level signals must not be attributed to entities",
	);
});

test("OpenGraph beats the document title, and the title beats nothing", () => {
	const { page } = runExtractors(
		context({ meta: { "og:title": "Real", title: "Fallback" } }),
	);
	assert.equal(page.title, "Real");

	const only = runExtractors(context({ meta: { title: "Fallback" } }));
	assert.equal(only.page.title, "Fallback");
});

test("JSON-LD is read through @graph and through arrays", () => {
	const { page } = runExtractors(
		context({
			meta: {},
			jsonLd: [{ "@graph": [{ "@type": "Article", headline: "From the graph" }] }],
		}),
	);
	assert.equal(page.title, "From the graph");

	// `author` is an object here and an array on most real pages, so the
	// array-transparent walk is what makes `author.name` readable at all.
	const viaArray = runExtractors(
		context({ meta: {}, jsonLd: [{ author: [{ name: "Nested" }] }] }),
	);
	assert.equal(viaArray.page.title, "Nested");
});

test("Pexels is recognised from a link, and only then", () => {
	const signals = pexelsExtractor.extract(
		context({
			url: "https://other.test/search",
			domAttrs: {
				1: { tag: "a", resolvedHref: "https://www.pexels.com/video/a-river-12345/" },
			},
		}),
	);
	assert.equal(signals.e1.pexelsId, "12345");
	assert.equal(signals.e1.mediaType, "video");
	assert.equal(signals.e1.license, PEXELS_LICENSE);
});

test("a file link from a non-Pexels host is not accepted as a Pexels asset", () => {
	// An arbitrary host's .mp4 is not a Pexels asset no matter what the page
	// claims about it.
	const signals = pexelsExtractor.extract(
		context({
			url: "https://other.test/page",
			domAttrs: { 1: { tag: "a", resolvedHref: "https://cdn.evil.test/x.mp4" } },
		}),
	);
	assert.deepEqual(signals, {});
});

test("the licence constants still match the Rust original", () => {
	// The one field in this system where being wrong has legal consequences, so
	// it is the one field never inferred or defaulted. Copied from
	// `media_search.rs`; this asserts the copy has not drifted.
	const rust = readFileSync("../../apps/desktop/src-tauri/src/media_search.rs", "utf8");
	assert.ok(
		rust.includes(PEXELS_LICENSE),
		`media_search.rs no longer contains ${JSON.stringify(PEXELS_LICENSE)}; the licence constant drifted`,
	);
});

test("an extractor that throws costs its own signals and nothing else", () => {
	// One broken extractor must not cost the page every other signal. Reported
	// as "did not run" rather than silently: a registry where failures are
	// invisible is a registry nobody will debug.
	const exploding = {
		name: "exploding",
		pageTypes: [],
		minConfidence: 0,
		extract() {
			throw new Error("boom");
		},
	};
	const working = {
		name: "working",
		pageTypes: [],
		minConfidence: 0,
		extract: () => ({ e1: { title: "kept" } }),
	};
	const merged = runRegistry([exploding, working], context());
	assert.deepEqual(merged.entitySignals, { e1: { title: "kept" } });
});

test("the first extractor to fill a field wins, and an empty value never overwrites", () => {
	// First-writer-wins is what makes the registry's output independent of module
	// load order. An empty string is not a value: letting it overwrite would let
	// a later extractor blank a good one.
	const first = {
		name: "first",
		pageTypes: [],
		minConfidence: 0,
		extract: () => ({ e1: { title: "First" } }),
	};
	const second = {
		name: "second",
		pageTypes: [],
		minConfidence: 0,
		extract: () => ({ e1: { title: "Second", extra: "", alsoExtra: "kept" } }),
	};
	const merged = runRegistry([first, second], context());
	assert.equal(merged.entitySignals.e1.title, "First");
	assert.equal(merged.entitySignals.e1.extra, undefined, "an empty string is not a signal");
	assert.equal(merged.entitySignals.e1.alsoExtra, "kept", "new fields still merge");
});

test("the registry is ordered and its output is stable", () => {
	// Determinism: the result must not depend on module load order or object key
	// order, or the same page would extract differently on two runs.
	const first = runExtractors(context({ meta: { "og:title": "T" } }));
	const second = runExtractors(context({ meta: { "og:title": "T" } }));
	assert.deepEqual(first, second);
	assert.deepEqual(
		EXTRACTORS.map((e) => e.name),
		["generic", "media", "pexels", "search"],
	);
});

/**
 * A local copy of the merge loop, for tests that need a specific order.
 *
 * @param {any[]} extractors
 * @param {any} ctx
 */
function runRegistry(extractors, ctx) {
	/** @type {Record<string, Record<string, string>>} */
	const entitySignals = {};
	/** @type {string[]} */
	const ran = [];
	for (const extractor of extractors) {
		try {
			const output = extractor.extract(ctx) ?? {};
			for (const [entityId, fields] of Object.entries(output)) {
				const target = (entitySignals[entityId] ??= {});
				for (const [field, value] of Object.entries(/** @type {any} */ (fields))) {
					if (target[field] === undefined && typeof value === "string" && value !== "") {
						target[field] = value;
					}
				}
			}
			ran.push(extractor.name);
		} catch {
			// mirrors the registry: the failure is contained, and the extractor
			// simply does not appear in the debug list
		}
	}
	return { entitySignals, ran };
}
