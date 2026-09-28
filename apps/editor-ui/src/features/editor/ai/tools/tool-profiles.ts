import type { ToolSet } from "ai";
import { buildEditorTools } from "./registry";

/**
 * GATE 6: capability-scoped tool profiles (locked plan §9).
 *
 * The agent object holds the full registry, but each provider request sends
 * only the composed union for the current plan (via `activeTools` in
 * `prepareStep`). Ordinary edits stay at 15–30 tools instead of ~161.
 *
 * `web` is intentionally `["web_search"]` even though that tool lands in
 * GATE 8: `buildToolsForProfile("web")` is empty until then, and the planner
 * carries web intent on `deep_browser` as interim (see capability-planner).
 */
export type ToolProfileId =
	| "editor_core"
	| "web"
	| "deep_browser"
	| "media"
	| "extract"
	| "caption"
	| "export";

export const TOOL_PROFILES: Record<ToolProfileId, string[]> = {
	editor_core: [
		"get_project_summary",
		"get_media_assets",
		"search_clips",
		"get_clip",
		"get_track",
		"split_clip",
		"trim_clip",
		"delete_clip",
		"move_clip",
		"duplicate_clip",
		"play",
		"pause",
		"stop",
		"set_playhead",
		"add_text",
		"apply_effect",
		"apply_transition",
		"undo",
		"redo",
	],
	web: ["web_search"],
	deep_browser: [
		"browser_open",
		"browser_navigate",
		"browser_observe",
		"browser_click",
		"browser_type",
		"browser_press",
		"browser_scroll",
		"browser_new_tab",
		"browser_switch_tab",
		"browser_close_tab",
		"browser_download",
		"browser_import",
		"browser_add_to_timeline",
		"browser_take_control",
		"browser_resume",
	],
	media: ["search_media", "preview_media", "download_and_import"],
	extract: ["research_extract"],
	caption: ["transcribe_media", "add_caption", "update_caption"],
	// NOTE vs locked plan §9: the plan names `start_export /
	// get_export_status / start_render`, which do not exist in the registry.
	// Reconciled to the real export tools (architecture unchanged — a
	// capability-scoped export profile for export/render/publish intents).
	export: ["export_video", "export_connector_package", "set_export_quality"],
};

export const ALL_PROFILE_IDS = Object.keys(TOOL_PROFILES) as ToolProfileId[];

/** Subset of the registry to the named profile. Unknown names are dropped. */
export function buildToolsForProfile(id: ToolProfileId): ToolSet {
	const all = buildEditorTools() as Record<string, unknown>;
	const wanted = new Set(TOOL_PROFILES[id]);
	return Object.fromEntries(
		Object.entries(all).filter(([name]) => wanted.has(name)),
	) as ToolSet;
}
