/**
 * TXT-047 — native sync freshness wiring (verification).
 *
 * Pins the chain that keeps the paused native monitor fresh:
 * editor subscribes to project-changed revisions and forwards them
 * to the revision refresher; the scrubber dedups only on known
 * (rev>0) identical requests. The TXT-035 stale-frame case is
 * explained by fixture method (raw localStorage seed bypasses the
 * dispatch facade / Rust authority), not by this chain.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const read = (rel: string) =>
	readFileSync(new URL(`../src/features/editor/${rel}`, import.meta.url), "utf8");

test("editor wires project-changed revisions into the paused refresher", () => {
	const editor = read("editor.tsx");
	assert.ok(editor.includes("installNativeRevisionMirror()"), "revision mirror installed");
	assert.ok(
		editor.includes("noteNativeProjectRevision(payload.changed)"),
		"mirror payload reaches the revision refresher",
	);
});

test("scrubber dedup requires a known revision (rev > 0)", () => {
	const scrub = read("player/native-preview-scrub.ts");
	assert.ok(scrub.includes("rev > 0"), "dedup gated on known revision");
	assert.ok(scrub.includes("lastRequested"), "latest-value dedup key present");
});

test("revision refresher dedups only already-rendered revisions (pinned design)", async () => {
	const mod = await import("../src/features/editor/player/native-preview-revision");
	(mod as any).__resetRevisionRefreshForTests();
	const issued: any[] = [];
	mod.noteNativeProjectRevision(["clips"], (o: any) => issued.push({ ...o }), () => 7);
	assert.equal(issued.length, 1, "leading edge issues");
	assert.equal(issued[0].rev, 7);
	await new Promise((r) => setTimeout(r, mod.REVISION_REFRESH_DEBOUNCE_MS + 80));
	assert.equal(issued.length, 1, "trailing dedups already-rendered revision (pinned TXT-036-era contract)");
	(mod as any).__resetRevisionRefreshForTests();
});
