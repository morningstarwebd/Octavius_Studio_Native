// Per-page media signals from real media elements (§9.4).
//
// ## Why this is an extractor and not part of the model
//
// The PageModel deliberately withholds anything the current intent does not
// need. A `<video>` element's `src` is exactly the kind of thing that gets
// dropped on a `generic` perceive - and correctly so. This extractor reads the
// *raw* element list instead, so a media signal is available without widening
// the model for every page that is not a video page.
//
// ## The honesty rule
//
// `mergeMediaSignals` only fills a field that is currently `null`, and only from
// a non-empty value. That is what makes this safe to run unconditionally: a
// signal that is absent leaves the field null, which the panel renders as "not
// stated". An extractor that guessed here would be inventing §50's facts, and
// the failure is invisible - a plausible URL on a card the user is about to
// click.
//
// So: no synthesised URLs, no filename-as-title, no "probably a video" from a
// class name. If the page did not say, this returns nothing.

/** @typedef {import("../entities.mjs").PageEntity} PageEntity */

/** How a media URL was arrived at. Reported so a reader can weigh it. */
const SIGNAL_SOURCE = "element";

/**
 * Media-bearing tags, and the attribute that carries the URL.
 *
 * `source` is listed separately from its parent because a `<video>` with
 * `<source>` children is the common case: the `src` on the parent is often
 * absent or a fallback, and the real asset is on the child.
 */
/** @type {Record<string, string>} */
const MEDIA_TAGS = {
	video: "src",
	audio: "src",
	source: "src",
	img: "src",
	iframe: "src",
	embed: "src",
};

/** Tags whose text content is a usable title when no attribute says so. */
const TITLEABLE = new Set(["video", "audio", "iframe"]);

/**
 * Pull media signals out of the raw DOM attributes, keyed by entity id.
 *
 * Reads `domAttrs` rather than the normalised element list, because the
 * attributes *are* the signal: `<source src>` is an attribute, and the element
 * list would only be consulted for a text fallback that turns out not to be
 * needed. Requiring both would mean an extractor silently returns nothing
 * whenever one of them is absent.
 *
 * @param {object} context
 * @param {Record<number, any>} [context.domAttrs] by backendNodeId
 * @param {any[]} [context.entities]
 * @returns {Record<string, Record<string, string>>}
 */
export function extract(context) {
	const { domAttrs, entities } = context ?? {};
	if (!domAttrs || !Array.isArray(entities) || entities.length === 0) {
		return {};
	}

	/** @type {Record<string, Record<string, string>>} */
	const signals = {};
	for (const entity of entities) {
		const members = Array.isArray(entity.memberIds) ? entity.memberIds : [];
		/** @type {Record<string, string>} */
		const found = {};
		for (const nodeId of members) {
			const attrs = domAttrs[nodeId];
			if (!attrs) continue;
			const tag = String(attrs.tag ?? "").toLowerCase();
			if (!Object.hasOwn(MEDIA_TAGS, tag)) continue;
			const field = MEDIA_TAGS[tag];

			// `resolvedHref` is preferred over `href`: the raw attribute may be
			// protocol-relative or root-relative, and a media signal the caller
			// cannot fetch is not a signal.
			const url = firstNonEmpty(attrs.resolvedHref, attrs.src, attrs.href);
			if (url && !found[field]) {
				found[field] = url;
				found[`${field}Source`] = SIGNAL_SOURCE;
			}
			// An `<img>` inside a link is the card's real image far more often
			// than a background image is, so the alt text is a better title than
			// nothing.
			if (!found.title) {
				const title = firstNonEmpty(attrs.alt, attrs.ariaLabel, attrs.title);
				if (title) found.title = title;
			}
		}
		if (Object.keys(found).length > 0) signals[entity.id] = found;
	}
	return signals;
}

/** @type {{pageTypes: readonly string[], minConfidence: number, extract: (context: any) => any}} */
export const mediaExtractor = {
	// Media signals are read from elements, not inferred from the page type, so
	// this runs everywhere. Restricting it to `MEDIA_DETAIL` would mean a
	// `SEARCH_RESULTS` page of videos reports nothing, which is the page where
	// they are most wanted.
	pageTypes: [],
	minConfidence: 0,
	extract,
};

/** @param {...unknown} values */
function firstNonEmpty(...values) {
	for (const value of values) {
		if (typeof value === "string" && value.trim() !== "") return value.trim();
	}
	return "";
}
