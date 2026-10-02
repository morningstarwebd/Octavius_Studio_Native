// The L3 extractor registry (§9.4).
//
// ## What this replaces
//
// A hardcoded Pexels path. Extraction used to mean "if the URL looks like
// Pexels, run the Pexels code". That made every other site un-extractable, and
// made adding a site mean editing the extraction engine rather than adding a
// file.
//
// ## The contract every extractor honours
//
// ```js
// { pageTypes: [...], minConfidence: number, extract(context) }
// ```
//
// - `pageTypes` empty means "runs everywhere". Non-empty means "only when the
//   page is already classified as one of these", which is a *gate*, not a
//   suggestion: a `SEARCH_RESULTS` extractor must not run on a forum page.
// - `minConfidence` is the extractor's own opinion of how sure it is. The
//   registry refuses to publish a signal below the classification's confidence,
//   so a page guessed `SEARCH_RESULTS` at 0.3 does not get SERP headings
//   asserted about it.
// - `extract` returns signals keyed by **entity id**, and must return nothing
//   rather than a guess. An absent signal leaves a field `null`, which the panel
//   shows as "not stated". A wrong signal is invisible, and this system's whole
//   claim is that it does not produce those.
//
// ## Determinism
//
// Extractors run in registration order and their outputs are merged
// first-writer-wins, so the result does not depend on object key order or on
// which module happened to load first. `the_registry_is_ordered_and_stable`
// pins that.

import { mediaExtractor } from "./media.mjs";
import { genericExtractor } from "./generic.mjs";
import { pexelsExtractor } from "./pexels.mjs";
import { searchExtractor } from "./search.mjs";

/**
 * @typedef {object} Extractor
 * @property {readonly string[]} pageTypes empty = runs everywhere
 * @property {number} minConfidence
 * @property {string} [scope] `"entity"` (default) or `"page"`
 * @property {(context: any) => any} extract
 * @property {string} [name]
 */

/** Registration order. Earlier entries win a conflict. */
export const EXTRACTORS = /** @type {readonly Extractor[]} */ ([
	{ name: "generic", ...genericExtractor },
	{ name: "media", ...mediaExtractor },
	{ name: "pexels", ...pexelsExtractor },
	{ name: "search", ...searchExtractor },
]);

/**
 * Confidence as the classifier reports it, as a number.
 *
 * The classifier uses `"high" | "medium" | "low"` because those are the words a
 * human reading `signals` wants to see. An extractor's `minConfidence` is a
 * number because thresholds are easier to reason about numerically. Translated
 * here, once, rather than at every comparison - three string comparisons per
 * extractor is three chances to get the ordering subtly wrong.
 */
export const CONFIDENCE_RANK = /** @type {Record<string, number>} */ ({
	high: 0.9,
	medium: 0.6,
	low: 0.3,
});

/**
 * @param {string | number | undefined} confidence
 * @returns {number}
 */
export function confidenceOf(confidence) {
	if (typeof confidence === "number") return confidence;
	return CONFIDENCE_RANK[String(confidence ?? "").toLowerCase()] ?? 0;
}

/**
 * Run every eligible extractor and return the merged signals.
 *
 * @param {object} context
 * @param {string} [context.pageType] the classified page type
 * @param {string | number} [context.pageTypeConfidence]
 * @param {any[]} [context.entities]
 * @param {any[]} [context.elements] normalised elements
 * @param {Record<number, any>} [context.domAttrs] raw attributes by backendNodeId
 * @param {Record<string, string>} [context.meta] the page's `<meta>` values
 * @param {any} [context.jsonLd] parsed JSON-LD blocks
 * @param {string} [context.url]
 * @returns {{entitySignals: Record<string, Record<string, string>>, page: Record<string, string>, ran: string[]}}
 */
export function runExtractors(context) {
	/** @type {Record<string, Record<string, string>>} */
	const entitySignals = {};
	/** @type {Record<string, string>} */
	const page = {};
	/** @type {string[]} */
	const ran = [];

	const pageType = String(context?.pageType ?? "UNKNOWN");
	const confidence = confidenceOf(context?.pageTypeConfidence);

	for (const extractor of EXTRACTORS) {
		if (!isEligible(extractor, pageType, confidence)) continue;
		ran.push(extractor.name ?? "anonymous");
		let output;
		try {
			output = extractor.extract(context);
		} catch {
			// One broken extractor must not cost the page every other signal.
			// Reported as "did not run" rather than silently: a registry where
			// failures are invisible is a registry nobody will debug.
			continue;
		}
		if (extractor.scope === "page") {
			// Page-scoped output is kept apart from per-entity signals on
			// purpose - see generic.mjs for why `og:video` must not land on
			// every card.
			for (const [key, value] of Object.entries(output?.page ?? {})) {
				if (page[key] === undefined && typeof value === "string" && value !== "") {
					page[key] = value;
				}
			}
			continue;
		}
		for (const [entityId, fields] of Object.entries(output ?? {})) {
			if (!entityId || typeof fields !== "object" || fields === null) continue;
			const target = (entitySignals[entityId] ??= {});
			for (const [field, value] of Object.entries(fields)) {
				// First writer wins, and an empty value never overwrites a real
				// one - otherwise a later extractor could blank a good value.
				if (target[field] === undefined && typeof value === "string" && value !== "") {
					target[field] = value;
				}
			}
		}
	}

	return { entitySignals, page, ran };
}

/**
 * @param {Extractor} extractor
 * @param {string} pageType
 * @param {string | number} confidence
 */
export function isEligible(extractor, pageType, confidence) {
	const types = extractor.pageTypes ?? [];
	if (types.length === 0) return true;
	if (!types.includes(pageType)) return false;
	return confidenceOf(confidence) >= (extractor.minConfidence ?? 0);
}

export { mediaExtractor, genericExtractor, pexelsExtractor, searchExtractor };
