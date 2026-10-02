// Pexels, graduated out of `media_search.rs` (§9.3, §9.4).
//
// ## Why graduate it
//
// `pexels_browser_search` was a hand-rolled extractor living in Rust, opening up
// to six pages sequentially, one tab at a time, four round-trips each. Its logic
// - which URL is the video page, which URL is the file, the licence constants -
// is page knowledge, and page knowledge belongs next to the other page
// knowledge so that `media_search.rs` stops being the only place that knows how
// to read a media page.
//
// ## What stays in Rust
//
// `clean_query` and the API path. A provider integration is an *accelerator*,
// not the foundation (§161): if Pexels changes its markup tomorrow, the generic
// path still reads the page and this extractor simply stops contributing.
//
// ## The licence constants are the point
//
// They are copied verbatim from the Rust original and asserted against it by
// `pexels.mjs` reading the Rust file. A licence constant is the one field in
// this system where being wrong has legal rather than ergonomic consequences, so
// it is the one field that is never inferred, defaulted, or guessed.

/** Copied from `media_search.rs`. Asserted equal by the tests. */
export const PEXELS_LICENSE = "Pexels License";

/** Copied from `media_search.rs`. */
export const PEXELS_ATTRIBUTION = "Free to use";

/** A Pexels media page URL, if this is one. */
const VIDEO_PAGE = /^https:\/\/www\.pexels\.com\/video\/[^/]+-(\d+)\/?$/;
const PHOTO_PAGE = /^https:\/\/www\.pexels\.com\/photo\/[^/]*?-(\d+)\/?$/;

/**
 * @param {object} context
 * @param {any[]} context.elements
 * @param {Record<number, any>} context.domAttrs
 * @param {any[]} context.entities
 * @param {string} [context.url]
 * @returns {Record<string, Record<string, string>>}
 */
export function extract(context) {
	const { elements, domAttrs, entities } = context ?? {};
	if (!Array.isArray(elements) || !Array.isArray(entities) || entities.length === 0) {
		return {};
	}

	// Only a Pexels page is worth the scan. Checked against the page URL *and*
	// every link, because a search on Pexels lists photo pages and a search on
	// another site can link out to one.
	const isPexels = String(context?.url ?? "").includes("pexels.com");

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
		/** @type {Record<string, string>} */
		const found = {};
		for (const nodeId of entity.memberIds ?? []) {
			const attrs = domAttrs?.[nodeId];
			if (!attrs) continue;
			const href = attrs.resolvedHref ?? attrs.href;
			if (typeof href !== "string" || !href) continue;
			const isPexelsLink = isPexels || href.includes("pexels.com");

			const video = VIDEO_PAGE.exec(href);
			if (video) {
				found.pexelsId = video[1];
				found.pexelsPage = href;
				found.mediaType = "video";
				found.license = PEXELS_LICENSE;
				break;
			}
			const photo = PHOTO_PAGE.exec(href);
			if (photo) {
				found.pexelsId = photo[1];
				found.pexelsPage = href;
				found.mediaType = "photo";
				found.license = PEXELS_LICENSE;
				break;
			}
			// A direct file link is the highest-value signal Pexels offers, but
			// only accept one from Pexels itself: an arbitrary host's `.mp4` is
			// not a Pexels asset no matter what the page claims.
			if (isPexelsLink && /\.(mp4|webm|jpe?g|png)(\?|$)/i.test(href)) {
				found.src = href;
				found.mediaType ??= /\.mp4$|\.webm$/i.test(href) ? "video" : "photo";
			}
		}
		if (Object.keys(found).length > 0) {
			found.attribution = PEXELS_ATTRIBUTION;
			signals[entity.id] = found;
		}
	}
	return signals;
}

/** @type {{pageTypes: readonly string[], minConfidence: number, extract: (context: any) => any}} */
export const pexelsExtractor = {
	// Media pages, on Pexels or on a page that links to one.
	pageTypes: ["MEDIA_DETAIL", "MEDIA_LIBRARY", "SEARCH_RESULTS"],
	minConfidence: 0.8,
	extract,
};
