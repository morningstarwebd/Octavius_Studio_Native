// Generic search-engine result cards (§9.4).
//
// ## Why this is an extractor
//
// Card detection already exists (`entities.mjs::detectCards`) and it works from
// structure alone: repeated blocks with the same shape. That is the right
// primary signal and this extractor does not second-guess it.
//
// What this adds is the *label*. A card whose only text is a URL and a date is
// structurally a card but tells the user nothing, because `detectCards` cannot
// know which of the eight links is the title. This reads the page's own idea of
// a result heading - the `h2`/`h3` inside each card on every major engine - and
// uses it when the card has no better label.
//
// ## Why it must not invent one
//
// The fallback chain ends at "no label". It does not end at "the longest link
// text" or "the link that looks most like a title". A card labelled with the
// site name instead of the article title is worse than an unlabelled card,
// because the user cannot tell that it is wrong.

/** Tags that engines use for a result heading, most specific first. */
const HEADING_TAGS = ["h2", "h3"];

/**
 * @param {object} context
 * @param {any[]} context.elements
 * @param {Record<number, any>} context.domAttrs
 * @param {any[]} context.entities
 * @returns {Record<string, Record<string, string>>}
 */
export function extract(context) {
	const { elements, domAttrs, entities } = context ?? {};
	if (!Array.isArray(elements) || !Array.isArray(entities) || entities.length === 0) {
		return {};
	}

	/** @type {Map<number, any>} */
	const byNode = new Map();
	for (const element of elements) {
		if (element && typeof element.backendNodeId === "number") {
			byNode.set(element.backendNodeId, element);
		}
	}

	/** @type {Record<string, Record<string, string>>} */
	const signals = {};
	for (const entity of entities) {
		const members = new Set(Array.isArray(entity.memberIds) ? entity.memberIds : []);
		if (members.size === 0) continue;
		for (const tag of HEADING_TAGS) {
			for (const nodeId of members) {
				const attrs = domAttrs?.[nodeId];
				if (!attrs || String(attrs.tag ?? "").toLowerCase() !== tag) continue;
				const text = textOf(byNode.get(nodeId));
				if (!text) continue;
				signals[entity.id] = { title: text, titleSource: `serp:${tag}` };
				break;
			}
			if (signals[entity.id]) break;
		}
	}
	return signals;
}

/** @type {{pageTypes: readonly string[], minConfidence: number, extract: (context: any) => any}} */
export const searchExtractor = {
	pageTypes: ["SEARCH_RESULTS"],
	// Only a page already classified as results is worth scanning for result
	// headings. Running it everywhere would stamp a `h2` onto every card-shaped
	// block on a forum or a product page, so the registry's `minConfidence` gate
	// is what makes that safe.
	minConfidence: 0.5,
	extract,
};

/** @param {any} element */
function textOf(element) {
	const text = element?.text ?? element?.name ?? element?.label;
	return typeof text === "string" ? text.replace(/\s+/g, " ").trim() : "";
}
