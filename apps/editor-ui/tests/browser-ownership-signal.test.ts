/**
 * browser-ownership-signal.test.ts
 *
 * Phase 7: real user ↔ agent ownership. The pure decision is unit-tested in Rust
 * (`browser::interaction`); this pins the wiring that makes it real, and the two
 * directions the plan calls out: a human action promotes, an agent action does
 * not, and a scroll never does.
 *
 * RUN: node --import tsx --test tests/browser-ownership-signal.test.ts
 */
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

/** Read a source file; if it was split into a module directory, join the parts. */
const readModule = (rel: string): string => {
	try {
		return readFileSync(rel, "utf8");
	} catch {
		const dir = rel.replace(/\.(ts|tsx)$/, "");
		return readdirSync(dir)
			.filter((f) => /\.(ts|tsx)$/.test(f))
			.sort()
			.map((f) => readFileSync(join(dir, f), "utf8"))
			.join("\n");
	}
};

/** Module roots are thin; the bodies live in per-concern submodules. */
const readTree = (dir: string): string =>
	readdirSync(dir, { recursive: true, encoding: "utf8" })
		.filter((file) => file.endsWith(".rs"))
		.sort()
		.map((file) => readFileSync(join(dir, file), "utf8"))
		.join("\n");

const model = readFileSync(
	"../desktop/src-tauri/src/browser/perception/model.rs",
	"utf8",
);
const interaction = readFileSync(
	"../desktop/src-tauri/src/browser/interaction.rs",
	"utf8",
);
const host = `${readFileSync("../desktop/src-tauri/src/browser/host.rs", "utf8")}\n${readTree("../desktop/src-tauri/src/browser/host")}`;
const runtime = `${readFileSync("../desktop/src-tauri/src/browser/runtime.rs", "utf8")}\n${readTree("../desktop/src-tauri/src/browser/runtime")}`;
const types = readModule("src/features/browser-agent/types.ts");

test("OWNERSHIP: Owner::None exists and is distinct from agent authority", () => {
	assert.match(model, /enum Owner \{[\s\S]*?\bNone,/);
	assert.match(
		model,
		/matches!\(self, Owner::Agent \| Owner::None\)/,
		"idle is actionable",
	);
	assert.match(model, /is_agent_authority/);
});

test("OWNERSHIP: the wire carries none, and the panel treats it as actionable", () => {
	assert.match(types, /BrowserOwner = "none" \| "agent" \| "user" \| "paused"/);
	assert.match(types, /owner === "agent" \|\| owner === "none"/);
});

test("OWNERSHIP: the native input observer feeds the monitor on every tab", () => {
	assert.match(host, /SetWindowSubclass\(/);
	assert.match(host, /fn install_input_observer\(/);
	assert.match(host, /note_input_signal\(/);
	// The observer must observe, never swallow the message.
	assert.match(host, /DefSubclassProc\(hwnd, msg, wparam, lparam\)/);
});

test("OWNERSHIP: agent actions arm the suppression window", () => {
	assert.match(runtime, /note_agent_action\(\)/);
	assert.match(host, /fn note_agent_action\(/);
	assert.match(interaction, /fn note_agent_action\(/);
	assert.match(interaction, /Attribution::AgentSuppressed/);
});

test("OWNERSHIP: a promoted human action becomes ownership before the gate", () => {
	const request = runtime.slice(
		runtime.indexOf("fn request_embedded"),
		runtime.indexOf("fn request_embedded") + 2500,
	);
	const takeover = request.indexOf("apply_human_takeover");
	const gate = request.indexOf("gate_command");
	assert.ok(takeover !== -1 && gate !== -1, "both steps exist");
	assert.ok(
		takeover < gate,
		"the takeover must be applied before the gate, or the racing command is served",
	);
});

test("OWNERSHIP: the chrome can still drive a tab the user took", () => {
	// A user-origin command must bypass the agent lockout, otherwise "take
	// control, then use the browser" is impossible.
	assert.match(runtime, /let user_origin = command\.get\("origin"\)/);
	assert.match(runtime, /if !user_origin && OWNERSHIP_LOCKOUT_ACTIONS/);
});
