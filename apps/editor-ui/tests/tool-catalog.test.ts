/**
 * Canonical tool catalog invariants.
 * Run with: node --import tsx --test tests/tool-catalog.test.ts
 *
 * Locks the architectural rule this audit produced:
 *   ONE canonical registry → tool exists → capability metadata → profile
 *   generation → prompt generation. The LLM must never be told about a tool
 *   the runtime cannot grant, and every grantable tool must be described.
 */
import assert from "node:assert/strict";
import { test } from "node:test";
import { CAPABILITY_BY_ID } from "../src/features/editor/ai/capability-map";
import {
	SYSTEM_PROMPT,
	buildEditorTools,
} from "../src/features/editor/ai/tools/registry";
import {
	ALL_FAMILIES,
	CATALOG_EXCLUDED,
	TOOL_CATALOG,
	catalogEntries,
	familyMembers,
	toolFamilies,
} from "../src/features/editor/ai/tools/tool-catalog";
import { TOOL_PROFILES } from "../src/features/editor/ai/tools/tool-profiles";

const registry = buildEditorTools() as Record<string, unknown>;
const registryNames = Object.keys(registry);

test("CATALOG-COVERAGE: every registry tool has catalog metadata", () => {
	const uncovered = registryNames.filter(
		(name) => !TOOL_CATALOG[name] && !(name in CATALOG_EXCLUDED),
	);
	assert.deepEqual(
		uncovered,
		[],
		`tools with no catalog entry: ${uncovered.join(", ")}`,
	);
});

test("CATALOG-FAMILY: every cataloged tool belongs to >=1 family", () => {
	const empty = catalogEntries()
		.filter((e) => e.families.length === 0)
		.map((e) => e.name);
	assert.deepEqual(empty, [], `tools with no family: ${empty.join(", ")}`);
});

test("CATALOG-EXCLUDED: exclusion reasons are stated and map-only", () => {
	for (const [name, reason] of Object.entries(CATALOG_EXCLUDED)) {
		assert.ok(reason.length > 10, `${name} needs a real exclusion reason`);
		assert.equal(name in registry, false, `${name} must not be a tool`);
		assert.equal(CAPABILITY_BY_ID[name]?.status, "ui-only");
		assert.equal(TOOL_CATALOG[name], undefined);
	}
});

test("CATALOG-FAMILIES: every declared family has at least one member", () => {
	const orphans = ALL_FAMILIES.filter(
		(f) => familyMembers(f).length === 0,
	) as string[];
	assert.deepEqual(
		orphans,
		[],
		`families with no tools: ${orphans.join(", ")}`,
	);
});

test("CATALOG-FLAGS: flags agree with the capability map", () => {
	for (const entry of catalogEntries()) {
		const cap = CAPABILITY_BY_ID[entry.name];
		assert.ok(cap, `${entry.name} missing from capability map`);
		assert.equal(entry.approval, cap.approval, `${entry.name} approval drift`);
		assert.equal(entry.nl, cap.nl, `${entry.name} nl drift`);
		assert.equal(entry.status, cap.status, `${entry.name} status drift`);
		if (entry.readOnly) {
			assert.equal(
				cap.destructive,
				false,
				`${entry.name} cannot be read-only and destructive`,
			);
			assert.equal(
				entry.mutatesEditor,
				false,
				`${entry.name} read-only must not mutate the editor`,
			);
		}
		if (entry.families.includes("browser")) {
			assert.equal(
				entry.browserRelated,
				true,
				`${entry.name} is in family browser`,
			);
		}
	}
});

test("CATALOG-PROMPT: every tool the prompt advertises is cataloged", () => {
	// Extract every registry-shaped identifier that appears in SYSTEM_PROMPT.
	const words = new Set(SYSTEM_PROMPT.match(/\b[a-z][a-z0-9_]{2,}\b/g) ?? []);
	const advertised = [...words].filter((w) => w in registry);
	assert.ok(
		advertised.length > 60,
		`expected the prompt to advertise many tools, saw ${advertised.length}`,
	);
	const missing = advertised.filter(
		(name) => !TOOL_CATALOG[name] && !(name in CATALOG_EXCLUDED),
	);
	assert.deepEqual(
		missing,
		[],
		`prompt advertises uncataloged tools: ${missing.join(", ")}`,
	);
});

test("CATALOG-HEADLINE: the audited headline tools are cataloged", () => {
	// The four tools the SYSTEM_PROMPT names explicitly while the old
	// profiles silently stripped them.
	for (const name of [
		"add_to_timeline",
		"import_media",
		"update_clip_properties",
		"browser_authorize_action",
		"inspect_frame",
		"ripple_delete",
		"set_keyframe",
		"apply_color_grading",
	]) {
		const families = toolFamilies(name);
		assert.ok(
			families.length > 0,
			`${name} must have a capability family (got ${JSON.stringify(families)})`,
		);
		assert.ok(name in registry, `${name} must exist in the registry`);
	}
});

test("GATE7: web_search exists in the registry and is granted by `web`", () => {
	// G7: the web profile is no longer empty, so the interim deep_browser
	// carrier in capability-planner.self-retires and the agent can search
	// natively instead of driving a search engine by hand.
	assert.ok("web_search" in registry, "web_search must be in the registry");
	assert.ok(
		TOOL_PROFILES.web.includes("web_search"),
		"`web` profile must grant web_search",
	);
});

test("GATE8: browser_authorize_action is grantable via deep_browser", () => {
	// G8: SYSTEM_PROMPT tells the model to call browser_authorize_action
	// before sensitive clicks — that tool must be reachable whenever the
	// browser chain is.
	assert.ok(
		TOOL_PROFILES.deep_browser.includes("browser_authorize_action"),
		"`deep_browser` must grant browser_authorize_action",
	);
	assert.ok(
		TOOL_PROFILES.deep_browser.includes("browser_download"),
		"`deep_browser` must grant browser_download",
	);
	// And it must NOT leak into a plain edit profile (browser-flagged).
	for (const id of ["editor_core", "color", "audio", "export"] as const) {
		assert.ok(
			!TOOL_PROFILES[id].includes("browser_authorize_action"),
			`browser tool leaked into ${id}`,
		);
	}
});
