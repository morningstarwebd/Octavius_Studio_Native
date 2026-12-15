/**
 * tests/native-preview-revision-contract.test.ts
 *
 * Contract tests for paused-preview freshness: a content edit made while the
 * transport is paused must refresh the native still, or the monitor keeps
 * showing the previous revision's pixels (e.g. removing clip A and adding
 * clip B keeps showing A's first frame).
 *
 * RUN: node --import tsx --test tests/native-preview-revision-contract.test.ts
 */

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import {
	DRAG_PREVIEW_THROTTLE_MS,
	PREVIEW_FAILURE_RETRY_COOLDOWN_MS,
	PREVIEW_FAILURE_RETRY_MS,
	REVISION_REFRESH_DEBOUNCE_MS,
	__resetRevisionRefreshForTests,
	__setFailureRetryIssueForTests,
	noteNativeDragRevision,
	noteNativePreviewRequestFailed,
	noteNativeProjectRevision,
} from "../src/features/editor/player/native-preview-revision";

interface IssuedOpts {
	hardCancel?: boolean;
	reason?: string;
	rev?: number;
	timeMs?: number;
}

const HERE = dirname(fileURLToPath(import.meta.url));
const SRC = join(HERE, "../src/features/editor");

test("the refresher is inert for transport mirrors and empty changes", () => {
	__resetRevisionRefreshForTests();
	assert.doesNotThrow(() => {
		noteNativeProjectRevision([]);
		noteNativeProjectRevision(["ui"]);
		noteNativeProjectRevision(["selection", "zoom"]);
	});
	__resetRevisionRefreshForTests();
});

test("a render-relevant revision schedules without throwing (shell or not)", () => {
	// Outside the shell the refresh is a safe no-op; inside it the scrubber
	// gates on playing/enabled itself. Either way this must never throw into
	// the revision-mirror event path.
	__resetRevisionRefreshForTests();
	assert.doesNotThrow(() => {
		noteNativeProjectRevision(["clips"]);
		noteNativeProjectRevision(["clips", "tracks"]);
	});
	__resetRevisionRefreshForTests();
});

test("the debounce interval is a named, bounded constant", () => {
	assert.ok(
		REVISION_REFRESH_DEBOUNCE_MS >= 50 && REVISION_REFRESH_DEBOUNCE_MS <= 500,
		`debounce must hide edit bursts without feeling laggy (got ${REVISION_REFRESH_DEBOUNCE_MS}ms)`,
	);
});

test("the revision refresh is a real trailing-edge debounce", () => {
	// PREVIEW_FIX 2.2: each new relevant edit must RESET the timer. Static
	// check: the guard must clear the pending timer instead of early-returning
	// while one exists (which would fire for the FIRST edit, not the last).
	const src = readFileSync(
		join(HERE, "../src/features/editor/player/native-preview-revision.ts"),
		"utf8",
	);
	assert.ok(
		src.includes("clearTimeout(revisionRefreshTimer)"),
		"noteNativeProjectRevision must reset the pending timer on each edit",
	);
	assert.ok(
		!src.match(/if \(revisionRefreshTimer !== null\) return;/),
		"must not ignore edits while a timer is pending",
	);
});

test("revision refreshes queue without cancelling the in-flight render", () => {
	// PREVIEW_FIX 2.1/2.3: content revisions at the same playhead pass
	// hardCancel:false; seeks keep the default hard cancel.
	const src = readFileSync(
		join(HERE, "../src/features/editor/player/native-preview-revision.ts"),
		"utf8",
	);
	assert.ok(
		src.includes("hardCancel: false"),
		"revision refreshes must not cancel the in-flight render",
	);
	const scrub = readFileSync(
		join(HERE, "../src/features/editor/player/native-preview-scrub.ts"),
		"utf8",
	);
	assert.ok(
		scrub.includes("opts?.hardCancel ?? true"),
		"seeks must keep hard-cancel as the default",
	);
});

test("the editor wires project revisions into the paused-preview refresher", () => {
	const editor = readFileSync(join(SRC, "editor.tsx"), "utf8");
	assert.ok(
		editor.includes("subscribeNativeProjectChanged"),
		"editor.tsx must subscribe to native project revisions",
	);
	assert.ok(
		editor.includes("noteNativeProjectRevision(payload.changed)"),
		"revisions must reach the paused-preview refresher",
	);
});

test("the revision mirror notifies subscribers without breaking history sync", () => {
	const mirror = readFileSync(
		join(SRC, "bridge/native-revision-mirror.ts"),
		"utf8",
	);
	assert.ok(
		mirror.includes("export function subscribeNativeProjectChanged"),
		"the mirror must expose a revision subscription",
	);
	// Listener failures are contained: a preview-refresh throw must never
	// break the history snapshot refresh below it.
	assert.ok(
		mirror.includes("must never break history sync") ||
			mirror.includes("never break history"),
		"listener errors must be contained away from history sync",
	);
});

// --- Latest-value scheduler behavior (injected issue seam + rev source) ---

function sleep(ms: number): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, ms));
}

test("a single revision issues one leading refresh and the trailing timer dedups it", async () => {
	__resetRevisionRefreshForTests();
	const issued: IssuedOpts[] = [];
	noteNativeProjectRevision(["clips"], (opts) => {
		issued.push({ ...opts });
	}, () => 7);
	// Leading edge: issued synchronously, without cancelling in-flight work.
	assert.equal(issued.length, 1);
	assert.equal(issued[0].hardCancel, false);
	assert.equal(issued[0].rev, 7);
	// Trailing edge fires after the burst — but rev 7 already rendered, so no
	// second issue.
	await sleep(REVISION_REFRESH_DEBOUNCE_MS + 80);
	assert.equal(issued.length, 1, "trailing timer must not re-render an already-rendered revision");
	__resetRevisionRefreshForTests();
});

test("a same-tick burst costs one interactive issue plus one final issue", async () => {
	__resetRevisionRefreshForTests();
	const issued: IssuedOpts[] = [];
	let rev = 0;
	const observe = () => rev;
	// 20 edits in the same millisecond, each advancing the revision (a fast
	// slider drag through the RAF throttle).
	for (let i = 0; i < 20; i += 1) {
		rev += 1;
		noteNativeProjectRevision(["clips"], (opts) => {
			issued.push({ ...opts });
		}, observe);
	}
	// All 20 share one Date.now(): only the leading edge issues.
	assert.equal(issued.length, 1);
	assert.equal(issued[0].reason, "drag");
	// The trailing timer fires once for the newest revision (rev 20).
	await sleep(REVISION_REFRESH_DEBOUNCE_MS + 80);
	assert.equal(issued.length, 2, "burst must end with exactly one final refresh");
	assert.equal(issued[1].reason, "revision");
	assert.equal(issued[1].rev, 20);
	__resetRevisionRefreshForTests();
});

test("same-revision repeats never re-issue", async () => {
	__resetRevisionRefreshForTests();
	const issued: IssuedOpts[] = [];
	const observe = () => 42;
	noteNativeProjectRevision(["clips"], (o) => { issued.push({ ...o }); }, observe);
	noteNativeProjectRevision(["clips"], (o) => { issued.push({ ...o }); }, observe);
	noteNativeProjectRevision(["clips"], (o) => { issued.push({ ...o }); }, observe);
	assert.equal(issued.length, 1);
	await sleep(REVISION_REFRESH_DEBOUNCE_MS + 80);
	assert.equal(issued.length, 1, "trailing timer must dedup an already-rendered revision");
	__resetRevisionRefreshForTests();
});

test("an unknown revision disables dedup but keeps the throttle", async () => {
	__resetRevisionRefreshForTests();
	const issued: IssuedOpts[] = [];
	const observe = () => 0;
	noteNativeProjectRevision(["clips"], (o) => { issued.push({ ...o }); }, observe);
	assert.equal(issued.length, 1, "leading edge still issues when the revision is unknown");
	await sleep(REVISION_REFRESH_DEBOUNCE_MS + 80);
	assert.equal(issued.length, 2, "trailing timer must fire when it cannot prove the state rendered");
	__resetRevisionRefreshForTests();
});

test("the drag entry shares the adaptive policy (no dead throttle path)", () => {
	__resetRevisionRefreshForTests();
	const issued: IssuedOpts[] = [];
	noteNativeDragRevision(["clips"], (o) => { issued.push({ ...o }); });
	assert.equal(issued.length, 1, "drag samples must issue through the shared scheduler");
	assert.equal(issued[0].hardCancel, false);
	__resetRevisionRefreshForTests();
});

test("the throttle interval is a named, bounded constant", () => {
	assert.ok(
		DRAG_PREVIEW_THROTTLE_MS >= 20 && DRAG_PREVIEW_THROTTLE_MS <= 45,
		`interactive throttle must target ~30 preview updates/second (got ${DRAG_PREVIEW_THROTTLE_MS}ms)`,
	);
});

test("a failed same-playhead request retries once while idle, then stops", async () => {
	__resetRevisionRefreshForTests();
	const issued: IssuedOpts[] = [];
	__setFailureRetryIssueForTests((o) => { issued.push({ ...o }); });

	noteNativePreviewRequestFailed("revision");
	assert.equal(issued.length, 0, "the retry is delayed, not immediate");
	await sleep(PREVIEW_FAILURE_RETRY_MS + 120);
	assert.equal(issued.length, 1, "one bounded retry must fire while idle");
	assert.equal(issued[0].hardCancel, false);
	assert.equal(issued[0].reason, "revision");

	// A second failure inside the cooldown arms nothing.
	noteNativePreviewRequestFailed("revision");
	await sleep(PREVIEW_FAILURE_RETRY_MS + 120);
	assert.equal(issued.length, 1, "a retry must never schedule another retry");
	__resetRevisionRefreshForTests();
});

test("failed seeks/transports without a position never retry (the playhead may have moved on)", async () => {
	__resetRevisionRefreshForTests();
	const issued: IssuedOpts[] = [];
	__setFailureRetryIssueForTests((o) => { issued.push({ ...o }); });

	noteNativePreviewRequestFailed("seek");
	noteNativePreviewRequestFailed("transport");
	await sleep(PREVIEW_FAILURE_RETRY_MS + 120);
	assert.equal(issued.length, 0, "stale positions must never re-render");
	__resetRevisionRefreshForTests();
});

test("PLAY-001B: a failed transport/seek retries once at its failed position", async () => {
	__resetRevisionRefreshForTests();
	const issued: IssuedOpts[] = [];
	__setFailureRetryIssueForTests((o) => { issued.push({ ...o }); });

	noteNativePreviewRequestFailed("transport", 4321);
	await sleep(PREVIEW_FAILURE_RETRY_MS + 120);
	assert.equal(issued.length, 1, "a dropped paused still must be retried");
	assert.equal(issued[0].reason, "transport");
	assert.equal(issued[0].timeMs, 4321, "retry targets the failed position, not wherever the ref drifted");
	assert.equal(issued[0].hardCancel, false);
	__resetRevisionRefreshForTests();
});

test("the retry cooldown is a named, bounded constant", () => {
	assert.ok(
		PREVIEW_FAILURE_RETRY_COOLDOWN_MS >= 1000,
		`cooldown must stop retry loops (got ${PREVIEW_FAILURE_RETRY_COOLDOWN_MS}ms)`,
	);
});
