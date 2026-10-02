// Deterministic page classification — never an LLM (§13, §46).
//
// The agent needs to know *what kind of page it is looking at* before it can
// decide what to do: a search-results page wants scrolling and entity
// extraction; a login page wants to stop and ask the human; a video page wants
// the player. Guessing from the URL alone fails constantly, and asking a model
// would cost a round-trip per page and introduce nondeterminism into the one
// layer that must be reproducible.
//
// So this is a **rule cascade**, cheapest and most reliable first:
//   1. URL host + path patterns        (deterministic, no page access)
//   2. AX landmark composition         (`search` landmark + `listitem` runs)
//   3. DOM meta                        (`og:type`)
//   4. title heuristics
//
// Every result carries a confidence, and a page that matches nothing returns
// `UNKNOWN` with `"low"` rather than a guess. §55 is satisfied by construction:
// the classifier is allowed to say "I don't know".

import { PAGE_TYPES } from "./page-types.mjs";

export { PAGE_TYPES };

/** Host/path rules. Ordered: the first match wins, so put specific before general. */
const URL_RULES = [
  { pattern: /\/(login|signin|sign-in|auth|account\/signin)(?:[/?#]|$)/i, type: "LOGIN", confidence: "high" },
  { pattern: /\/(register|signup|sign-up|join|create-account)(?:[/?#]|$)/i, type: "SIGNUP", confidence: "high" },
  { pattern: /\/(checkout|cart|basket|payment|order\/summary)(?:[/?#]|$)/i, type: "CHECKOUT", confidence: "high" },
  { pattern: /\/watch(?:[/?#]|$)/i, type: "VIDEO_PLAYER", confidence: "high" },
  { pattern: /\/gallery|\/photos|\/images(?:[/?#]|$)/i, type: "IMAGE_GALLERY", confidence: "medium" },
  { pattern: /\/forum|\/community|\/discussions?(?:[/?#]|$)/i, type: "FORUM", confidence: "medium" },
  { pattern: /\/profile|\/user\/|\/@\w+/i, type: "PROFILE", confidence: "medium" },
  { pattern: /\/product|\/item|\/p\/\d+/i, type: "PRODUCT", confidence: "medium" },
  { pattern: /\/album|\/music|\/artist|\/playlist/i, type: "MUSIC_LIBRARY", confidence: "medium" },
  { pattern: /\/(search|find|results)(?:[/?#]|$)/i, type: "SEARCH_RESULTS", confidence: "medium" },
  { pattern: /(?:\?|&)(q|query|s|search)=/i, type: "SEARCH_RESULTS", confidence: "medium" },
];

/** Hosts where a `/video`-ish path reliably means a single media item. */
const MEDIA_DETAIL_HOSTS = /(?:youtube\.com|youtu\.be|vimeo\.com|dailymotion\.com|pexels\.com\/video|pixabay\.com\/videos)/i;

/** Hosts whose root or `/videos` is a browsable library rather than one item. */
const MEDIA_LIBRARY_HOSTS = /(?:pexels\.com|pixabay\.com|unsplash\.com|vimeo\.com\/channels|shutterstock\.com\/search)/i;

/** `og:type` values that identify a page outright. */
const OG_TYPE_RULES = [
  { value: /^video\./i, type: "VIDEO_PLAYER" },
  { value: /^music\./i, type: "MUSIC_LIBRARY" },
  { value: /^article/i, type: "ARTICLE" },
  { value: /^product/i, type: "PRODUCT" },
  { value: /^profile/i, type: "PROFILE" },
  { value: /^book/i, type: "DOCUMENT" },
];

/** Title prefixes that are strong signals. */
const TITLE_RULES = [
  { pattern: /^\s*sign[\s-]?in\b/i, type: "LOGIN" },
  { pattern: /^\s*(create|sign)\s+(an?\s+)?account|^\s*register\b/i, type: "SIGNUP" },
  { pattern: /\b(search|results)\b/i, type: "SEARCH_RESULTS" },
  { pattern: /\b(checkout|shopping cart|your order)\b/i, type: "CHECKOUT" },
];

/**
 * @typedef {object} ClassifyResult
 * @property {string} type one of PAGE_TYPES
 * @property {"high" | "medium" | "low"} confidence
 * @property {string[]} signals the rules that fired, for auditability
 */

/**
 * Classify a page from the three sources available.
 *
 * @param {{axTree?: any[], dom?: any, url?: string, title?: string, entities?: any[]}} input
 * @returns {ClassifyResult}
 */
export function classifyPage({ axTree, dom, url, title, entities } = {}) {
  /** @type {string[]} */
  const signals = [];

  // --- 1. URL ---------------------------------------------------------
  const href = String(url ?? "");
  if (href) {
    if (MEDIA_DETAIL_HOSTS.test(href) && /\/watch|\/video|\/videos?\/\d/i.test(href)) {
      return { type: "MEDIA_DETAIL", confidence: "high", signals: ["url:media-detail-host"] };
    }
    if (MEDIA_LIBRARY_HOSTS.test(href)) {
      signals.push("url:media-library-host");
    }
    // A known search engine carrying a query string is a results page with high
    // confidence. This is checked BEFORE the path rules because every engine puts
    // "search" in its path, which would otherwise match the generic rule and cap
    // the confidence at "medium" for the one case we are most sure about.
    if (/(?:google|bing|duckduckgo|youtube|pexels|pixabay)\./i.test(href) && /[?&](q|search|query)=/i.test(href)) {
      return { type: "SEARCH_RESULTS", confidence: "high", signals: [...signals, "url:engine-with-query"] };
    }
    for (const rule of URL_RULES) {
      if (rule.pattern.test(href)) {
        return { type: rule.type, confidence: /** @type {any} */ (rule.confidence), signals: [...signals, `url:${rule.type}`] };
      }
    }
  }

  // --- 2. AX landmarks ------------------------------------------------
  const roles = collectRoles(axTree ?? []);
  const landmarkSearch = roles.search > 0 || roles.form > 0;
  const listItems = roles.listitem ?? 0;
  if (landmarkSearch && listItems >= 3) {
    return { type: "SEARCH_RESULTS", confidence: "high", signals: [...signals, "ax:search-landmark+listitems"] };
  }
  if (roles.heading > 0 && roles.paragraph >= 3) {
    signals.push("ax:article-shape");
  }
  if (listItems >= 5) {
    // A long list with no search landmark is usually a library or gallery.
    signals.push(`ax:list-of-${listItems}`);
  }

  // --- 3. DOM meta ---------------------------------------------------
  const ogType = readMeta(dom, ["og:type", "twitter:type"]);
  if (ogType) {
    for (const rule of OG_TYPE_RULES) {
      if (rule.value.test(ogType)) {
        return { type: rule.type, confidence: "high", signals: [...signals, `og:type=${ogType}`] };
      }
    }
  }

  // --- 4. title ------------------------------------------------------
  const pageTitle = String(title ?? "");
  for (const rule of TITLE_RULES) {
    if (rule.pattern.test(pageTitle)) {
      return { type: rule.type, confidence: "medium", signals: [...signals, `title:${rule.type}`] };
    }
  }

  // --- fallbacks, weakest first ---------------------------------------
  if (roles.video > 0) {
    return { type: "VIDEO_PLAYER", confidence: "medium", signals: [...signals, "ax:video-role"] };
  }
  if (entities && entities.length >= 3) {
    return { type: "MEDIA_LIBRARY", confidence: "low", signals: [...signals, `entities:${entities.length}`] };
  }
  if (listItems >= 5) {
    return { type: "FORUM", confidence: "low", signals: [...signals, `ax:list-of-${listItems}`] };
  }
  if (roles.heading > 0 && roles.paragraph >= 3) {
    return { type: "ARTICLE", confidence: "low", signals: [...signals, "ax:article-shape"] };
  }

  // Nothing matched. Saying so is the correct answer; a guess here is how the
  // agent ends up clicking the wrong thing on an unfamiliar page.
  return { type: "UNKNOWN", confidence: "low", signals: [...signals, "no-rule-matched"] };
}

/**
 * Confidence for a result, exposed separately so the caller can re-derive it
 * after adding signals.
 *
 * @param {ClassifyResult | undefined} result
 * @returns {"high" | "medium" | "low"}
 */
export function confidenceFor(result) {
  if (!result) return "low";
  if (result.type === "UNKNOWN") return "low";
  return result.confidence;
}

/**
 * @param {any[]} axTree
 * @returns {Record<string, number>}
 */
function collectRoles(axTree) {
  /** @type {Record<string, number>} */
  const counts = {};
  for (const node of axTree ?? []) {
    const role = String(node?.role ?? "").toLowerCase();
    if (!role) continue;
    counts[role] = (counts[role] ?? 0) + 1;
  }
  return counts;
}

/**
 * @param {any} dom
 * @param {string[]} names
 * @returns {string | null}
 */
function readMeta(dom, names) {
  for (const name of names) {
    const value = dom?.meta?.[name];
    if (value) return String(value);
  }
  return null;
}
