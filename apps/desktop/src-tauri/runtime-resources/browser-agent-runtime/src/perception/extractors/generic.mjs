// OpenGraph / JSON-LD / microdata page-level facts (§9.4).
//
// ## Scope, deliberately narrow
//
// These are **page-level** signals, not per-card ones. `og:video` on a search
// results page describes the *page*, not each of the twenty results on it, and
// stamping it onto every card would assert that all twenty are videos - which
// is the invention §50 forbids. The registry routes this extractor's output
// away from `entitySignals` for exactly that reason.
//
// What it *is* good for is the page block: a canonical URL, a site name, an
// author. Those are the facts a panel shows about "this page" rather than about
// any one thing on it, and they are exactly the facts a hand-written
// `meta[name=...]` extractor would miss on an arbitrary page.

/** OpenGraph properties worth reading. Everything else is noise for our use. */
const OG_FIELDS = /** @type {const} */ (["title", "description", "url", "site_name", "type"]);

/** JSON-LD paths worth reading, in priority order. */
const JSONLD_PATHS = /** @type {readonly (readonly string[])[]} */ ([
	["headline"],
	["name"],
	["author", "name"],
	["publisher", "name"],
	["description"],
	["url"],
	["@id"],
]);

/**
 * @param {object} context
 * @param {Record<string, string>} [context.meta] the page's `<meta>` values
 * @param {any} [context.jsonLd] parsed JSON-LD blocks, if already available
 * @param {string} [context.url]
 * @returns {{page: Record<string, string>, source: Record<string, string>}}
 */
export function extract(context) {
	/** @type {Record<string, string>} */
	const page = {};
	/** @type {Record<string, string>} */
	const source = {};
	const meta = context?.meta ?? {};

	for (const field of OG_FIELDS) {
		const value = str(meta[`og:${field}`]);
		if (value) {
			page[canonical(field)] = value;
			source[canonical(field)] = "opengraph";
		}
	}
	// A `<title>` is a weaker signal than `og:title` and must not overwrite it,
	// so it is only consulted for fields nothing else filled.
	if (!page.title) {
		const value = str(meta.title);
		if (value) {
			page.title = value;
			source.title = "title";
		}
	}
	if (!page.description) {
		const value = str(meta.description);
		if (value) {
			page.description = value;
			source.description = "meta";
		}
	}

	for (const path of JSONLD_PATHS) {
		const found = lookupJsonLd(context?.jsonLd, path);
		if (found === undefined) continue;
		// `headline`, `name` and `@id` all mean "the thing's title or identity".
		// Mapped rather than passed through, so a page whose only structured data
		// is `headline` still fills `title` instead of inventing a `headline`
		// field nothing downstream reads.
		const key = JSONLD_FIELD_MAP[path[path.length - 1]] ?? path[path.length - 1];
		if (page[key]) continue; // OpenGraph and `<title>` win.
		page[key] = found;
		source[key] = `jsonld:${path.join(".")}`;
	}

	return { page, source };
}

/** JSON-LD's several spellings of "this thing's title". */
const JSONLD_FIELD_MAP = /** @type {Record<string, string>} */ ({
	headline: "title",
	name: "title",
	"@id": "url",
});

/** @type {{pageTypes: readonly string[], minConfidence: number, extract: (context: any) => any, scope: string}} */
export const genericExtractor = {
	pageTypes: [],
	minConfidence: 0,
	// `page`, not `entity`. See the module header for why.
	scope: "page",
	extract,
};

/** @param {unknown} value */
function str(value) {
	return typeof value === "string" && value.trim() !== "" ? value.trim() : "";
}

/** @param {string} field */
function canonical(field) {
	return field === "site_name" ? "siteName" : field;
}

/**
 * Walk a path through any JSON-LD block, traversing arrays transparently.
 *
 * @param {any} blocks
 * @param {readonly string[]} path
 * @returns {string | undefined}
 */
function lookupJsonLd(blocks, path) {
	if (blocks === undefined || blocks === null) return undefined;
	const roots = Array.isArray(blocks) ? blocks : [blocks];
	for (const root of roots) {
		const found = walk(root, path, 0);
		if (found !== undefined) return found;
	}
	return undefined;
}

/**
 * @param {any} node
 * @param {readonly string[]} path
 * @param {number} index
 * @returns {string | undefined}
 */
function walk(node, path, index) {
	if (node === null || node === undefined) return undefined;
	if (index >= path.length) {
		return typeof node === "string" ? node : undefined;
	}
	if (Array.isArray(node)) {
		for (const item of node) {
			const found = walk(item, path, index);
			if (found !== undefined) return found;
		}
		return undefined;
	}
	if (typeof node !== "object") return undefined;
	// `@graph` is the standard way to wrap a single entity, and a very common
	// one. Stepping into it transparently is the difference between reading a
	// schema.org page and silently reading nothing.
	if (index === 0 && node["@graph"] !== undefined && node[path[0]] === undefined) {
		/** @type {string | undefined} */
		const viaGraph = walk(node["@graph"], path, 0);
		if (viaGraph !== undefined) return viaGraph;
	}
	return walk(node[path[index]], path, index + 1);
}
