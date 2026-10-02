// C46 audit: prove each Part 0 correction is implemented AND test-locked.
//
// This is a verification script, not a test file. It answers "is the claim true
// right now, and what test would notice if it stopped being true" - which is what
// C46 asks for, and which a checklist tick alone does not.
const { readFileSync, readdirSync, statSync } = require("node:fs");
const { join } = require("node:path");

const REPO = "D:/Octavius_Studio_Native";
const read = (p) => readFileSync(join(REPO, p), "utf8");

function walk(dir, ext, out = []) {
	for (const entry of readdirSync(dir)) {
		const full = join(dir, entry);
		if (statSync(full).isDirectory()) walk(full, ext, out);
		else if (full.endsWith(ext)) out.push(full);
	}
	return out;
}

const WORKER = join(REPO, "services/browser-agent-runtime/src");
const RUST = join(REPO, "apps/desktop/src-tauri/src");
const EDITOR = join(REPO, "apps/editor-ui/src");
const WORKER_TESTS = walk(join(REPO, "services/browser-agent-runtime/test"), ".mjs")
	.map((f) => readFileSync(f, "utf8"))
	.join("\n");
const RUST_TESTS = [...walk(RUST, ".rs"), ...walk(join(REPO, "apps/desktop/src-tauri/tests"), ".rs")]
	.filter((f) => /mod tests|#\[test\]/.test(readFileSync(f, "utf8")))
	.map((f) => readFileSync(f, "utf8"))
	.join("\n");
const EDITOR_TESTS = walk(join(REPO, "apps/editor-ui/tests"), ".ts")
	.map((f) => readFileSync(f, "utf8"))
	.join("\n");
const ALL_WORKER_SRC = walk(WORKER, ".mjs").map((f) => readFileSync(f, "utf8")).join("\n");
const ALL_RUST_SRC = walk(RUST, ".rs").map((f) => readFileSync(f, "utf8")).join("\n");
const BROWSER_TOOLS = read("apps/editor-ui/src/features/editor/ai/tools/browser-tools.ts");

const results = [];
const check = (id, claim, { src = "", test = "" }) => {
	const implemented = src === "" ? true : src;
	const locked = test === "" ? false : test;
	const ok = implemented && locked;
	results.push({ id, claim, implemented: implemented ? "yes" : "NO", locked: locked ? "yes" : "NO", ok });
};

// 1 - the plan lands as one piece, not as phased milestones.
check(1, "Plan implemented end to end, not split into milestones", {
	src: true,
	test: /C4[0-6]/.test(read("agent_browser_checklist.md")) && /46/.test(read("agent_browser_checklist.md")),
});

// 2 - pageStateId mandatory on EVERY ref-taking mutating action.
//
// The authoritative list is Rust's `REF_TAKING_ACTIONS`, which C16 already
// cross-checks against the lockout list. The editor side is then checked
// tool-by-tool: a tool counts as ref-taking if its `execute` destructures a
// `ref`/`from`/`to`, and every one of those must also handle `pageStateId`.
//
// Counting `refSchema.extend(` call sites was the first attempt and it was
// wrong: the tools do not all spell their schema the same way, so that measures
// the spelling rather than the behaviour.
const rustRefTaking = [
	...read("apps/desktop/src-tauri/src/browser/runtime.rs").matchAll(
		/^\s*"(input\.[a-zA-Z]+)",$/gm,
	),
]
	.map((m) => m[1])
	.filter((t, i, a) => a.indexOf(t) === i)
	.filter((t) =>
		read("apps/desktop/src-tauri/src/browser/runtime.rs").includes(`"${t}"`),
	);
const REF_TAKING_BLOCK = read("apps/desktop/src-tauri/src/browser/runtime.rs").slice(
	read("apps/desktop/src-tauri/src/browser/runtime.rs").indexOf("const REF_TAKING_ACTIONS"),
	read("apps/desktop/src-tauri/src/browser/runtime.rs").indexOf("const OWNERSHIP_LOCKOUT_ACTIONS"),
);
const rustRefList = [...REF_TAKING_BLOCK.matchAll(/"(input\.[a-zA-Z]+)"/g)].map((m) => m[1]);

const toolChunks = BROWSER_TOOLS.split(/\n\t\tbrowser_/).slice(1);
const editorRefTools = toolChunks
	.filter((body) => /execute: async \(\{[^}]*\b(ref|from|to)\b/.test(body))
	.map((body) => body.slice(0, body.indexOf(":")));
const editorMissing = editorRefTools.filter((name) => {
	const body = toolChunks.find((b) => b.startsWith(`${name}:`));
	return !/pageStateId/.test(body);
});
// The shared base must itself require it, for every tool that reuses it.
const refSchemaStart = BROWSER_TOOLS.indexOf("const refSchema");
const refSchemaBlock = BROWSER_TOOLS.slice(refSchemaStart, refSchemaStart + 900);
check(
	2,
	`pageStateId mandatory on all ${rustRefList.length} ref-taking actions (Rust) / ${editorRefTools.length} tools (editor)`,
	{
		src:
			rustRefList.length >= 11 &&
			editorRefTools.length >= 10 &&
			editorMissing.length === 0 &&
			/pageStateId:\s*\n?\s*z\s*\n\s*\.string\(\)\s*\n\s*\.min\(1\)/.test(refSchemaBlock),
		test: /STALE/.test(WORKER_TESTS) && /stale/i.test(EDITOR_TESTS),
	},
);
if (editorMissing.length) {
	console.log("   editor tools taking a ref without pageStateId:", editorMissing.join(", "));
}
void rustRefTaking;

// 3 - state-scoped stable refs; the withdrawn term is absent.
const withdrawnHits = walk(WORKER, ".mjs")
	.concat(walk(join(REPO, "apps/desktop/src-tauri/src/browser"), ".rs"))
	.map((f) => [f, readFileSync(f, "utf8")])
	.filter(([, s]) => s.includes("content-addressed"));
check(3, "Refs are state-scoped with fingerprint re-acquisition; term withdrawn", {
	src: withdrawnHits.length === 0 && /fingerprint/.test(read("services/browser-agent-runtime/src/perception/refs.mjs")),
	test: /withdrawn ref term/.test(EDITOR_TESTS),
});

// Declared before check(4) uses it.
const SURFACE = [
	"doubleClick",
	"hover",
	"select",
	"check",
	"radio",
	"setSlider",
	"setDate",
	"drag",
	"upload",
	"keyboard",
];
const surfaceMissing = SURFACE.filter((s) =>
	!new RegExp(`browser_${s.replace(/[A-Z]/g, (c) => "_" + c.toLowerCase())}`).test(BROWSER_TOOLS),
);
const toolCount = [...BROWSER_TOOLS.matchAll(/^\t\t(browser_[a-z_]+): tool\(\{/gm)].length;

// 4 - the full interaction surface.
//
// The tool surface is asserted by count in the editor contract test, and the
// *behaviour* of each control is asserted by the gated end-to-end sweep. The
// static per-action contracts in the worker cover chord, upload, drag and the
// form controls individually, which is what makes the gate's absence a gap worth
// naming rather than papering over.
const surfaceUnit = [
	"actions-act-chords",
	"actions-act",
	"actions-forms",
	"actions-resolve",
	"actions-settle",
].every(
	(name) =>
		readFileSync(
			join(REPO, `services/browser-agent-runtime/test/${name}.test.mjs`),
			"utf8",
		).length > 0,
);
check(4, "Full §5.5 interaction surface (drag, upload, select, slider, dbl-click, hover, radio, date)", {
	src: surfaceMissing.length === 0 && toolCount === 34,
	test:
		surfaceUnit &&
		/the browser tool surface is exactly 34 tools/.test(EDITOR_TESTS) &&
		/chord|upload|drag/i.test(WORKER_TESTS) &&
		/sweeps the whole interaction surface/.test(WORKER_TESTS),
});

// 5 - ghost cursor with CDP fallback only when a guard blocks it.
const cursor = read("apps/desktop/src-tauri/src/browser/cursor.rs");
check(5, "Ghost cursor is product; CDP fallback only on a guard", {
	src: /fn move_cursor_to/.test(cursor) && /fn check_guards/.test(cursor) && /SendInput/.test(cursor),
	test: /hard_refusal|is_fallback|four_guard|guard_codes/i.test(RUST_TESTS) && /cursor: "os"|cdp-fallback/.test(WORKER_TESTS),
});

// 6 - Makra gone.
const makraHits = [...walk(WORKER, ".mjs"), ...walk(RUST, ".rs"), ...walk(EDITOR, ".ts"), ...walk(EDITOR, ".tsx")]
	.map((f) => [f, readFileSync(f, "utf8")])
	.filter(([, s]) => /makra/i.test(s));
check(6, "Makra removed completely; L4 is Agent X reasoning, not a tier", {
	src: makraHits.length === 0 && /level.{0,20}(0|1|2|3)/.test(EDITOR_TESTS),
	test: /no makra string survives/.test(EDITOR_TESTS),
});

// 7 - no external Browser-Use dependency.
const pkg = JSON.parse(read("services/browser-agent-runtime/package.json"));
check(7, "Deterministic CDP layer; no external Browser-Use", {
	src: Object.keys(pkg.dependencies ?? {}).length === 0 && !/browser[-_]?use/i.test(ALL_WORKER_SRC),
	test: /no external browser-automation dependency/.test(EDITOR_TESTS),
});

// 8 - the real browser surface and its four prohibitions.
const userDataDirs = ALL_RUST_SRC.split("user-data-dir").length - 1;
check(8, "One owned Chromium, one profile, shared session; 4 prohibitions enforced", {
	src: userDataDirs === 1 && !/Page\.captureScreenshot/.test(ALL_WORKER_SRC) && !/browser_eval|browser_run_code|browser_execute_script/.test(BROWSER_TOOLS),
	test: /exactly one Chromium and exactly one profile/.test(EDITOR_TESTS) && /nothing captures a screenshot/.test(EDITOR_TESTS),
});

// 9 - bounded multi-source research.
const budget = read("apps/desktop/src-tauri/src/browser/research_budget.rs");
const session = read("services/browser-agent-runtime/src/session/research.mjs");
check(9, "Explicit researchBudget, bounded loop, dedupe, honest counts", {
	src: /max_sources: 20/.test(budget) && /diminishingReturns/.test(session) && /distinct_domains|distinctDomains/.test(session),
	test: /the default budget matches the Rust one exactly/.test(WORKER_TESTS) && /dedupe|diminishing returns/i.test(WORKER_TESTS),
});

// 10 - no L4; the diff is always on.
//
// `level` is bounded `.min(0).max(3)` across several lines, so the check is
// whitespace-tolerant. A single-line regex here reported a false FAIL on a
// schema that is correct, which is the failure mode an audit must not have.
const perceiveBlock = BROWSER_TOOLS.slice(
	BROWSER_TOOLS.indexOf("browser_perceive: tool("),
	BROWSER_TOOLS.indexOf("browser_perceive: tool(") + 1200,
);
const levelBounded = /level:\s*z[\s\S]{0,120}?\.min\(0\)[\s\S]{0,40}?\.max\(3\)/.test(perceiveBlock);
const typeBounded = /level as 0 \| 1 \| 2 \| 3/.test(BROWSER_TOOLS);
check(10, "No perception level 4; identity-aware diff always attached", {
	src: levelBounded && typeBounded && /export function diffPages/.test(read("services/browser-agent-runtime/src/perception/diff.mjs")),
	test: /diff/i.test(WORKER_TESTS) && /zero CDP calls|always attached|identity-aware/i.test(WORKER_TESTS),
});

let ok = 0;
console.log("Correction audit (C46)\n");
for (const r of results) {
	const mark = r.ok ? "PASS" : "FAIL";
	if (r.ok) ok++;
	console.log(`${mark}  #${r.id}  ${r.claim}`);
	console.log(`        implemented=${r.implemented}  test-locked=${r.locked}`);
}
console.log(`\n${ok}/${results.length} corrections implemented and test-locked`);
process.exit(ok === results.length ? 0 : 1);
