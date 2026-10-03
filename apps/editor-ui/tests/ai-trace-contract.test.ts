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
import { readFileSync } from "node:fs";
import { test } from "node:test";

// Tests run with cwd = apps/editor-ui, so the native shell and the repo-root
// verifier are one and two levels up respectively.
const GATEWAY = "../desktop/src-tauri/src/ai/gateway.rs";
const TRACE = "../desktop/src-tauri/src/ai/trace.rs";
const LIB = "../desktop/src-tauri/src/lib.rs";
const WEBVIEW = "src/features/editor/ai/runtime/ai-trace.ts";
const CHAT = "src/features/editor/ai/hooks/use-agent-chat.ts";
const MODEL = "src/features/editor/ai/gateway/gateway-model.ts";
const SEARCH = "../desktop/src-tauri/src/browser/search.rs";
const RUNTIME = "../desktop/src-tauri/src/browser/runtime.rs";
const ALLOWLIST = "../../verify/bridge-wiring-allowlist.json";

test("TRACE-SURFACE: both commands are defined and registered", () => {
	const lib = readFileSync(LIB, "utf8");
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
	const gw = readFileSync(GATEWAY, "utf8");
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
	const gw = readFileSync(GATEWAY, "utf8");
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

test("TRACE-BROWSER: worker-level outcomes are traced", () => {
	const runtime = readFileSync(RUNTIME, "utf8");
	for (const event of [
		"browser-worker-ok",
		"browser-worker-operation-error",
		"browser-worker-empty-response",
	]) {
		assert.match(runtime, new RegExp(event), `${event} must be traced`);
	}
	// A worker `operation.error` is an ordinary Ok payload, so without this it
	// would reach the UI as a bare message with no context.
	assert.match(
		runtime,
		/operation\.error/,
		"operation.error must be recognised",
	);
});

test("TRACE-BROWSER: a Chromium that dies on launch is named, not guessed at", () => {
	// The failure this replaces: `DevToolsActivePort` is written by a browser
	// that then crashes, nothing is listening, and the worker's fetch reports
	// the useless `fetch failed`. 40+ crash dumps accumulated in the profile's
	// Crashpad dir while the app said nothing, because stderr went to null.
	const runtime = readFileSync(RUNTIME, "utf8");

	// Chromium's stderr must be captured, not discarded.
	assert.ok(
		!/\.stderr\(Stdio::null\(\)\)/.test(runtime),
		"Chromium stderr must never be discarded again",
	);
	assert.match(runtime, /\.stderr\(Stdio::piped\(\)\)/, "stderr must be piped");
	assert.match(
		runtime,
		/"browser-stderr"/,
		"Chromium's own error lines must reach the trace",
	);
	// It must be drained: an unread pipe fills and blocks the browser.
	assert.match(runtime, /stderr_drain/, "the stderr pipe must be drained");

	// The port file alone is not proof of life, so the endpoint is probed.
	assert.match(
		runtime,
		/fn wait_for_cdp/,
		"the CDP endpoint must be probed before session.open",
	);
	assert.match(runtime, /json\/version/, "the probe must read /json/version");
	// HTTP/1.1 is mandatory: Chromium's CDP HTTP server rejects HTTP/1.0 with
	// `http_server.cc: Cannot handle request with protocol: HTTP/1.0` and
	// returns zero bytes, which made a perfectly healthy browser report
	// BROWSER_NOT_READY and then get killed.
	assert.match(
		runtime,
		/GET \/json\/version HTTP\/1\.1/,
		"the CDP probe must speak HTTP/1.1",
	);
	assert.ok(
		!/GET \/json\/version HTTP\/1\.0/.test(runtime),
		"HTTP/1.0 is rejected by Chromium's CDP server and must never return",
	);
	for (const code of [
		"BROWSER_START_EXITED",
		"BROWSER_CDP_UNREACHABLE",
		"BROWSER_NOT_READY",
	]) {
		assert.match(runtime, new RegExp(code), `${code} must be reported`);
	}
	assert.match(
		runtime,
		/browser\.try_wait\(\)/,
		"a dead browser process must be detected explicitly",
	);
});

test("TRACE-BROWSER: startup and CDP readiness are timed", () => {
	const runtime = readFileSync(RUNTIME, "utf8");
	assert.match(runtime, /"browser-start"/, "the launch must be traced");
	assert.match(runtime, /"browser-cdp-ready"/, "CDP readiness must be traced");
	assert.match(
		runtime,
		/"browser-start-failed"/,
		"a failed launch must be traced with its reason",
	);
});

test("BROWSER-HEAL: a profile that kills Chromium is quarantined ONCE and retried", () => {
	// Reproduced 3/3: the real profile kills Chromium with AND without
	// `--no-sandbox`, a fresh profile survives both — so it is `Default/`, not
	// the sandbox. Quarantining `Default/` restores startup (verified: alive +
	// CDP healthy).
	const runtime = readFileSync(RUNTIME, "utf8");

	// It must be a RENAME, never a delete: this is the user's machine and the
	// directory holds real browsing state.
	assert.match(
		runtime,
		/fn quarantine_default_profile/,
		"a profile self-heal must exist",
	);
	assert.match(
		runtime,
		/std::fs::rename\(&default, &target\)/,
		"quarantine must rename, never delete",
	);
	assert.ok(
		!/remove_dir_all/.test(runtime),
		"the browser profile must never be deleted by the app",
	);
	assert.match(
		runtime,
		/Default\.quarantine-/,
		"the quarantined directory must be recognisable and recoverable",
	);
	assert.match(
		runtime,
		/"browser-profile-quarantined"/,
		"quarantining must be traced",
	);

	// Bounded: exactly one retry, or a broken profile loops forever. Both
	// failure sites (launch verification, and the worker handshake) may set the
	// flag, but only after the same "already quarantined?" guard, so the loop
	// can never spin.
	assert.match(
		runtime,
		/let mut quarantined = false;/,
		"the retry must be bounded by a single flag",
	);
	const sets = runtime.match(/quarantined = true;/g)?.length ?? 0;
	const guards =
		runtime.match(/quarantined \|\| !self\.quarantine_default_profile\(\)/g)
			?.length ?? 0;
	assert.equal(sets, guards, "every quarantine site must sit behind the guard");
	assert.ok(sets >= 2, "both failure paths must be able to heal");
	assert.ok(
		sets <= 2,
		"there are only two failure paths, so the loop stays bounded",
	);
});

test("BROWSER-HEAL: a dead browser during session handshake is also retried", () => {
	// The browser can answer CDP and still die before the worker's handshake
	// (observed: `browser-cdp-ready` then `session.open … fetch failed`). Same
	// root cause, so it must take the same remedy.
	const runtime = readFileSync(RUNTIME, "utf8");
	const handshake = runtime.slice(
		runtime.indexOf('"session.open"'),
		runtime.indexOf("fn quarantine_default_profile"),
	);
	assert.ok(handshake.length > 0, "the handshake block must exist");
	assert.match(
		handshake,
		/quarantined \|\| !self\.quarantine_default_profile\(\)/,
		"a failed handshake must trigger the same bounded retry",
	);
});
