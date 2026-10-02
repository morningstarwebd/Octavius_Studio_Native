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
	// Phase 1 (C11) replaced the flat `cdp.mjs` with the `cdp/` directory holding
	// `transport.mjs` and `targets.mjs`. The guard walks recursively, so the
	// nested copies must be staged too — a release that shipped the new worker
	// without `cdp/transport.mjs` would fail at runtime with a missing module.
	for (const f of [
		"index.mjs",
		"adapter.mjs",
		"observe.mjs",
		join("cdp", "transport.mjs"),
		join("cdp", "targets.mjs"),
	]) {
		assert.ok(existsSync(join(SRC, f)), `source is missing ${f}`);
		assert.ok(existsSync(join(STAGED, f)), `staged is missing ${f}`);
	}
	// The replaced file must be gone from both trees, or the deletion was partial.
	assert.ok(!existsSync(join(SRC, "cdp.mjs")), "source still has the replaced cdp.mjs");
	assert.ok(!existsSync(join(STAGED, "cdp.mjs")), "staged still has cdp.mjs");
});

test("the source and staged trees have the same file set", () => {
	// A file present in one tree and absent in the other is drift the
	// byte-comparison below cannot see, because it only walks the source.
	const rel = (base: string) => walk(base).map((f) => relative(base, f)).sort();
	assert.deepEqual(rel(STAGED), rel(SRC), "the two worker trees hold different files");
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
	// Read BOTH constants and compare them to each other. The previous version
	// hardcoded "1.1" on each side, so bumping the version in one file and
	// forgetting the other still passed — the assertion was the same string
	// written twice, not a cross-file check.
	const index = readFileSync(join(SRC, "index.mjs"), "utf8");
	const rust = readFileSync(
		join(repo, "apps", "desktop", "src-tauri", "src", "browser", "protocol.rs"),
		"utf8",
	);
	const workerVersion = /const protocolVersion\s*=\s*["']([^"']+)["']/.exec(
		index,
	)?.[1];
	const rustVersion = /PROTOCOL_VERSION:\s*&str\s*=\s*"([^"]+)"/.exec(rust)?.[1];
	assert.ok(workerVersion, "worker protocolVersion literal not found in index.mjs");
	assert.ok(rustVersion, "PROTOCOL_VERSION literal not found in protocol.rs");
	assert.equal(
		workerVersion,
		rustVersion,
		"worker protocolVersion must match PROTOCOL_VERSION in protocol.rs",
	);
});

test("PROTOCOL_VERSION is declared in exactly one place in Rust", () => {
	// runtime.rs used to carry a second private copy of the constant. Phase 0
	// (C5) deleted it; a reintroduced duplicate is a drift bug.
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
	// The v1.2 additions must be declared in protocol.rs's own test constants,
	// so a new command cannot be added without also being documented.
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
