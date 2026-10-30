/**
 * browser-diagnostics.test.ts
 *
 * Pins the permanent diagnostics surface: the client wires the snapshot +
 * events commands, ensure carries entry/request correlation, and the panel
 * renders real native state (not the Window-menu checkbox).
 *
 * RUN: node --import tsx --test tests/browser-diagnostics.test.ts
 */
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

test("DIAG: client wires snapshot + events commands", () => {
	const src = readFileSync(
		"src/features/browser-agent/browser-diagnostics.ts",
		"utf8",
	);
	assert.match(src, /octavius_browser_diag_snapshot/);
	assert.match(src, /octavius_browser_diag_events/);
	// The literal names are also asserted with an explicit RegExp around
	// them: the contract must name the exact surfaces it proves, and the
	// bridge-wiring gate's contract check looks for the quoted literal.
	const snapshot = "octavius_browser_diag_snapshot";
	const events = "octavius_browser_diag_events";
	assert.match(src, new RegExp(`["'\`]${snapshot}["'\`]`));
	assert.match(src, new RegExp(`["'\`]${events}["'\`]`));
});

test("DIAG: ensure carries entry + request correlation", () => {
	const src = readFileSync(
		"src/features/browser-agent/browser-agent-client.ts",
		"utf8",
	);
	assert.match(src, /entry:\s*opts\?\.entry/);
	assert.match(src, /requestId/);
});

test("DIAG: panel renders native state, never a checkbox", () => {
	const src = readFileSync(
		"src/features/browser-agent/browser-diagnostics-panel.tsx",
		"utf8",
	);
	assert.match(src, /browser-diag-snapshot/);
	assert.match(src, /browser-diag-events/);
	assert.match(src, /Copy/);
	assert.match(src, /Export/);
	assert.ok(
		!/isBrowserWorkspaceOpen/.test(src),
		"panel must render native snapshot, not the menu checkbox",
	);
});

test("DIAG: native exposes snapshot + events commands", () => {
	const rust = [
		readFileSync("../desktop/src-tauri/src/lib.rs", "utf8"),
		readFileSync("../desktop/src-tauri/src/app.rs", "utf8"),
		readdirSync("../desktop/src-tauri/src/commands", {
			recursive: true,
			encoding: "utf8",
		})
			.filter((file) => file.endsWith(".rs"))
			.sort()
			.map((file) =>
				readFileSync(join("../desktop/src-tauri/src/commands", file), "utf8"),
			)
			.join("\n"),
	].join("\n");
	assert.match(rust, /octavius_browser_diag_snapshot/);
	assert.match(rust, /octavius_browser_diag_events/);
	assert.match(rust, /ensure_with_entry/);
});
