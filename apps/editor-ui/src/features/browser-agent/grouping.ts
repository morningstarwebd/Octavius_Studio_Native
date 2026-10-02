// Action grouping, editor side (C34).
//
// ## Why this is a copy and not an import
//
// `services/browser-agent-runtime/src/perception/actions.mjs` is the
// implementation. It cannot be imported here: it lives outside this package's
// rootDir, and pulling worker source into the editor bundle would ship the
// worker's CDP-facing code to a UI.
//
// So the rules are mirrored. **A mirrored security-adjacent list is only safe if
// something proves the two agree**, and that is what
// `tests/browser-window-perception.test.ts` does: it reads both sources and
// asserts the group set and every pattern are identical. The same pattern already
// guards the keyboard allowlist (`actions-act-chords.test.ts`) and the level
// ceiling (`budget-contract.test.ts`).
//
// The property that actually matters is narrower than "they are the same code":
// **the human and the agent must be looking at the same structure.** If the panel
// sorted results into one set of groups and the agent saw another, the user's
// mental model of what the agent is about to click would be wrong - which is
// worse than a flat list.

import type { PageElement } from "./types";

export const ACTION_GROUPS = [
	"search",
	"actions",
	"filters",
	"results",
	"forms",
	"media",
	"navigation",
	"other",
] as const;

export type ActionGroup = (typeof ACTION_GROUPS)[number];

/** The order the panel renders them in: what a person is most likely doing first. */
export const GROUP_ORDER: readonly ActionGroup[] = [
	"search",
	"actions",
	"filters",
	"results",
	"forms",
	"media",
	"navigation",
	"other",
];

const SEARCH_NAME = /^(search|find|query|keyword|look ?up)\b/i;
const SUBMIT_NAME = /^(search|go|find|submit|apply|show results)\b/i;
const FILTER_NAME =
	/\b(filter|sort|refine|facet|order by|price|date|brand|size|colour|color|category|all)\b/i;
const MEDIA_NAME =
	/\b(download|watch|play|preview|stream|trailer|clip|full ?size|audio ?track)\b/i;

const RESULT_ROLES = new Set([
	"listitem",
	"article",
	"row",
	"gridcell",
	"option",
	"menuitem",
]);
const MEDIA_ROLES = new Set(["video", "audio", "image", "img", "figure"]);
const FORM_ROLES = new Set([
	"textbox",
	"searchbox",
	"combobox",
	"listbox",
	"checkbox",
	"radio",
	"slider",
	"spinbutton",
	"switch",
]);
const LANDMARK_ROLES = new Set([
	"navigation",
	"banner",
	"contentinfo",
	"complementary",
	"main",
	"search",
	"form",
	"region",
	"article",
]);

/**
 * Which group an element belongs to.
 *
 * The order is load-bearing: "Download full size" contains "size", so the filter
 * vocabulary would claim it if it ran first, and a media control that lands in
 * `filters` disappears from a media-research intent - which is the intent that
 * needed it.
 */
export function groupOf(element: PageElement): ActionGroup {
	const role = String(element.role ?? "");
	const name = String(element.name ?? "");
	const actions = element.actions ?? [];

	if (SEARCH_NAME.test(name) || role === "searchbox") return "search";
	if (Number.isFinite(element.ordinal)) return "results";
	if (MEDIA_ROLES.has(role)) return "media";
	if (MEDIA_NAME.test(name) && actions.includes("click")) return "media";
	if (SUBMIT_NAME.test(name) && actions.includes("click")) return "actions";
	if (FILTER_NAME.test(name) && actions.includes("click")) return "filters";
	if (RESULT_ROLES.has(role)) return "results";
	if (FORM_ROLES.has(role)) return "forms";
	if (
		actions.includes("type") ||
		actions.includes("select") ||
		actions.includes("check")
	) {
		return "forms";
	}
	if (LANDMARK_ROLES.has(role)) return "navigation";
	if (role === "link" || role === "menuitem") return "navigation";
	if (role === "button") return "actions";
	return "other";
}

export interface GroupedElements {
	groups: Record<ActionGroup, PageElement[]>;
	/** Per-group counts of what the cap withheld. */
	dropped: Record<string, number>;
	truncated: boolean;
	total: number;
}

/**
 * Group a model element list.
 *
 * Elements with no ref, or that are not visible, are excluded: a hidden element
 * cannot be clicked, so counting it would inflate every number and make the cap
 * arithmetic lie.
 */
export function groupElements(
	elements: PageElement[],
	cap = 40,
): GroupedElements {
	const groups = Object.fromEntries(
		ACTION_GROUPS.map((name) => [name, [] as PageElement[]]),
	) as Record<ActionGroup, PageElement[]>;
	const dropped: Record<string, number> = {};
	let total = 0;

	for (const element of elements ?? []) {
		if (!element?.ref) continue;
		if (element.visible === false) continue;
		total += 1;
		const name = groupOf(element);
		if (groups[name].length < cap) {
			groups[name].push(element);
		} else {
			dropped[name] = (dropped[name] ?? 0) + 1;
		}
	}

	return {
		groups,
		dropped,
		truncated: Object.keys(dropped).length > 0,
		total,
	};
}

/** Keep only the groups an intent is allowed to see. */
const INTENT_GROUPS: Record<string, readonly ActionGroup[]> = {
	generic: ["actions", "forms", "navigation", "other", "results"],
	search: ["search", "filters", "results", "navigation"],
	media_research: ["media", "filters", "navigation", "other"],
	auth: ["forms", "actions", "navigation"],
	navigation: ["navigation", "actions", "other"],
};

export function filterGroups(
	grouped: GroupedElements,
	intent: string,
): GroupedElements {
	// An unknown intent yields everything rather than nothing: a wrong intent
	// string must not produce an empty panel, which reads as "there is nothing
	// here".
	const allowed = INTENT_GROUPS[intent] ?? ACTION_GROUPS;
	const groups = Object.fromEntries(
		ACTION_GROUPS.map((name) => [
			name,
			allowed.includes(name) ? grouped.groups[name] : [],
		]),
	) as Record<ActionGroup, PageElement[]>;
	return { ...grouped, groups };
}
