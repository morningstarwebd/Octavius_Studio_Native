// The deterministic half of the research loop (§0.F, §9.6, correction 9).
//
// ## What this is, and what it deliberately is not
//
// This module *gathers evidence* and *counts honestly*. It never ranks, never
// picks what to show, and never calls a model. Step 9 of §0.F - ranking - is
// Agent X's, and the boundary is what makes the system trustworthy: the agent
// sees exactly the data the window shows, so the chat answer and the UI can never
// disagree about how much was actually read.
//
// The temptation this module exists to resist is "helpfully" filling a gap. A
// candidate with no source is worse than no candidate, because the user cannot
// tell that it was invented - and this system's entire claim is that it does
// not invent things.
//
// ## No model, no network
//
// There is no LLM client, no `fetch`, and no network import anywhere in
// `session/**`, and `browser-perception-contract.test.ts` asserts it. Every
// decision here is a comparison or a counter.
//
// ## The budget is not advisory
//
// Every ceiling in `ResearchBudget` is checked before the work happens, and the
// refusal says *which* ceiling stopped it. "You hit a limit" sends someone
// looking in the wrong place; "you already read that page" does not.

/**
 * @typedef {object} ResearchBudget
 * @property {number} maxSources distinct pages the agent may read
 * @property {number} maxPages total navigations, including repeats of one domain
 * @property {number} maxTabs tabs open at once
 * @property {number} maxSearchQueries search queries it may issue
 * @property {number} maxResearchTimeMs wall-clock ceiling
 * @property {number} minSourcesBeforePresent below this many domains, coverage is thin
 */

/**
 * @typedef {object} Candidate
 * @property {string} id
 * @property {Record<string, string | number | null>} fields
 * @property {string[]} evidence URLs this candidate's fields came from
 * @property {string} fingerprint dedupe key over (title, creator, duration, resolution)
 */

/** The locked default, identical to `ResearchBudget::default()` in Rust. */
export const DEFAULT_BUDGET = /** @type {ResearchBudget} */ ({
	maxSources: 20,
	maxPages: 30,
	maxTabs: 8,
	maxSearchQueries: 5,
	maxResearchTimeMs: 180_000,
	minSourcesBeforePresent: 3,
});

/**
 * The registrable domain of a URL, or `null` if it has none.
 *
 * Deliberately crude: strip the scheme, take the host, drop a leading `www.`.
 * A public-suffix list would be more correct and would also be a network fetch
 * or a dependency, and the only thing this is used for is counting *distinct
 * sites* so a report cannot claim twenty sources when it read one domain twenty
 * times. For that purpose, `a.example.com` and `b.example.com` counting as one
 * is the safe direction to be wrong in - it under-claims.
 *
 * @param {string} url
 * @returns {string | null}
 */
export function registrableDomain(url) {
	const trimmed = String(url ?? "").trim();
	if (!trimmed) return null;
	const withoutScheme = trimmed.replace(/^[a-z][a-z0-9+.-]*:\/\//i, "");
	const host = withoutScheme.split(/[/?#]/)[0].toLowerCase();
	if (!host) return null;
	return host.startsWith("www.") ? host.slice(4) : host;
}

/**
 * Normalise the budget, accepting either the Rust snake_case wire shape or the
 * camelCase the editor uses.
 *
 * Written because the budget crosses a Tauri boundary and the two sides spell it
 * differently. Silently reading `undefined` from a misspelled key would leave
 * `maxSources` as `NaN`, and `x >= NaN` is false - so every ceiling would pass
 * and the budget would be unlimited, which is the worst possible failure for the
 * one module whose job is enforcing limits.
 *
 * @param {any} raw
 * @returns {ResearchBudget}
 */
export function normalizeBudget(raw) {
	const b = raw ?? {};
	/**
	 * @param {...string} keys
	 * @returns {number}
	 */
	const num = (...keys) => {
		for (const key of keys) {
			const value = b[key];
			if (typeof value === "number" && Number.isFinite(value)) return value;
		}
		return Number.NaN;
	};
	const budget = {
		maxSources: num("maxSources", "max_sources"),
		maxPages: num("maxPages", "max_pages"),
		maxTabs: num("maxTabs", "max_tabs"),
		maxSearchQueries: num("maxSearchQueries", "max_search_queries"),
		maxResearchTimeMs: num("maxResearchTimeMs", "max_research_time_ms"),
		minSourcesBeforePresent: num("minSourcesBeforePresent", "min_sources_before_present"),
	};
	for (const [key, value] of Object.entries(budget)) {
		if (!Number.isFinite(value)) {
			throw new TypeError(`researchBudget.${key} is missing or not a finite number`);
		}
	}
	return budget;
}

/**
 * @param {object} [options]
 * @param {any} [options.budget] snake_case or camelCase; defaults to the locked one
 * @param {() => number} [options.now] injectable clock, so the time ceiling is testable
 */
export function createResearchSession({ budget, now } = {}) {
	const limits = budget ? normalizeBudget(budget) : { ...DEFAULT_BUDGET };
	const clock = typeof now === "function" ? now : () => Date.now();
	const startedAt = clock();

	/** @type {string[]} every URL admitted, in order */
	const sources = [];
	/** @type {Set<string>} registrable domains seen */
	const domains = new Set();
	/** @type {Map<string, number>} admitted URL -> pages loaded at that point */
	const pageCounts = new Map();
	/** @type {Candidate[]} */
	const candidates = [];
	let tabsOpen = 0;
	let queriesIssued = 0;
	let pagesLoaded = 0;
	/**
	 * How many of the most recent sources each contributed. Kept as a ring so
	 * `diminishingReturns` can answer without walking history.
	 * @type {number[]}
	 */
	const contributionHistory = [];

	/**
	 * Deterministic intent slots from a natural-language request. No LLM.
	 *
	 * "Deterministic" is the whole point: the same request always yields the same
	 * slots, so a run is reproducible and a diff between two runs means something
	 * changed on the page rather than changed in the model.
	 *
	 * @param {string} request
	 */
	function generateIntent(request) {
		const text = String(request ?? "").trim().toLowerCase();
		/** @type {string[]} */
		const terms = [];
		for (const word of text.split(/[^a-z0-9]+/)) {
			// Stopwords are dropped rather than stemmed: a research query built
			// from "the" and "of" retrieves nothing, and the budget it burns is
			// real.
			if (word.length < 3) continue;
			if (STOP_WORDS.has(word)) continue;
			if (!terms.includes(word)) terms.push(word);
		}
		return {
			request: String(request ?? ""),
			terms,
			// A page type the classifier will confirm or correct; a *hypothesis*,
			// never an assertion. The window may well say otherwise.
			hypothesisedPageType: text.includes("login") || text.includes("sign in") ? "LOGIN" : "UNKNOWN",
			// Left to Agent X (§0.F step 9). Present as `null` so it is visibly
			// this module's job not to fill it.
			ranking: null,
		};
	}

	/**
	 * Admit a source, or refuse it naming the ceiling that stopped it.
	 *
	 * Checked cheapest-refusal-first, matching the Rust ledger: a duplicate is
	 * the easiest thing to explain, and reporting a ceiling to someone who had
	 * already read that page sends them looking in the wrong place.
	 *
	 * @param {string} url
	 * @returns {{ok: true, isNew: boolean, domain: string | null} | {ok: false, code: string, detail?: string}}
	 */
	function admitSource(url) {
		const trimmed = String(url ?? "").trim();
		if (!trimmed) return { ok: false, code: "EMPTY_SOURCE" };
		if (elapsed() >= limits.maxResearchTimeMs) {
			return { ok: false, code: "RESEARCH_TIME_CEILING", detail: String(limits.maxResearchTimeMs) };
		}
		if (sources.includes(trimmed)) {
			return { ok: false, code: "ALREADY_INSPECTED", detail: trimmed };
		}
		if (sources.length >= limits.maxSources) {
			return { ok: false, code: "SOURCE_CEILING", detail: String(limits.maxSources) };
		}
		if (pagesLoaded >= limits.maxPages) {
			return { ok: false, code: "PAGE_CEILING", detail: String(limits.maxPages) };
		}
		if (tabsOpen >= limits.maxTabs) {
			return { ok: false, code: "TAB_CEILING", detail: String(limits.maxTabs) };
		}
		sources.push(trimmed);
		pagesLoaded += 1;
		tabsOpen += 1;
		pageCounts.set(trimmed, pageCounts.size);
		const domain = registrableDomain(trimmed);
		if (domain) domains.add(domain);
		return { ok: true, isNew: true, domain };
	}

	/** @param {string} tabId */
	function closeTab(tabId) {
		if (tabId === undefined) return;
		tabsOpen = Math.max(0, tabsOpen - 1);
	}

	/**
	 * Record a search query against the ceiling.
	 * @returns {{ok: true} | {ok: false, code: string, detail?: string}}
	 */
	function issueQuery() {
		if (queriesIssued >= limits.maxSearchQueries) {
			return { ok: false, code: "QUERY_CEILING", detail: String(limits.maxSearchQueries) };
		}
		queriesIssued += 1;
		return { ok: true };
	}

	/**
	 * Merge entities perceived on a source into the candidate set.
	 *
	 * `entities` are PageModel entities, each already carrying a per-field
	 * `verified` flag. Only verified fields are copied: an unverified field is
	 * the perception layer saying "I think this might be the title", and
	 * promoting it to a candidate value would launder a guess into a fact.
	 *
	 * @param {string} url the source these entities came from
	 * @param {any[]} entities
	 * @returns {{added: number, merged: number}}
	 */
	function observeSource(url, entities) {
		const source = String(url ?? "");
		let added = 0;
		let merged = 0;
		for (const entity of Array.isArray(entities) ? entities : []) {
			/** @type {Record<string, string | number | null>} */
			const fields = {};
			for (const [name, field] of Object.entries(entity?.fields ?? {})) {
				if (field?.verified === true && field.value !== null && field.value !== "") {
					fields[name] = /** @type {string | number} */ (field.value);
				}
			}
			if (Object.keys(fields).length === 0) continue;
			const fingerprint = fingerprintOf(fields);
			const existing = candidates.find((c) => c.fingerprint === fingerprint);
			if (existing) {
				// Merged, not replaced: the second source's *evidence* is added to
				// what is already known, so a candidate corroborated by three sites
				// can say so.
				if (source && !existing.evidence.includes(source)) existing.evidence.push(source);
				merged += 1;
				continue;
			}
			candidates.push({
				id: `c${candidates.length + 1}`,
				fields,
				evidence: source ? [source] : [],
				fingerprint,
			});
			added += 1;
		}
		contributionHistory.push(added);
		return { added, merged };
	}

	/**
	 * The dedupe fingerprint over (title, creator, duration, resolution).
	 *
	 * Case-folded and whitespace-collapsed, because the same asset on two sites
	 * differs by exactly that much and by nothing else that matters. A
	 * fingerprint that is too strict reports five copies of one video; one that
	 * is too loose merges two different videos into one, which is the worse error
	 * because the user then cannot find the one they wanted.
	 *
	 * @param {Record<string, any>} fields
	 * @returns {string}
	 */
	function fingerprintOf(fields) {
		return ["title", "creator", "duration", "resolution"]
			.map((name) => fold(fields[name]))
			.join("|");
	}

	/**
	 * Whether the last `n` sources added nothing new.
	 *
	 * This is the stop signal. Continuing to crawl past the point of return is
	 * how a bounded budget turns into an unbounded bill, and it produces no
	 * information: if the last few pages taught us nothing, the next few will
	 * not either.
	 *
	 * @param {number} n
	 * @returns {boolean}
	 */
	function diminishingReturns(n) {
		const window = Number.isFinite(n) && n > 0 ? Math.floor(n) : 0;
		if (window === 0) return false;
		if (contributionHistory.length < window) return false;
		return contributionHistory.slice(-window).every((added) => added === 0);
	}

	function elapsed() {
		return Math.max(0, clock() - startedAt);
	}

	/**
	 * How honest the result is allowed to sound.
	 *
	 * Distinct **domains**, not distinct pages. Twenty pages from one site are
	 * one source wearing a hat, and reporting them as twenty is the specific
	 * dishonesty this method exists to prevent - so `sourcesInspected` and
	 * `distinctDomains` are reported separately and never conflated.
	 *
	 * @returns {"none" | "thin" | "present"}
	 */
	function coverage() {
		if (domains.size === 0) return "none";
		if (domains.size < limits.minSourcesBeforePresent) return "thin";
		return "present";
	}

	/** The strip the UI shows and the summary quotes (§0.E / §7.8). */
	function report() {
		return {
			sourcesInspected: sources.length,
			distinctDomains: domains.size,
			pagesPerceived: pagesLoaded,
			queriesIssued,
			elapsedMs: elapsed(),
			tabsOpen,
			candidateCount: candidates.length,
			coverage: coverage(),
			budget: { ...limits },
		};
	}

	/**
	 * The candidates, with their evidence. No ordering claim beyond insertion
	 * order: ranking is Agent X's, and this module returning a sorted list would
	 * be a ranking by another name.
	 */
	function evidence() {
		return candidates.map((c) => ({
			id: c.id,
			fields: { ...c.fields },
			evidence: [...c.evidence],
		}));
	}

	return {
		limits,
		generateIntent,
		admitSource,
		closeTab,
		issueQuery,
		observeSource,
		fingerprintOf,
		diminishingReturns,
		coverage,
		report,
		evidence,
		/** Test seam. Not part of the research API. */
		_contributionHistory: () => [...contributionHistory],
	};
}

/**
 * Words that carry no retrieval signal. Small on purpose: an aggressive list
 * would strip real query terms, and the cost of a bad stopword is a wasted
 * budgeted page.
 */
const STOP_WORDS = new Set([
	"the", "and", "for", "with", "that", "this", "from", "are", "was", "were",
	"you", "your", "our", "their", "its", "has", "have", "had", "not", "but",
	"all", "any", "can", "get", "how", "what", "when", "where", "which", "who",
	"why", "about", "into", "over", "than", "then", "them", "they", "some",
	"best", "good", "great", "find", "show", "give", "make", "take",
]);

/** @param {any} value */
function fold(value) {
	if (value === null || value === undefined) return "";
	return String(value).replace(/\s+/g, " ").trim().toLowerCase();
}
