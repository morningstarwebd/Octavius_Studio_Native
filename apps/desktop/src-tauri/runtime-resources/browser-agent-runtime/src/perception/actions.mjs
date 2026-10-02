// `perception/actions.mjs` - intent filtering (C22, §43-45).
//
// The token problem this exists to solve. A search-results page can hold 200
// interactive elements, and a flat list of all 200 teaches the model nothing it
// can act on: the eight that matter (the search field, the submit button, the
// result links, the filters) are buried in 192 it will never touch. §25 makes L2
// richer than the old flat 160-element list, and this is what makes it cheaper.
//
// So elements are discovered into GROUPS, and the requested intent selects which
// groups are sent. A search intent gets the field, the submit control, the
// filters and the results region. A media-research intent gets the media cards.
// Navigation gets landmarks and links.
//
// Two rules keep this honest rather than convenient:
//
//   1. The groups are computed from the page's actual structure, never from the
//      intent. An element that belongs to no group is still emitted in an
//      `other` group, so filtering can never *hide* a control the model needed -
//      it only reorders attention. A filter that silently dropped the one button
//      that mattered would be worse than sending everything.
//   2. `capPerGroup` is applied AFTER grouping and is reported. Truncation that
//      is not reported is how a model concludes a page has four filters.

/**
 * @typedef {object} Element
 * @property {string} ref
 * @property {string} role
 * @property {string | null} [name]
 * @property {string[]} [actions]
 * @property {boolean} [visible]
 * @property {boolean} [enabled]
 * @property {{x: number, y: number, width: number, height: number} | null} [bounds]
 * @property {string} [credential]
 * @property {number} [ordinal] the entity ordinal this element belongs to
 * @property {string} [parentId]
 * @property {string[]} [childRoles]
 */

/** @typedef {Element[]} ActionGroup */

/**
 * @typedef {object} DiscoveredActions
 * @property {Record<string, ActionGroup>} groups
 * @property {{total: number, grouped: number, ungrouped: number, byGroup: Record<string, number>}} stats
 */

/** The closed group set. Named for what the model is doing, not for HTML tags. */
export const ACTION_GROUPS = Object.freeze([
  "search", // the query field and its submit control
  "filters", // sort, refinement, facet controls
  "results", // the things that came back
  "media", // playable or downloadable items
  "forms", // text inputs, selects, checkboxes
  "navigation", // landmarks, links, menus, breadcrumbs
  "actions", // primary buttons: submit, continue, buy, send
  "other", // everything else - see rule 1 above
]);

/** Which groups each intent is allowed to see. */
const INTENT_GROUPS = /** @type {Record<string, readonly string[]>} */ ({
  generic: ["actions", "forms", "navigation", "other", "results"],
  search: ["search", "filters", "results", "navigation"],
  media_research: ["media", "filters", "navigation", "other"],
  auth: ["forms", "actions", "navigation"],
  navigation: ["navigation", "actions", "other"],
});

/** §5.4: how many elements one group may contribute. */
export const DEFAULT_GROUP_CAP = 24;

/** Roles that are page furniture rather than something to act on. */
const LANDMARK_ROLES = new Set([
  "navigation", "banner", "contentinfo", "complementary", "main", "search", "form", "region", "article",
]);

/** Names that identify a search field, whatever it is tagged. */
const SEARCH_NAME = /^(search|find|query|keyword|look ?up)\b/i;

/** Names that identify a submit control. */
const SUBMIT_NAME = /^(search|go|find|submit|apply|show results)\b/i;

/** Names that identify a filter or sort control. */
const FILTER_NAME = /\b(filter|sort|refine|facet|order by|price|date|brand|size|colour|color|category|all)\b/i;

/**
 * Names that identify a media control.
 *
 * Checked BEFORE the filter vocabulary, because "Download full size" contains
 * "size" and "Play in full size" contains both. A media control mistaken for a
 * filter disappears from a media-research intent, which is the intent that needed
 * it.
 */
const MEDIA_NAME = /\b(download|watch|play|preview|stream|trailer|clip|full ?size|audio ?track)\b/i;

/** Roles that are results. */
const RESULT_ROLES = new Set(["listitem", "article", "row", "gridcell", "option", "menuitem"]);

/** Roles that are media. */
const MEDIA_ROLES = new Set(["video", "audio", "image", "img", "figure"]);

/** Roles that are form controls. */
const FORM_ROLES = new Set([
  "textbox", "searchbox", "combobox", "listbox", "checkbox", "radio", "slider", "spinbutton", "switch",
]);

/**
 * Which group does this element belong to?
 *
 * Order matters and is deliberate, because several of these patterns overlap and
 * the more specific one has to win:
 *
 *   - "Download full size" contains "size", so a naive filter check would claim
 *     it. Media is checked first, and "Filter by size" still reaches the filter
 *     branch because it does not match the media vocabulary.
 *   - a search field is also a textbox, and putting it in `forms` would bury it
 *     under the intent that needs it most.
 *   - a control inside a result entity is a result whatever its own name says, so
 *     a "Download" button on a card does not become a media control.
 *
 * @param {Element} element
 * @returns {string}
 */
export function groupOf(element) {
  const role = String(element?.role ?? "");
  const name = String(element?.name ?? "");
  const actions = element?.actions ?? [];

  if (SEARCH_NAME.test(name) || role === "searchbox") return "search";

  // An element inside a detected result entity is a result, whatever its role —
  // a "Download" button on a result card is a result control, not a primary action.
  if (Number.isFinite(element?.ordinal)) return "results";

  if (MEDIA_ROLES.has(role)) return "media";
  if (MEDIA_NAME.test(name) && actions.includes("click")) return "media";

  if (SUBMIT_NAME.test(name) && actions.includes("click")) return "actions";
  if (FILTER_NAME.test(name) && actions.includes("click")) return "filters";

  if (RESULT_ROLES.has(role)) return "results";

  if (FORM_ROLES.has(role)) return "forms";
  if (actions.includes("type") || actions.includes("select") || actions.includes("check")) return "forms";

  if (LANDMARK_ROLES.has(role)) return "navigation";
  if (role === "link" || role === "menuitem") return "navigation";

  if (role === "button") return "actions";
  return "other";
}

/**
 * Group a page's elements.
 *
 * @param {Element[]} elements
 * @returns {DiscoveredActions}
 */
export function discoverActions(elements) {
  /** @type {Record<string, ActionGroup>} */
  const groups = {};
  for (const name of ACTION_GROUPS) groups[name] = [];

  /** @type {Record<string, number>} */
  const byGroup = {};
  let grouped = 0;

  for (const element of elements ?? []) {
    // An element with no ref cannot be acted on, so grouping it would inflate
    // every count and mislead the cap arithmetic.
    if (!element?.ref) continue;
    if (element.visible === false) continue;
    const name = groupOf(element);
    groups[name].push(element);
    byGroup[name] = (byGroup[name] ?? 0) + 1;
    grouped += 1;
  }

  const total = (elements ?? []).filter((e) => e?.ref).length;
  return {
    groups,
    stats: {
      total,
      grouped,
      // Rule 1: `other` is where everything unrecognised lands, so nothing is
      // ever hidden by not being understood. This number is the honesty check.
      ungrouped: groups.other.length,
      byGroup,
    },
  };
}

/**
 * Keep only the groups an intent is allowed to see.
 *
 * @param {DiscoveredActions | Record<string, ActionGroup>} discovered
 * @param {string} [intent]
 * @returns {Record<string, ActionGroup>}
 */
export function filterByIntent(discovered, intent) {
  const groups = /** @type {Record<string, ActionGroup>} */ (
    "groups" in (discovered ?? {}) ? (/** @type {any} */ (discovered).groups) : discovered
  );
  // An unknown intent gets everything rather than nothing: a wrong intent string
  // must not produce an empty page, which the model would read as "there is
  // nothing here".
  const allowed = INTENT_GROUPS[String(intent ?? "generic")] ?? ACTION_GROUPS;
  /** @type {Record<string, ActionGroup>} */
  const out = {};
  for (const name of ACTION_GROUPS) {
    if (allowed.includes(name) && groups?.[name]?.length) out[name] = groups[name];
  }
  return out;
}

/**
 * Cap each group, and report what was dropped.
 *
 * @param {Record<string, ActionGroup>} groups
 * @param {number} [cap]
 * @returns {{groups: Record<string, ActionGroup>, dropped: Record<string, number>, truncated: boolean}}
 */
export function capPerGroup(groups, cap = DEFAULT_GROUP_CAP) {
  /** @type {Record<string, ActionGroup>} */
  const out = {};
  /** @type {Record<string, number>} */
  const dropped = {};
  for (const [name, elements] of Object.entries(groups ?? {})) {
    if (elements.length <= cap) {
      out[name] = elements;
      continue;
    }
    out[name] = elements.slice(0, cap);
    dropped[name] = elements.length - cap;
  }
  return { groups: out, dropped, truncated: Object.keys(dropped).length > 0 };
}

/**
 * The one call the orchestrator makes: discover, filter, cap.
 *
 * @param {Element[]} elements
 * @param {{intent?: string, cap?: number}} [options]
 * @returns {{groups: Record<string, ActionGroup>, dropped: Record<string, number>, truncated: boolean, stats: DiscoveredActions["stats"]}}
 */
export function selectForIntent(elements, options = {}) {
  const discovered = discoverActions(elements);
  const filtered = filterByIntent(discovered, options.intent);
  const capped = capPerGroup(filtered, options.cap ?? DEFAULT_GROUP_CAP);
  return { ...capped, stats: discovered.stats };
}

/**
 * A compact, bounded description of what is on the page, for the model.
 *
 * Counts and names, never a re-dump. §26: a model handed 200 element ids learns
 * nothing; a model told "8 results, 3 filters, 1 search field" learns exactly what
 * it needs to decide the next action.
 *
 * @param {Record<string, ActionGroup>} groups
 * @param {{limit?: number}} [options]
 * @returns {string}
 */
export function summarizeActions(groups, options = {}) {
  const limit = options.limit ?? 5;
  /** @type {string[]} */
  const parts = [];
  for (const name of ACTION_GROUPS) {
    const elements = groups?.[name];
    if (!elements?.length) continue;
    const names = elements
      .slice(0, limit)
      .map((e) => `"${String(e.name ?? e.role).slice(0, 40)}"`)
      .join(", ");
    const more = elements.length > limit ? `, +${elements.length - limit} more` : "";
    parts.push(`${elements.length} ${name} (${names}${more})`);
  }
  return parts.length ? parts.join("; ") : "no actionable elements were found";
}
