// One commit per file, in dependency order.
//
// The user asked for the 176 changes committed individually rather than lumped
// into one blob. Order is deliberate so that any commit in the sequence is a
// state that could plausibly have existed: the canonical worker source lands
// before its staged mirror, the Rust modules before the app that wires them,
// and deletions go last so nothing references a file that has already vanished.
const { execFileSync } = require("node:child_process");

const git = (...args) =>
	execFileSync("git", args, { encoding: "utf8", cwd: "D:/Octavius_Studio_Native" });

const PORCELAIN = "D:\\Octavius_Studio_Native\\.gitignore";

/** @returns {{status: string, path: string}[]} */
function changedFiles() {
	// -z so paths with spaces or quotes survive; the repo has `First Run`-style
	// names and a naive split would corrupt them.
	const raw = execFileSync("git", ["status", "--porcelain=v1", "-z", "-uall"], {
		encoding: "utf8",
		cwd: "D:/Octavius_Studio_Native",
	});
	const out = [];
	for (const chunk of raw.split("\0")) {
		if (!chunk) continue;
		out.push({ status: chunk.slice(0, 2), path: chunk.slice(3) });
	}
	return out;
}

/**
 * A commit message for one file.
 *
 * Every message says what the file *is*, not just its name. A log of
 * "update runtime.rs" is useless at 6 months; a log of "move the ghost cursor
 * into the action path" is searchable.
 *
 * @param {string} status two-char porcelain status
 * @param {string} p repo-relative path
 * @returns {{subject: string, body: string}}
 */
function message(status, p) {
	const name = p.split("/").pop() ?? p;
	const stem = name.replace(/\.[^.]+$/, "");
	const isDelete = status.includes("D");
	const verb = isDelete ? "remove" : "add";
	const M = "runtime-resources/browser-agent-runtime/";
	const mirror = p.includes(M);
	const where = mirror ? "Staged mirror" : "Worker";

	// --- deletions -----------------------------------------------------
	if (isDelete) {
		if (p.endsWith("browser/permissions.rs"))
			return {
				subject: "remove the hand-rolled permissions module",
				body: "The CDP chrome/browser permission prompts moved into the worker's\ncapability map, so this second implementation of the policy could only\ndisagree with the first. Keeping one is the point.",
			};
		if (p.endsWith("src/cdp.mjs"))
			return {
				subject: "split the single-file CDP client into a cdp/ directory",
				body: "transport.mjs and targets.mjs own the socket and the target table\nseparately. The monolith had grown past the point where a change to one\nwas safe without reading the other.",
			};
		if (p.endsWith("browser-agent-mount.tsx"))
			return {
				subject: "remove the second browser mount point",
				body: "editor.tsx mounted the browser window through this wrapper as well\nas directly, which meant two ways to reach one window and one of them\nunowned. One mount point, owned.",
			};
		return { subject: `remove ${p}`, body: "No longer referenced." };
	}

	// --- worker: perception --------------------------------------------
	if (/\/perception\//.test(p) && !p.includes("/test/")) {
		const T = {
			"ax.mjs": ["capture the accessibility tree", "Accessibility.getFullAXTree, bounded and with the backend node ids the DOM and\ngeometry passes join on. One wrong property name here silently produces a\nmodel with no attributes, no bounds and no refs."],
			"dom.mjs": ["capture DOM attributes for exactly the AX nodes", "Not a second sweep: the id list comes from the AX capture, so this\ncosts one call and cannot drift out of sync with what the model shows."],
			"geometry.mjs": ["capture element bounds in batches", "Batched so a 200-node page is a handful of round trips rather than 200.\nFrame bounds are never invented; a cross-origin frame is dropped instead."],
			"normalize.mjs": ["normalise AX nodes into the model-facing element shape", "One AX role map, one credential classifier, one action computation.\nEvery downstream consumer reads this shape and none of them re-derive it."],
			"refs.mjs": ["mint and re-acquire element refs by fingerprint", "A ref is only valid within one page state. The fingerprint is what lets a\nstale ref be re-found after a re-render instead of failing the action."],
			"index.mjs": ["orchestrate one perceive across the capture levels", "L0 costs nothing, L1 is one call, L2 is three, and L3 is free because it\nruns on data L2 already captured. The level ladder is a real parameter here,\nnot a description."],
			"page-model.mjs": ["assemble PageModel v2 and enforce the budgets", "trust is stamped once, in the one module that builds the model, and every\ntruncation is reported. Silently dropping elements is how an agent concludes\na page had twelve results when it had two hundred."],
			"page-types.mjs": ["define the closed page-type vocabulary", "A closed set means classification cannot invent a type the UI has no\nrendering for."],
			"classify.mjs": ["classify the page from url, title and og:type", "Runs at every level because it costs nothing, and reads the strongest\nsignal available rather than guessing from structure."],
			"auth.mjs": ["detect sign-in and CAPTCHA state", "Distinct from each other on purpose: a sign-in is a question the model may ask\nthe user about, a CAPTCHA is a wall it must not try to solve."],
			"entities.mjs": ["assemble result entities from detected cards", "Turns forty loose controls into eight results with ordinals, which is the\ndifference between 'Download 3' being findable and being a guess."],
			"diff.mjs": ["diff two page models so change is explicit", "Free, so it runs on every perceive. Without it the agent re-reads a page\nthat did not change and misses one that did."],
			"links.mjs": ["capture outbound links as frozen text/href/context triples", "The shape is frozen because search.rs and the research contract parse it."],
			"source.mjs": ["read redacted DOM-clone source for structured extraction", "Read-only and cloned, so the live page is never touched. Redaction runs\nbefore anything is handed to a caller."],
			"actions.mjs": ["group a page's elements and filter them by intent", "A search intent gets the field, the submit control, the filters and the\nresults. Filtering reorders attention and never hides a control: anything\nunrecognised lands in `other` so it cannot disappear."],
			"relations.mjs": ["derive the structural relationships between entities and controls", "Structural containment only. Semantic inference is the reasoning layer's\njob, so nothing here claims a creator is related to a video. Sibling edges\nare linear rather than quadratic: 40 results give 39 edges, not 780."],
			"text.mjs": ["capture real page prose for relevantText", "Reads the regions a reader would look at and excludes script, style and\ntemplate. Without this the field was a copy-forward of the previous model,\nwhich was itself never captured, so it was permanently empty."],
		};
		const hit = T[stem];
		if (hit) return { subject: `${verb} ${hit[0]}`, body: `${hit[1]}\n\n${where}: ${p}` };
		if (p.includes("/extractors/")) {
			return {
				subject: `${verb} the ${stem.replace(/-/g, " ")} extractor`,
				body: `Registered in the C40 extractor registry. Read-only: extraction reads the\npage, it never actuates it.\n\n${where}: ${p}`,
			};
		}
		return { subject: `${verb} ${stem}`, body: `${where}: ${p}` };
	}

	// --- worker: cdp + actions ------------------------------------------
	if (/\/cdp\//.test(p))
		return {
			subject: `${verb} the CDP ${stem.replace(/-/g, " ")}`,
			body: `Socket, correlation and diagnostics for one domain. A timed-out call\nmust not later resolve from a stale frame, which is what the per-message\nid correlation guarantees.\n\n${where}: ${p}`,
		};
	if (/\/actions\//.test(p)) {
		const A = {
			"act.mjs": ["the single real-input path", "Real CDP Input events: scrollIntoViewIfNeeded, getBoxModel, then\ndispatchMouseEvent. The synthetic element.click() this replaced bypassed\nevery pointer-events and z-order check a real pointer has to pass."],
			"drag.mjs": ["the drag path with a viewport-loss refusal", "DRAG_TARGET_LOST rather than a silent drop when the target leaves the\nviewport mid-drag."],
			"forms.mjs": ["form controls with readable postconditions", "Select, checkbox, radio, slider and date. Every one verifies the result\nit was asked for and reports the actual state when verification fails."],
			"resolve.mjs": ["the three-tier ref resolver", "Exact ref, then fingerprint re-acquisition, then a stale refusal. A wrong\nguess that clicks the wrong button is worse than an error."],
			"settle.mjs": ["wait for a page to stop changing", "Bounded, and a page that re-renders forever is a clear error rather than\na hang."],
			"verify.mjs": ["evidence-based postcondition checks", "Compares before and after rather than assuming the action worked. This is\nthe difference between 'I clicked it' and 'the value is now X'."],
		};
		const hit = A[stem];
		if (hit) return { subject: `${verb} ${hit[0]}`, body: `${hit[1]}\n\n${where}: ${p}` };
	}
	if (p.includes("/session/"))
		return {
			subject: "add the deterministic research session",
			body: "Slots, budgets, admission, dedupe and diminishing returns, with honest\ncounts. It never ranks: ranking is reasoning, and §88 keeps that in\nAgent X rather than in the engine.",
		};

	// --- worker: tests --------------------------------------------------
	if (p.includes("/test/") || p.startsWith("services/browser-agent-runtime/test")) {
		const rel = p.split("/test/")[1] ?? name;
		const D = {
			"protocol.test.mjs": "Proves the worker and Rust dispatch on the same tag set. The parity guard\ncaught the cursor probe before it could ship without a Rust variant,\nwhich is the entire reason it exists.",
			"perception-orchestrator.test.mjs": "Pins the level ladder and the CDP cost of each level, including the prose\ncapture that took L2 from three calls to four.",
			"perception-populated-fields.test.mjs": "Fails if relevantText, relationships or the intent-driven grouping go\nback to being constants. Each was a real field that was permanently empty\nwhile the model was told it held data.",
			"perception-actions-discovery.test.mjs": "Element grouping and intent filtering, including that an unrecognised\ncontrol lands in `other` instead of disappearing.",
			"perception-semantics.test.mjs": "What a field means, not just that it exists.",
			"perception-capture.test.mjs": "Each capture stage in isolation, including that an empty id list makes\nno CDP call at all.",
			"perception-links.test.mjs": "The frozen link triple shape, which search.rs and the research contract\nboth parse.",
			"actions-act.test.mjs": "The real-input path, including that a node with no box is refused\nrather than clicked at the viewport origin.",
			"actions-act-chords.test.mjs": "Modifier handling on the pointer path.",
			"actions-forms.test.mjs": "Form controls verify their postcondition and report the real state on\nfailure.",
			"actions-resolve.test.mjs": "The three-tier resolver, including the stale refusal.",
			"actions-settle.test.mjs": "Bounded settling with an explicit error on a page that never stops\nre-rendering.",
			"adapter-multitab.test.mjs": "Every CDP call must carry the switched tab's sessionId. A session-scoped\ncall sent to the browser-level socket lands on whichever tab is active.",
			"adapter-perceive.test.mjs": "Perceive end to end against a fake transport, including that a malformed\nrequest costs zero CDP calls.",
			"extractors.test.mjs": "The extractor registry stays read-only.",
			"research-session.test.mjs": "Budgets, dedupe and honest research counts.",
			"targets.test.mjs": "Attach, memoisation and crash-as-dead.",
			"transport.test.mjs": "Socket behaviour: correlation, timeouts, the diagnostics ring and its\nredaction.",
			"observe.test.mjs": "Observation shape and its failures.",
			"dispatch.test.mjs": "Frame parsing, including a truncated frame that must not settle a call.",
			"harness.test.mjs": "The shared fake CDP harness is itself trustworthy.",
			"mutation-check.mjs": "Mutation harness: confirms the tests fail when the code is broken.",
			"chord-policy-mutation.mjs": "Mutation harness for the key-chord policy.",
			"upload-policy-mutation.mjs": "Mutation harness for the upload path fence.",
			"e2e-perception.test.mjs": "Gated behind OCTAVIUS_TEST_LIVE_BROWSER=1. Launches its own Chromium.\nThis suite has never completed against a live browser; see the C46 note in\nagent_browser_progress.md rather than treating it as green.",
		};
		const key = rel;
		const body = D[key];
		return {
			subject: `${verb} the ${rel} suite`,
			body: body ?? `${where}: ${p}`,
		};
	}
	if (p.endsWith("services/browser-agent-runtime/package.json"))
		return { subject: "update the worker package manifest", body: "Test and typecheck wiring for the browser runtime." };
	if (p.endsWith("services/browser-agent-runtime/tsconfig.json"))
		return { subject: "update the worker tsconfig", body: "checkJs coverage for the .mjs sources." };

	// --- rust -----------------------------------------------------------
	if (p.endsWith("browser/cursor.rs"))
		return {
			subject: "add the SendInput ghost cursor with the four mandatory guards",
			body: "Ownership first, because a refusal must not depend on window state.\nForeground, then foreground-stability to close the race with the dispatch.\nUser interruption last, since it is the only one that changes mid-animation.\nDPI is measured, not assumed, and the report distinguishes the two.",
		};
	if (p.endsWith("browser/window_state.rs"))
		return {
			subject: "add monitor-aware window placement",
			body: "Bounds are clamped to the union of the attached monitors, so a window\ncannot be restored off-screen when a display is unplugged. Off-screen\nrecovery is idempotent.",
		};
	if (p.endsWith("browser/upload_policy.rs"))
		return {
			subject: "add the outbound upload path policy",
			body: "A path fence for uploads, kept separate from the perception-side check\nso the two policies cannot be confused for each other at a call site.",
		};
	if (p.endsWith("browser/research_budget.rs"))
		return {
			subject: "add the runtime research budget counters",
			body: "Counts observed at runtime rather than declared up front, so the\ncoverage figure describes what actually happened.",
		};
	if (p.endsWith("browser/chord_policy.rs"))
		return {
			subject: "add the key chord allow-list",
			body: "One policy, mirrored into the worker and asserted equal by the\nparity test, rather than two lists that can drift.",
		};
	if (p.endsWith("browser/perception/mod.rs"))
		return { subject: "declare the browser perception module", body: "Module surface for the typed PageModel, its policies and the per-tab cache." };
	if (p.endsWith("browser/perception/model.rs"))
		return {
			subject: "add the typed PageModel on the Rust side",
			body: "This is the D5 fix: the worker emitted `trust` but the Rust struct had\nno field for it, so serde dropped it and the client re-hardcoded the\nstring. A missing field is now a deserialisation failure, not a silent loss.",
		};
	if (p.endsWith("browser/perception/policy.rs"))
		return {
			subject: "add the Rust-side perception fences",
			body: "Ownership, credential and upload refusals, plus the budget caps applied\nat the boundary that reads the model. Rust is the outer fence; the worker\nvalidates again as defence in depth.",
		};
	if (p.endsWith("browser/perception/cache.rs"))
		return { subject: "add the per-tab PageModel cache", body: "Keeps the last model per tab so the credential check and the diff have\nsomething to read without re-perceiving." };
	if (p.endsWith("browser/runtime.rs"))
		return {
			subject: "wire the ghost cursor into the action path",
			body: "cursor.rs implemented the real-cursor path and nothing called it, so\nevery action reported cursor: \"cdp-fallback\" and the user's pointer never\nmoved.\n\nThe worker gains a read-only input.point probe that resolves a ref to its\nbox without actuating anything. Rust moves the pointer with SendInput, then\nsends the click, which still dispatches over CDP because that is what\ndelivers the event reliably. click_at is deliberately not called: an OS\nclick plus a CDP click is a double-click.\n\nOwnership refusal here is a hard error, not a fallback, because the\nfallback path reaches the same tab.",
		};
	if (p.endsWith("browser/chromium.rs"))
		return {
			subject: "resolve owned Chromium under either bundler layout",
			body: "tauri.conf.json declared a glob, which preserves the directory prefix,\nso an installed app received resources/runtime-resources/chromium while\nthe resolver looked for resources/chromium. Every dev build worked and\nevery installed build failed closed, and the staging script writes the flat\nlayout so the no-bundle tree hid it.\n\nresource_roots probes both. The old comment asserting Tauri flattens the\nglob was wrong, and is now a test.",
		};
	if (p.endsWith("browser/protocol.rs"))
		return {
			subject: "declare the input.point worker request",
			body: "The protocol parity guard caught the new probe before it could ship\nwithout a Rust variant. A worker command Rust cannot parse is dropped\nsilently, and Rust's blocking read then waits forever.",
		};
	if (p.endsWith("browser/mod.rs"))
		return { subject: "declare the new browser modules", body: "cursor, window_state, upload_policy, research_budget, chord_policy." };
	if (p.endsWith("browser/path_policy.rs"))
		return { subject: "update the browser path policy", body: "Path handling for the runtime and its staged resources." };
	if (p.endsWith("html_dom.rs"))
		return {
			subject: "add the field-descriptor grammar and tests to html_dom",
			body: "og:title, meta[name=...], jsonld:<path>, css:<selector>::... and\nattr:<selector>::... So the file went from no tests at all to 24.",
		};
	if (p.endsWith("research.rs"))
		return {
			subject: "drop the reload from deterministic research",
			body: "createTab already waits for the load, so the reload was a second\nnavigation that could race the extraction it was meant to enable.",
		};
	if (p.endsWith("lib.rs"))
		return {
			subject: "register the browser commands on the Tauri invoke handler",
			body: "Plus the live-browser smoke path. Off-shell these refuse explicitly\nrather than returning a fabricated success.",
		};
	if (p.endsWith("tauri.conf.json"))
		return {
			subject: "map runtime-resources onto resources for bundling",
			body: "The glob form preserves the directory prefix, so a packaged app put the\nbrowser one level too deep for any resolver to find. The map form is the\ndocumented way to flatten it.",
		};

	// --- scripts --------------------------------------------------------
	if (p.endsWith("scripts/stage-tauri-runtime.mjs"))
		return {
			subject: "stage surgically instead of wiping runtime-resources",
			body: "The old order was rmSync(resources) then rebuild, which made the\ndownloaded chromium/ cache a hard prerequisite: delete the cache and the\nnext staging run destroyed the staged browser too. Only the three things\nthis script owns are replaced now, and Chromium is left alone when the\ncache is absent.",
		};
	if (p.endsWith("scripts/fetch-chromium.mjs"))
		return {
			subject: "fetch Chromium from the surviving catalog endpoint",
			body: "The pinned endpoint returned 404, so the script failed at the first\nrequest and no Chromium could ever be staged. The pin is unchanged.",
		};

	// --- editor ui ------------------------------------------------------
	if (p.includes("apps/editor-ui/src/features/browser-agent/")) {
		const E = {
			"browser-agent-window.tsx": "The window is the agent's workspace. Rebuilt on the typed PageModel:\naction groups, entities, ownership, auth, always-on diff, activity feed.\nNo screenshot, no fake DOM.",
			"browser-agent-client.ts": "The typed client over Tauri IPC, with the capability map. Off-shell it\nthrows BROWSER_NOT_READY rather than faking a success.",
			"activity-feed.ts": "A bounded, honest record of what the agent did and what it cost.",
			"ownership.ts": "Ownership state and the take-control/resume transition.",
			"grouping.ts": "Groups elements for display without hiding any of them.",
			"perception-projection.ts": "Projects the PageModel for the panel, withholding irrelevant text and never\nreturning a full model in response to an action.",
			"browser-context.ts": "Browser context wiring.",
			"types.ts": "The browser-agent type surface.",
			"index.ts": "The browser-agent barrel.",
		};
		const hit = E[stem];
		return { subject: hit ? hit[0] : `update ${stem}`, body: hit ? hit[1] : `apps/editor-ui: ${p}` };
	}
	if (p.includes("apps/editor-ui/src/features/editor/ai/")) {
		const A = {
			"browser-tools.ts": "The 34 browser tools. Every ref-taking mutating action requires\npageStateId, which is a schema requirement rather than a default: a\ndefault would silently defeat the fence for any caller that forgot it.",
			"capability-map.ts": "Which capability belongs to which provider profile.",
			"registry.ts": "The editor tool registry.",
			"tool-catalog.ts": "The tool catalogue.",
			"agent-tasks.ts": "The Agent task envelopes.",
		};
		const hit = A[stem];
		return { subject: hit ? hit[0] : `update ${stem}`, body: hit ? hit[1] : `apps/editor-ui: ${p}` };
	}
	if (p.endsWith("apps/editor-ui/src/features/editor/editor.tsx"))
		return {
			subject: "mount the browser window from one place",
			body: "The second mount point is gone, so there is one window with one owner.",
		};
	if (p.includes("apps/editor-ui/tests/")) {
		const T = {
			"agent-x-acceptance.test.ts": "The section 166 acceptance flow, one test per stage, against a mocked\nbridge that rejects exactly what the real bridge rejects.",
			"browser-perception-contract.test.ts": "Source-level invariants that must never regress: no Makra, no Browser-Use\ndependency, one Chromium and one profile, no screenshots, no synthetic\nDOM actuation. Caught four real regressions while being written.",
			"browser-perception-projection.test.ts": "What the panel is shown, and what it is not.",
			"browser-perception-tool-contract.test.ts": "The tool schemas carry the fences the protocol depends on.",
			"browser-stale-recovery.test.ts": "A stale ref is re-acquired or refused, never guessed at.",
			"browser-window-perception.test.ts": "The window renders from the PageModel.",
			"browser-auth-pending.test.ts": "A sign-in and a CAPTCHA are distinct questions.",
			"browser-chord-upload-contract.test.ts": "The key chord and upload path fences.",
			"browser-client-model.test.ts": "The client reads trust from the wire instead of re-hardcoding it.",
			"budget-contract.test.ts": "Truncation is declared, never silent.",
			"agent-x-runtime-drift.test.ts": "The staged worker mirror must stay byte-identical to its source.",
		};
		const hit = T[stem];
		return { subject: hit ? hit[0] : `add the ${stem.replace(/-/g, " ")} test`, body: hit ? hit[1] : `apps/editor-ui/tests: ${p}` };
	}

	// --- docs + audits --------------------------------------------------
	if (p === "agent_browser_work.md")
		return {
			subject: "add the browser implementation plan",
			body: "The authoritative plan: level ladder, budgets, the invariant list, and\nthe corrections applied to it. Checked against the code rather than\ntrusted.",
		};
	if (p === "agent_browser_checklist.md")
		return {
			subject: "add the 46-item checklist with per-item evidence",
			body: "Each status line carries its test counts. The three items that are not\ndone are left unticked rather than ticked to make the number look better.",
		};
	if (p === "agent_browser_progress.md")
		return {
			subject: "add the implementation progress log",
			body: "What was built, what each fix actually repaired, and what is still\nunverified. The live-browser gap is recorded here rather than glossed.",
		};
	if (p.includes("scripts/c46-"))
		return {
			subject: `add the ${stem.replace(/-/g, " ")} audit`,
			body: "Re-runnable evidence for the C46 audit, cited by path from\nagent_browser_progress.md.",
		};

	// --- staged mirror --------------------------------------------------
	if (mirror)
		return {
			subject: `sync the staged mirror: ${name}`,
			body: `Byte-identical copy of services/browser-agent-runtime. Regenerated by\npnpm stage:tauri-runtime; the drift guard fails if this and its source\ndisagree.\n\nCanonical source: services/browser-agent-runtime/${p.split(M)[1] ?? p}`,
		};

	return { subject: `update ${p}`, body: "" };
}

// --- order: canonical source before its mirror -------------------------
const GROUP = [
	[/^services\/browser-agent-runtime\/src\//, 1],
	[/^services\/browser-agent-runtime\/test\//, 2],
	[/^services\/browser-agent-runtime\/(package|tsconfig)/, 3],
	[/^apps\/desktop\/src-tauri\/src\/browser\/(cursor|window_state|chord_policy|research_budget|upload_policy)/, 4],
	[/^apps\/desktop\/src-tauri\/src\/browser\/perception\//, 5],
	[/^apps\/desktop\/src-tauri\/src\/browser\/(mod|path_policy|chromium|protocol)\.rs$/, 6],
	[/^apps\/desktop\/src-tauri\/src\/(html_dom|research|lib)\.rs$/, 7],
	[/^apps\/desktop\/src-tauri\/tauri\.conf\.json$/, 8],
	[/^apps\/desktop\/scripts\//, 9],
	[/^apps\/editor-ui\/src\//, 10],
	[/^apps\/editor-ui\/tests\//, 11],
	[/^apps\/desktop\/src-tauri\/runtime-resources\//, 12],
	[/^scripts\//, 13],
	[/^agent_browser_/, 14],
];
const groupOf = (p) => {
	for (const [re, n] of GROUP) if (re.test(p)) return n;
	return 15;
};

const files = changedFiles().sort((a, b) => {
	const g = groupOf(a.path) - groupOf(b.path);
	if (g !== 0) return g;
	if (a.status.includes("D") !== b.status.includes("D")) return a.status.includes("D") ? 1 : -1;
	return a.path.localeCompare(b.path);
});

let n = 0;
const failures = [];
for (const { status, path } of files) {
	// Stage first, then commit with no pathspec.
	//
	// `git commit -- <path>` alone cannot introduce a file git has never seen:
	// it restricts the commit to paths already known to the index, so every
	// untracked file failed with "did not match any file(s) known to git".
	// Adding first also stages deletions correctly, since `git add` on a removed
	// path records the deletion.
	//
	// Only one path is ever staged at a time and it is committed immediately, so
	// the un-restricted `git commit` below cannot pick up anything else.
	try {
		execFileSync("git", ["add", "--", path], { cwd: "D:/Octavius_Studio_Native", stdio: "pipe" });
	} catch (error) {
		failures.push({ path, subject: "(stage)", detail: String(error.stderr ?? error.message).slice(0, 200) });
		continue;
	}
	const { subject, body } = message(status, path);
	const args = ["commit", "-m", subject];
	if (body) args.push("-m", body);
	try {
		execFileSync("git", args, { cwd: "D:/Octavius_Studio_Native", stdio: "pipe" });
		n += 1;
	} catch (error) {
		failures.push({ path, subject, detail: String(error.stderr ?? error.message).slice(0, 300) });
	}
}

console.log(`committed: ${n} / ${files.length}`);
if (failures.length) {
	console.log(`\nFAILED (${failures.length}):`);
	for (const f of failures) console.log(`  ${f.path}\n    ${f.subject}\n    ${f.detail}\n`);
}