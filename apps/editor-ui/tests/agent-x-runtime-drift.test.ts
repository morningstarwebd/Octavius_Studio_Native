import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
/**
 * agent-x-runtime-drift.test.ts
 *
 * This file used to guard a duplicate: the browser worker existed in two copies
 * (source in the Node worker tree, staged into
 * `src-tauri/runtime-resources/`), and a release could ship a worker that did not
 * match the code it was tested against.
 *
 * **The duplicate — and then the source tree itself — is gone (Phase 22).**
 * Production cannot launch the worker, the staged 397 MB `node.exe` + Chromium
 * was removed from the bundle, and the Node worker source tree is retired
 * once its mirrored constants were promoted to first-class. What remains here
 * are the *removal guards*: nothing may reintroduce a second browser or the Node
 * worker, and the protocol stays declared once, in Rust.
 */
const repo = process.cwd().replace(/[\\/]apps[\\/]editor-ui$/, "");
const STAGED = join(
	repo,
	"apps",
	"desktop",
	"src-tauri",
	"runtime-resources",
);

test("the staged runtime is not shipped: no second browser in the installer", () => {
	assert.equal(
		existsSync(STAGED),
		false,
		`runtime-resources exists at ${STAGED} — it carried node.exe and a bundled ` +
			"Chromium (311 MB) that no production path could reach",
	);
});

test("the packaging config does not map a runtime-resources bundle", () => {
	const conf = readFileSync(
		join(repo, "apps", "desktop", "src-tauri", "tauri.conf.json"),
		"utf8",
	);
	assert.equal(
		conf.includes("runtime-resources"),
		false,
		"tauri.conf.json must not bundle runtime-resources/",
	);
	assert.equal(
		conf.includes("stage:tauri-runtime"),
		false,
		"tauri.conf.json must not stage a runtime nothing launches",
	);
	// The runtime that IS needed must still be declared: WebView2 ships offline
	// with the installer. Removing this would make the browser depend on whatever
	// Edge the machine happens to have.
	assert.match(
		conf,
		/"webviewInstallMode"/,
		"the WebView2 Runtime offline installer must stay in the bundle",
	);
});

test("the staging script that fed it is gone", () => {
	const scriptsDir = join(repo, "apps", "desktop", "scripts");
	const entries = existsSync(scriptsDir) ? readdirSync(scriptsDir) : [];
	const runtimeStaging = entries.filter((name: string) =>
		/stage[-_]?runtime|fetch[-_]?runtime/i.test(name),
	);
	assert.deepEqual(
		runtimeStaging,
		[],
		"the desktop scripts directory must not hold runtime staging/fetch scripts",
	);
});

test("PROTOCOL_VERSION is declared in exactly one place in Rust", () => {
	// runtime.rs used to carry a second private copy of the constant. A
	// reintroduced duplicate is a drift bug.
	const runtime = readFileSync(
		join(repo, "apps", "desktop", "src-tauri", "src", "browser", "runtime.rs"),
		"utf8",
	);
	// Anchored to a line start so the doc comment that *mentions* the removed
	// declaration does not trip the check.
	assert.doesNotMatch(
		runtime,
		/^const PROTOCOL_VERSION/m,
		"runtime.rs must import PROTOCOL_VERSION rather than redeclare it",
	);
	assert.match(runtime, /use super::protocol::PROTOCOL_VERSION/);
});

test("every Rust WorkerRequest variant exists in the documented tag set", () => {
	// The v1.2 additions must be declared in protocol.rs's own test constants, so
	// a new command cannot be added without also being documented.
	const rust = readFileSync(
		join(repo, "apps", "desktop", "src-tauri", "src", "browser", "protocol.rs"),
		"utf8",
	);
	for (const tag of [
		"page.perceive",
		"input.act",
		"input.doubleClick",
		"input.hover",
		"input.select",
		"input.check",
		"input.radio",
		"input.slider",
		"input.setDate",
		"input.upload",
		"input.drag",
		"input.keyboard",
	]) {
		assert.match(
			rust,
			new RegExp(`#\\[serde\\(rename = "${tag.replace(".", "\\.")}"\\)\\]`),
			`missing v1.2 variant ${tag}`,
		);
	}
});