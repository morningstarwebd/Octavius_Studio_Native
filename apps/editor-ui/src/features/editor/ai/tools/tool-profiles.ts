import type { ToolSet } from "ai";
import { buildEditorTools } from "./registry";
import {
	type CapabilityFamily,
	TOOL_CATALOG,
	familyMembers,
} from "./tool-catalog";

/**
 * GATE 6: capability-scoped tool profiles (locked plan §9).
 *
 * PROFILES ARE GENERATED — this file no longer hand-maintains tool lists.
 * `PROFILE_FAMILIES` maps a profile to the capability families it grants, and
 * `tool-catalog.ts` owns the family of every registry tool. That is what makes
 * the audited "162 registry / 45 reachable / 117 stripped" condition
 * structurally impossible: adding a tool to the registry puts it in a family,
 * and every family belongs to a profile.
 *
 * `web` is `["web_search"]`; the tool now exists in the registry, so the
 * interim deep_browser carrier (capability-planner `withCarrier`) retires on
 * its own.
 */

export type ToolProfileId =
	/** Always-on base: inspect, navigate, select, clip ops, tracks, markers, text, effects. */
	| "editor_core"
	| "web"
	| "deep_browser"
	| "media"
	| "extract"
	| "caption"
	| "export"
	| "keyframe"
	| "color"
	| "mask"
	| "audio"
	| "media_library"
	| "vision"
	| "sequence"
	| "motion"
	| "render"
	| "help";

/**
 * Profile → capability families. The ONLY place a profile's membership is
 * decided.
 *
 * Browser-flagged tools are dropped from every profile except
 * `deep_browser`/`extract`, so a plain edit request never receives a browser
 * tool it cannot meaningfully call.
 */
export const PROFILE_FAMILIES: Record<ToolProfileId, CapabilityFamily[]> = {
	editor_core: [
		"project_read",
		"transport",
		"view",
		"selection",
		"clip_edit",
		"timeline_edit",
		"effect",
		"transition",
		"marker",
		"track_edit",
		"text",
	],
	web: ["web_search"],
	deep_browser: ["browser"],
	media: ["media_search"],
	extract: ["extraction"],
	caption: ["captions", "transcription"],
	export: ["export"],
	keyframe: ["keyframe"],
	color: ["color"],
	mask: ["mask"],
	audio: ["audio"],
	media_library: ["media_library"],
	vision: ["visual_inspection", "project_validate"],
	sequence: ["sequence"],
	motion: ["motion"],
	render: ["render"],
	help: ["skills", "help", "agent_meta"],
};

/** Profiles allowed to hold browser-backed tools. */
const BROWSER_PROFILES: ReadonlySet<ToolProfileId> = new Set([
	"deep_browser",
	"extract",
]);

function membersOf(id: ToolProfileId): string[] {
	const wanted = new Set<string>();
	for (const family of PROFILE_FAMILIES[id]) {
		for (const name of familyMembers(family)) wanted.add(name);
	}
	const allowBrowser = BROWSER_PROFILES.has(id);
	const out: string[] = [];
	for (const name of wanted) {
		if (!allowBrowser && TOOL_CATALOG[name]?.browserRelated) continue;
		out.push(name);
	}
	return out;
}

/**
 * Profile → tool names, generated from the canonical catalog.
 * Built once: the catalog is immutable for the process lifetime.
 */
export const TOOL_PROFILES: Record<ToolProfileId, string[]> = Object.freeze(
	Object.fromEntries(
		(Object.keys(PROFILE_FAMILIES) as ToolProfileId[]).map((id) => [
			id,
			Object.freeze(membersOf(id)),
		]),
	) as Record<ToolProfileId, string[]>,
) as Record<ToolProfileId, string[]>;

export const ALL_PROFILE_IDS = Object.keys(TOOL_PROFILES) as ToolProfileId[];

/** Subset of the registry to the named profile. Unknown names are dropped. */
export function buildToolsForProfile(id: ToolProfileId): ToolSet {
	const all = buildEditorTools() as Record<string, unknown>;
	const wanted = new Set(TOOL_PROFILES[id]);
	return Object.fromEntries(
		Object.entries(all).filter(([name]) => wanted.has(name)),
	) as ToolSet;
}
