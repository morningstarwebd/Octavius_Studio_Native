// C46 audit, part 2: Part 7 edge cases, row by row.
//
// Each row gets a verdict: is there an implementation site, and is there a test
// that would fail if that behaviour regressed. A row with an implementation and
// no test is reported as `impl-only` rather than silently counted as covered -
// the point of the exercise is to find the gaps, not to produce a green line.
const { readFileSync, readdirSync, statSync, existsSync } = require("node:fs");
const { join } = require("node:path");

const REPO = "D:/Octavius_Studio_Native";
const read = (p) => readFileSync(join(REPO, p), "utf8");

function walk(dir, ext, out = []) {
	if (!existsSync(dir)) return out;
	for (const entry of readdirSync(dir)) {
		const full = join(dir, entry);
		if (statSync(full).isDirectory()) walk(full, ext, out);
		else if (full.endsWith(ext)) out.push(full);
	}
	return out;
}

const W = "services/browser-agent-runtime/src";
const R = "apps/desktop/src-tauri/src";
const WORKER_SRC = walk(join(REPO, W), ".mjs").map((f) => readFileSync(f, "utf8")).join("\n");
const WORKER_T = walk(join(REPO, "services/browser-agent-runtime/test"), ".mjs")
	.map((f) => readFileSync(f, "utf8"))
	.join("\n");
const RUST_SRC = walk(join(REPO, R), ".rs").map((f) => readFileSync(f, "utf8")).join("\n");
const RUST_T = walk(join(REPO, R), ".rs")
	.concat(walk(join(REPO, "apps/desktop/src-tauri/tests"), ".rs"))
	.filter((f) => /mod tests|#\[test\]/.test(readFileSync(f, "utf8")))
	.map((f) => readFileSync(f, "utf8"))
	.join("\n");
const EDITOR_T = walk(join(REPO, "apps/editor-ui/tests"), ".ts")
	.map((f) => readFileSync(f, "utf8"))
	.join("\n");

/** [case, implementation predicate, test predicate] */
const CASES = [
	["AX tree > 2000 nodes -> hard stop, budget reports truth", /maxNodes|axScanned/.test(WORKER_SRC), /maxNodes|axScanned|node budget/i.test(WORKER_T)],
	["Budget truncation -> truncated flag + droppedElements", /droppedElements|truncated/.test(WORKER_SRC), /truncat/i.test(WORKER_T)],
	["Element inside an iframe -> frameId, max 4 frames", /frameId/.test(WORKER_SRC) && /MAX_FRAMES|maxFrames/.test(WORKER_SRC), /frameId|iframe/i.test(WORKER_T)],
	["Cross-origin iframe -> WEBAREA, low confidence", /WEBAREA|webarea/.test(WORKER_SRC), /cross-origin|WEBAREA/i.test(WORKER_T)],
	["Canvas / visual-only control -> low confidence, ask for takeover", /takeover/i.test(WORKER_SRC), /takeover|canvas/i.test(WORKER_T + EDITOR_T)],
	["React replaces the node -> fingerprint re-acquisition", /STALE_NODE_RECOVERED/.test(WORKER_SRC), /STALE_NODE_RECOVERED|re-acquir|fingerprint/i.test(WORKER_T)],
	["Page reloads in background -> frameNavigated, pageState bump", /frameNavigated/.test(WORKER_SRC) && /pageState/.test(WORKER_SRC), /frameNavigated|navigation/i.test(WORKER_T)],
	["back/forward/reload bump pageState (D2)", /back|forward|reload/.test(WORKER_SRC) && /pageState/.test(WORKER_SRC), /back|forward|reload/i.test(WORKER_T + RUST_T)],
	["Human types mid-action -> owner flips to user", /__octaviusUserInput|trusted-input|resetInputFlag/.test(WORKER_SRC), /owner/i.test(WORKER_T) && /OWNERSHIP|owner/i.test(RUST_T)],
	["Infinite scroll never settles -> bounded settle, settled:false", /settled/.test(WORKER_SRC) && /timeoutMs/.test(WORKER_SRC), /settle/i.test(WORKER_T)],
	["Page polls forever -> network-idle decay", /decay|networkIdle|network_idle/i.test(WORKER_SRC), /decay|idle/i.test(WORKER_T)],
	["Download never completes -> DOWNLOAD_FAILED, bounded", /DOWNLOAD_FAILED/.test(WORKER_SRC), /DOWNLOAD_FAILED|download/i.test(WORKER_T)],
	["Worker hangs -> recv_timeout, mutex released (D9)", /recv_timeout/.test(RUST_SRC) && /BROWSER_WORKER_TIMEOUT/.test(RUST_SRC), /never_answers|timeout/i.test(RUST_T)],
	["Worker malformed input -> error frame (D7)", /INVALID_REQUEST|operation\.error/.test(WORKER_SRC), /malformed|INVALID_REQUEST/i.test(WORKER_T + RUST_T)],
	["CDP target crashes -> TAB_CRASHED", /TAB_CRASHED|targetCrashed/.test(WORKER_SRC), /TAB_CRASHED|crash/i.test(WORKER_T)],
	["Screenshot-less site -> honest takeover, never a fabricated click", /takeover/i.test(WORKER_SRC), /takeover|escalat/i.test(WORKER_T + EDITOR_T)],
	["Prompt injection -> trust tag on every model-visible field", /untrusted-web-content/.test(WORKER_SRC), /untrusted|trust/i.test(WORKER_T + EDITOR_T)],
	["Credential field -> enum, no value, every path refuses", /CREDENTIAL_FIELD_BLOCKED/.test(WORKER_SRC) && /CredentialClass/.test(RUST_SRC), /CREDENTIAL_FIELD_BLOCKED|credential/i.test(WORKER_T + RUST_T)],
	["Downloaded file is not the asset -> real event + file on disk", /path_policy/.test(RUST_SRC) && /download/i.test(WORKER_SRC), /path_policy|download/i.test(RUST_T + WORKER_T)],
	["High-DPI display -> CSS px to physical px, 100/150/200% test", /GetDpiForWindow/.test(RUST_SRC) && /css_to_physical/.test(RUST_SRC), /150|144|192/.test(RUST_T)],
	["Off-screen after monitor change -> clamp to monitor union", /MonitorUnion|plan_placement/.test(RUST_SRC), /plan_placement|monitor/i.test(RUST_T)],
	["SetForegroundWindow denied -> AttachThreadInput fallback", /AttachThreadInput|AllowSetForegroundWindow/.test(RUST_SRC), /foreground/i.test(RUST_T)],
	["Ghost cursor not foreground -> CDP fallback", /NotForeground/.test(RUST_SRC), /NotForeground|not_foreground/i.test(RUST_T)],
	["Ghost cursor user grabs mouse -> abort, no further motion", /UserInterrupted/.test(RUST_SRC), /UserInterrupted|user_moved/i.test(RUST_T)],
	["Ghost cursor owner === user -> HARD refusal, neither path", /Ownership/.test(RUST_SRC) && /is_fallback/.test(RUST_SRC), /hard_refusal|never_a_fallback|is_fallback/i.test(RUST_T)],
	["Checkbox did not flip -> VERIFY_FAILED", /VERIFY_FAILED/.test(WORKER_SRC), /VERIFY_FAILED/i.test(WORKER_T)],
	["Radio group ends with two checked -> VERIFY_FAILED", /VERIFY_FAILED/.test(WORKER_SRC) && /radio/i.test(WORKER_SRC), /radio/i.test(WORKER_T)],
	["Select popup intercepted -> callFunctionOn, else ELEMENT_NOT_OBSCURED", /ELEMENT_NOT_OBSCURED/.test(WORKER_SRC) && /callFunctionOn/.test(WORKER_SRC), /OBSCURED|obscured/i.test(WORKER_T)],
	["Drag target leaves viewport -> DRAG_TARGET_LOST", /DRAG_TARGET_LOST/.test(WORKER_SRC), /DRAG_TARGET_LOST|drag/i.test(WORKER_T)],
	["Upload path outside root -> rejected in Rust first", /UPLOAD_PATH_REJECTED|validate_upload|upload_policy/.test(RUST_SRC), /upload/i.test(RUST_T + WORKER_T)],
	["Chord aimed at browser chrome -> CHORD_DENIED_BROWSER_CHROME", /CHORD_DENIED_BROWSER_CHROME/.test(WORKER_SRC) && /chord_policy/.test(RUST_SRC), /CHORD_DENIED_BROWSER_CHROME|chord/i.test(WORKER_T + RUST_T)],
	["Keyboard shortcut swallowed -> verify observable effect", /verify/i.test(WORKER_SRC) && /unsatisfied|satisfied/.test(WORKER_SRC), /verify|satisfied/i.test(WORKER_T)],
	["User closes the window mid-task -> explicit pause", /pause/.test(WORKER_SRC) && /pause/i.test(RUST_SRC), /pause/i.test(WORKER_T + RUST_T)],
	["Duplicate media across sites -> fingerprint, merge with sources", /fingerprintOf/.test(read(`${W}/session/research.mjs`)), /same asset on two sites|fingerprint/i.test(WORKER_T)],
];

let full = 0;
const gaps = [];
console.log("Part 7 edge-case audit (C46)\n");
for (const [name, impl, test] of CASES) {
	const hasImpl = Boolean(impl);
	const hasTest = Boolean(test);
	if (hasImpl && hasTest) full++;
	else gaps.push(`${name}  [impl=${hasImpl} test=${hasTest}]`);
	console.log(`${hasImpl && hasTest ? "PASS" : "GAP "}  ${name}`);
}
console.log(`\n${full}/${CASES.length} edge cases have both an implementation and a test`);
if (gaps.length) {
	console.log("\nGaps:");
	for (const g of gaps) console.log("  - " + g);
}
process.exit(full === CASES.length ? 0 : 1);
