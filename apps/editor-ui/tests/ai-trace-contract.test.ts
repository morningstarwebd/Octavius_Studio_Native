/**
 * ai-trace-contract.test.ts
 *
 * The AI trace is the only evidence a stalled agent run produces. These
 * assertions keep it honest: that both layers write ONE file, that every
 * stage boundary a "Thinking…" hang can occur at is actually instrumented,
 * and that no secret or prompt content can leak into it.
 *
 * RUN: node --import tsx --test tests/ai-trace-contract.test.ts
 */
import assert from "node:assert/strict";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

// Tests run with cwd = apps/editor-ui, so the native shell and the repo-root
// verifier are one and two levels up respectively.
const NATIVE = "../desktop/src-tauri/src";
const GATEWAY = `${NATIVE}/ai/gateway`; // directory: post-split gateway modules
const TRACE = `${NATIVE}/ai/trace.rs`;
const LIB = `${NATIVE}/lib.rs`;
const APP = `${NATIVE}/app.rs`;
const COMMANDS = `${NATIVE}/commands`;
const WEBVIEW = "src/features/editor/ai/runtime/ai-trace.ts";
const CHAT = "src/features/editor/ai/hooks/use-agent-chat.ts";
const MODEL = "src/features/editor/ai/gateway/gateway-model.ts";
const SEARCH = `${NATIVE}/browser/search.rs`;
const RUNTIME = `${NATIVE}/browser/runtime`;
const HOST = `${NATIVE}/browser/host`;
const ALLOWLIST = "../../verify/bridge-wiring-allowlist.json";

/** Module roots are thin; the bodies live in per-concern submodules. */
const readTree = (dir: string): string =>
	readdirSync(dir, { withFileTypes: true })
		.sort((a, b) => (a.name < b.name ? -1 : 1))
		.map((entry) => {
			const full = join(dir, entry.name);
			if (entry.isDirectory()) return readTree(full);
			return entry.name.endsWith(".rs") ? readFileSync(full, "utf8") : "";
		})
		.join("\n");

const readNative = (dir: string) => {
	const root = `${dir}.rs`;
	return existsSync(root)
		? `${readFileSync(root, "utf8")}\n${readTree(dir)}`
		: readTree(dir);
};

test("TRACE-SURFACE: both commands are defined and registered", () => {
	const lib = [
		readFileSync(LIB, "utf8"),
		readFileSync(APP, "utf8"),
		readTree(COMMANDS),
	].join("\n");
	for (const cmd of ["octavius_ai_trace", "octavius_ai_trace_path"]) {
		// These are deliberately synchronous: they touch no await point, so a
		// tracing call can never stall or reorder a request.
		assert.match(
			lib,
			new RegExp(`(?:async\\s+)?fn ${cmd}\\(`),
			`${cmd} must be defined as a Tauri command`,
		);
		// Defined AND registered in the invoke_handler list.
		const registered = lib.match(new RegExp(`\\b${cmd}\\b`, "g"))?.length ?? 0;
		assert.ok(
			registered >= 2,
			`${cmd} should appear in both the definition and the handler list`,
		);
	}
});

test("TRACE-SURFACE: both commands are allow-listed with a reason", () => {
	const allow = JSON.parse(readFileSync(ALLOWLIST, "utf8"));
	for (const cmd of ["octavius_ai_trace", "octavius_ai_trace_path"]) {
		const entry = allow.wired[cmd];
		assert.ok(entry, `${cmd} must be in the wired-surface allowlist`);
		assert.ok(entry.reason?.length > 40, `${cmd} needs a real reason`);
		assert.ok(entry.ledger?.length > 5, `${cmd} needs a ledger anchor`);
		assert.ok(
			entry.contractTest?.includes("ai-trace-contract"),
			`${cmd} must point at this contract test`,
		);
	}
});

test("TRACE-DURABLE: the native sink is a file, not stdout only", () => {
	// The regression this guards: every ai_trace line went to println!, which a
	// console-less Windows GUI process discards — so a hung run produced no
	// evidence at all even though the instrumentation existed.
	const trace = readFileSync(TRACE, "utf8");
	assert.match(
		trace,
		/OpenOptions::new\(\)\s*\.create\(true\)\s*\.append\(true\)/,
		"the trace must append to a real file",
	);
	assert.match(trace, /ai-trace\.log/, "the log file must be named");
	assert.match(trace, /redact_secrets/, "every line must be redacted");
	// Rotation so a long session cannot grow without bound.
	assert.match(trace, /MAX_BYTES/, "the log must be size-bounded");
});

test("TRACE-STAGES: every hang boundary is instrumented on the native side", () => {
	const gw = readNative(GATEWAY);
	for (const event of [
		"stream-start",
		"pre-stream-ready",
		"pre-stream-reject",
		"stream-first-event",
		"stream-idle-timeout",
		"stream-chunk-timeout",
		"stream-terminal",
		"stream-end",
		"probe-start",
		"probe-turn1-end",
		"probe-turn2-end",
		"probe-end",
	]) {
		assert.match(gw, new RegExp(`"${event}"`), `${event} must be traced`);
	}
});

test("TRACE-TOKENS: stream-end reports token in/out and per-kind counts", () => {
	const gw = readNative(GATEWAY);
	const end = gw.slice(gw.indexOf('"stream-end"'));
	for (const field of [
		"tok_in",
		"tok_out",
		"reasoning",
		"tool_calls",
		"outcome",
		"elapsed_ms",
	]) {
		assert.match(end, new RegExp(field), `stream-end must report ${field}`);
	}
	// `outcome` is what distinguishes a queued request from a parse failure
	// without needing any other line.
	for (const outcome of [
		"terminal",
		"cancelled",
		"no-events",
		"unmapped-only",
		"socket-closed",
	]) {
		assert.match(
			gw,
			new RegExp(`"${outcome}"`),
			`outcome ${outcome} must exist`,
		);
	}
});

test("TRACE-STAGES: the webview instruments the pre-provider boundary", () => {
	const chat = readFileSync(CHAT, "utf8");
	// The probe is two round-trips awaited BEFORE the user's request, and is
	// the prime suspect for "thinking with no output"; it must be timed.
	assert.match(chat, /"probe-begin"/, "probe start must be traced");
	assert.match(chat, /"probe-end"/, "probe end must be traced");
	assert.match(
		chat,
		/elapsed_ms: Date\.now\(\) - probeAt/,
		"the probe must record how long it blocked",
	);
	for (const event of ["run-begin", "run-finish", "run-error", "step-finish"]) {
		assert.match(chat, new RegExp(`"${event}"`), `${event} must be traced`);
	}
});

test("TRACE-PAYLOAD: the planner reports the tool payload it sends", () => {
	// The size of the per-request tool payload is the single most useful fact
	// when a small-context model stalls before producing any token.
	const chat = readFileSync(CHAT, "utf8");
	assert.match(
		chat,
		/tools_bytes/,
		"plan-decided must report tool payload size",
	);
	assert.match(
		chat,
		/system_prompt_bytes/,
		"plan-decided must report prompt size",
	);
	assert.match(chat, /"plan-trivial"/, "the greeting fast path must be marked");
});

test("TRACE-NOLEAK: the trace never carries prompt content", () => {
	const webview = readFileSync(WEBVIEW, "utf8");
	// `kv` collapses whitespace but never sanitises CONTENT; the call sites are
	// what must stay shape-only. Guard the two obvious leaks.
	assert.ok(
		!/plannerText|params\.text\}\s*\)\s*\)/.test(webview),
		"ai-trace must not forward user text",
	);
	const chat = readFileSync(CHAT, "utf8");
	// run-begin records text_len, never text.
	assert.match(chat, /text_len: params\.text\.length/);
	assert.ok(
		!/"run-begin"[\s\S]{0,240}text: params\.text/.test(chat),
		"run-begin must not log the raw prompt",
	);
});

test("TRACE-SAFE: tracing can never break a run", () => {
	const webview = readFileSync(WEBVIEW, "utf8");
	// invoke() is wrapped, and the returned promise is caught.
	assert.match(
		webview,
		/catch \{\s*return null;/,
		"invoke must swallow throws",
	);
	assert.match(
		webview,
		/\(result as Promise<string>\)\.catch\(\(\) => undefined\)/,
		"the native append must be fire-and-forget",
	);
	// No secret can appear: there is no api-key handling in this module at all.
	assert.ok(
		!/apiKey|api_key|Authorization/i.test(webview),
		"ai-trace must never touch credentials",
	);
});

test("TRACE-STREAM: the model layer reports first-token latency", () => {
	const model = readFileSync(MODEL, "utf8");
	assert.match(model, /"stream-finish"/, "a finished stream must be traced");
	assert.match(model, /first_token_ms/, "first-token latency must be reported");
	assert.match(
		model,
		/"stream-empty"/,
		"the empty-response path must be traced",
	);
});

test("TRACE-STREAM: a reasoning-only step is traced and refused", () => {
	// A reasoning model can finish a step with reasoning but no text and no tool
	// call. That is NOT an answer: treating it as success made the agent loop
	// burn its whole step budget in silence (observed steps 1->9, ~40s).
	const model = readFileSync(MODEL, "utf8");
	assert.match(
		model,
		/"stream-reasoning-only"/,
		"the reasoning-only step must be traced under its own name",
	);
	assert.match(
		model,
		/AI_REASONING_ONLY/,
		"it must have a distinct error code",
	);
	assert.match(
		model,
		/sawReasoning && !sawText && !hadToolCalls/,
		"reasoning-only must mean reasoning with neither answer nor call",
	);
});

test("TRACE-BROWSER: the browser search path names every failing step", () => {
	// "fetch failed" arriving in the UI says nothing about whether tab.create,
	// the reload, or link extraction failed — the difference between "engine
	// blocked" and "browser not running".
	const search = readFileSync(SEARCH, "utf8");
	for (const event of [
		"browser-search-begin",
		"browser-search-step",
		"browser-search-step-error",
		"browser-search-parsed",
		"browser-search-engine-empty",
		"browser-search-failed",
		"browser-search-end",
	]) {
		assert.match(search, new RegExp(`"${event}"`), `${event} must be traced`);
	}
	// A discarded reload error made extraction read an unloaded page silently.
	assert.ok(
		!/let _ = manager\.request\(\s*serde_json::json!\(\{\s*"type": "page\.reload"/.test(
			search,
		),
		"the reload result must be checked, not discarded",
	);
});

test("TRACE-BROWSER: browser startup and readiness are traced", () => {
	// This replaces three tests that guarded the external Chromium's launch:
	// "worker-level outcomes are traced", "a Chromium that dies on launch is
	// named, not guessed at", and "startup and CDP readiness are timed". All
	// three described a process this product no longer spawns: its stderr pipe,
	// its `DevToolsActivePort`, its `/json/version` probe, its
	// `BROWSER_START_EXITED` / `BROWSER_CDP_UNREACHABLE` codes.
	//
	// The equivalent evidence now lives in the host, and it is better evidence: a
	// WebView2 environment failure names its HRESULT and its stage, which is
	// exactly what "the browser is black" needed and never had.
	const host = readNative(HOST);
	for (const event of [
		"browser-env-stage",
		"browser-surface",
		"browser-cdp-stage",
	]) {
		assert.match(host, new RegExp(`"${event}"`), `${event} must be traced`);
	}
	// Every refusal class the host can produce must be nameable: these strings
	// are what reach the panel and the agent.
	for (const code of [
		"HOST_UNAVAILABLE",
		"HOST_UI_TIMEOUT",
		"HOST_ENV_FAILED",
		"HOST_RUNTIME_BROKEN",
		"HOST_CONTROLLER_FAILED",
		"HOST_CHILD_FAILED",
		"HOST_CORE_FAILED",
		"HOST_CDP_TIMEOUT",
	]) {
		assert.match(host, new RegExp(code), `${code} must be a nameable refusal`);
	}
	// The one that must never be swallowed: a broken runtime cannot be retried.
	assert.match(
		host,
		/fn classify_environment_error/,
		"environment failures must be classified, not stringified raw",
	);
	assert.match(
		host,
		/REGDB_E_CLASSNOTREG/,
		"a registration HRESULT must be recognised as a non-retryable runtime failure",
	);

	// And nothing may have quietly reintroduced a process launch in its place.
	assert.doesNotMatch(
		host,
		/Command::new/,
		"the host must never spawn a process",
	);
	assert.doesNotMatch(
		host,
		/browser-start|browser-cdp-ready|browser-worker-/,
		"a launch-trace event reappeared; the host has no launch phase",
	);
});

test("BROWSER-HEAL: a poisoned profile is quarantined ONCE, by rename, and never deleted", () => {
	// Reproduced 3/3 against the external Chromium: a real profile killed launch
	// with AND without `--no-sandbox`, a fresh profile survived both — so it is
	// the profile directory, not the browser. WebView2 stores its equivalent
	// under `EBWebView/`, and a half-written one (stale lock, interrupted
	// first-run) fails identically forever while looking like a broken install.
	//
	// The self-heal moved with the browser: it used to live on the worker launch
	// path in `runtime.rs`, and it now lives in `BrowserHost::ensure`, which is
	// the only thing that creates the environment. Dropping it silently would
	// have been a robustness regression, not a removal.
	const host = readNative(HOST);
	const runtime = readNative(RUNTIME);

	assert.match(host, /fn quarantine_profile/, "a profile self-heal must exist");
	assert.match(
		host,
		/std::fs::rename\(&default, &target\)/,
		"quarantine must rename, never delete",
	);
	// The invariant that matters most, and the reason it is a rename: the app
	// must never destroy the user's session.
	for (const [name, body] of [
		["host.rs", host],
		["runtime.rs", runtime],
	] as const) {
		assert.ok(
			!/remove_dir_all/.test(body),
			`${name} must never delete the browser profile`,
		);
	}
	assert.match(
		host,
		/quarantine-/,
		"the quarantined directory must be recognisable and recoverable",
	);
	assert.match(
		host,
		/"browser-profile-quarantined"/,
		"quarantining must be traced",
	);

	// Bounded: exactly one retry, or a broken profile loops forever.
	assert.match(
		host,
		/let mut quarantined = false;/,
		"the retry must be bounded by a single flag",
	);
	const sets = host.match(/quarantined = true;/g)?.length ?? 0;
	assert.equal(sets, 1, "there is one environment-creation site, so one retry");
	assert.match(
		host,
		/quarantined \|\| runtime_broken \|\| !quarantine_profile\(&profile\)/,
		"the retry must sit behind the already-tried guard",
	);
});

test("BROWSER-HEAL: a missing runtime is never healed by touching the profile", () => {
	// The one thing quarantine must never do. A missing/broken WebView2 runtime
	// fails identically on a pristine directory, so retrying after a rename
	// would cost the user their cookies and change nothing — and cookies ARE the
	// session this whole design is built around. `HOST_RUNTIME_BROKEN` is
	// therefore exempt from the self-heal, and that exemption is asserted here
	// rather than left to a comment.
	const host = readNative(HOST);
	assert.match(
		host,
		/let runtime_broken = error\.starts_with\(HOST_RUNTIME_BROKEN\);/,
		"the runtime failure must be detected before any quarantine is attempted",
	);
	assert.match(
		host,
		/quarantined \|\| runtime_broken \|\| !quarantine_profile\(&profile\)/,
		"the runtime-broken path must short-circuit the quarantine",
	);
});
