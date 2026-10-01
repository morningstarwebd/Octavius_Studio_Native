import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { existsSync, readFileSync, readdirSync, statSync, writeFileSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, relative } from "node:path";
import { test } from "node:test";
/**
 * agent-x-runtime-drift.test.ts — locked plan 10 §F10 (Phase 4).
 *
 * The browser worker exists in TWO copies: the source under
 * `services/browser-agent-runtime/src` and the staged copy the desktop app
 * actually ships. They already drifted once, so a release could ship a worker
 * that does not match the code it was tested against.
 *
 * The staging script now hashes both trees and fails the build on drift. This
 * test proves the comparison itself is correct — it is the guard on the guard.
 */
const repo = process.cwd().replace(/[\\/]apps[\\/]editor-ui$/, "");
const SRC = join(repo, "services", "browser-agent-runtime", "src");
const STAGED = join(
	repo,
	"apps",
	"desktop",
	"src-tauri",
	"runtime-resources",
	"browser-agent-runtime",
	"src",
);

function walk(dir: string, out: string[] = []): string[] {
	if (!existsSync(dir)) return out;
	for (const entry of readdirSync(dir)) {
		const full = join(dir, entry);
		if (statSync(full).isDirectory()) walk(full, out);
		else out.push(full);
	}
	return out;
}

function sha256(file: string): string {
	return createHash("sha256").update(readFileSync(file)).digest("hex");
}

test("both worker copies exist (the duplicate is real, not hypothetical)", () => {
	assert.ok(existsSync(SRC), `missing source worker: ${SRC}`);
	assert.ok(existsSync(STAGED), `missing staged worker: ${STAGED}`);
	for (const f of ["index.mjs", "adapter.mjs", "cdp.mjs", "observe.mjs"]) {
		assert.ok(existsSync(join(SRC, f)), `source is missing ${f}`);
		assert.ok(existsSync(join(STAGED, f)), `staged is missing ${f}`);
	}
});

test("the staged worker is byte-identical to the source today", () => {
	for (const file of walk(SRC)) {
		const rel = relative(SRC, file);
		const stagedFile = join(STAGED, rel);
		assert.ok(existsSync(stagedFile), `staged copy is missing ${rel}`);
		assert.equal(
			sha256(stagedFile),
			sha256(file),
			`${rel} has drifted between source and staged copy — re-run stage-tauri-runtime.mjs`,
		);
	}
});

test("neither copy carries an orphan file with no source", () => {
	for (const file of walk(STAGED)) {
		const rel = relative(STAGED, file);
		assert.ok(
			existsSync(join(SRC, rel)),
			`staged file ${rel} has no counterpart in the source tree`,
		);
	}
});

test("the drift detector actually detects drift", () => {
	// Negative control: prove the hash comparison is not vacuously true.
	const dir = mkdtempSync(join(tmpdir(), "oct-drift-"));
	const a = join(dir, "a.mjs");
	const b = join(dir, "b.mjs");
	writeFileSync(a, "export const x = 1;\n");
	writeFileSync(b, "export const x = 1;\n");
	assert.equal(sha256(a), sha256(b), "identical content hashes equal");
	writeFileSync(b, "export const x = 2;\n");
	assert.notEqual(sha256(a), sha256(b), "a one-byte change must be detected");
});

test("the staging script ships a drift guard", () => {
	const script = readFileSync(
		join(repo, "apps", "desktop", "scripts", "stage-tauri-runtime.mjs"),
		"utf8",
	);
	assert.match(script, /sha256/, "must hash both trees");
	assert.match(script, /findRuntimeDrift/, "must expose the comparison");
	assert.match(
		script,
		/OCTAVIUS_REQUIRE_RUNTIME_SYNC/,
		"build mode must be able to turn drift into a hard failure",
	);
	assert.match(script, /throw new Error\(/, "drift must fail the build");
});

test("the worker advertises the protocol version Rust expects", () => {
	const index = readFileSync(join(SRC, "index.mjs"), "utf8");
	assert.match(
		index,
		/protocolVersion\s*=\s*["']1\.1["']/,
		"worker protocolVersion must match PROTOCOL_VERSION in protocol.rs",
	);
	const rust = readFileSync(
		join(repo, "apps", "desktop", "src-tauri", "src", "browser", "protocol.rs"),
		"utf8",
	);
	assert.match(rust, /PROTOCOL_VERSION: &str = "1\.1"/);
});
