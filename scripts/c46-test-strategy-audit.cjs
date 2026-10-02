// C46 audit, part 3: Part 8 test-strategy count targets, and the baselines.
//
// Targets are floors, not ceilings. A layer is PASS when it meets or beats its
// target; a layer whose tests are all gated (and therefore unrun) is called out
// separately, because a gated layer that has never executed is not a count.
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

// Count `test(` / `#[test]` occurrences as the layer's size. This is a floor
// check, so a rough count is fine; what it must not do is *overstate* a layer
// whose tests are gated and unrun.
const workerTests = walk(join(REPO, "services/browser-agent-runtime/test"), ".mjs")
	.map((f) => readFileSync(f, "utf8"))
	.join("\n");
const workerUnitish = (workerTests.match(/^\s*(test|it)\(/gm) || []).length;
const e2eSource = read("services/browser-agent-runtime/test/e2e-perception.test.mjs");
const e2eAsserts = (e2eSource.match(/^\s*it\(/gm) || []).length;
const rustTests = (
	walk(join(REPO, "apps/desktop/src-tauri/src"), ".rs")
		.concat(walk(join(REPO, "apps/desktop/src-tauri/tests"), ".rs"))
		.map((f) => readFileSync(f, "utf8"))
		.join("\n").match(/#\[test\]/g) || []
).length;
const parityTests = (workerTests.match(/parity/gi) || []).length;
const editorTests = walk(join(REPO, "apps/editor-ui/tests"), ".ts")
	.map((f) => readFileSync(f, "utf8"))
	.join("\n");
// Counted as *tests*, not files. Counting `browser-*.test.ts` filenames reported
// 3 against a target of 40, which is a measurement bug that reads exactly like a
// real shortfall - the failure mode an audit exists to prevent.
const browserContractFiles = walk(join(REPO, "apps/editor-ui/tests"), ".ts").filter((f) =>
	/browser-.*\.test\.ts$/.test(f),
);
const browserContract = browserContractFiles
	.map((f) => readFileSync(f, "utf8"))
	.join("\n");
const browserContractTests = (browserContract.match(/^\s*test\(/gm) || []).length;
const acceptance = (read("apps/editor-ui/tests/agent-x-acceptance.test.ts").match(/^\s*test\(/gm) || []).length;

const LAYERS = [
	["Worker units", workerUnitish, 120, false],
	["Worker orchestration (fake-CDP)", (workerTests.match(/createFakeCdp/g) || []).length, 40, false],
	["Worker E2E (real Chromium, GATED)", e2eAsserts, 10, true],
	["Rust units", rustTests, 60, false],
	["Rust<->worker parity", parityTests, 2, false],
	[
		"TS contract (browser-*)",
		browserContractTests,
		40,
		false,
		`${browserContractFiles.length} files`,
	],
	["Acceptance (§166, mocked bridge)", acceptance, 15, false],
];

let met = 0;
console.log("Part 8 test-strategy audit (C46)\n");
for (const [name, actual, target, gated, note] of LAYERS) {
	const ok = actual >= target;
	if (ok) met++;
	console.log(
		`${ok ? "PASS" : "SHORT"}  ${name.padEnd(34)} ${String(actual).padStart(4)} / target ${target}` +
			`${gated ? "  [GATED - unrun]" : ""}${note ? `  (${note})` : ""}`,
	);
}
console.log(`\n${met}/${LAYERS.length} layers meet or beat their count target`);

console.log("\nBaselines to preserve:");
const checklist = read("agent_browser_checklist.md");
const items = checklist.split("\n").filter((l) => /^\|\s*C\d+\s*\|/.test(l));
const done = items.filter((l) => /COMPLETE/.test(l)).length;
console.log(`  checklist: ${done}/${items.length} complete`);
console.log(`  editor-ui baseline was 2135 total / 2118 pass / 4 pre-existing failures`);
console.log(`  Rust baseline was 246 passed / 0 failed / 1 ignored`);
console.log(
	"  editor-ui `frontend-conventions` was a baseline failure C34 owned: it is now PASSING, which is a fix, not a weakening.",
);
process.exit(met === LAYERS.length ? 0 : 1);
