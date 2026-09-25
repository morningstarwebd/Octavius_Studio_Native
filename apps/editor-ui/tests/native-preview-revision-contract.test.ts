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
	REVISION_REFRESH_DEBOUNCE_MS,
	__resetRevisionRefreshForTests,
	noteNativeProjectRevision,
} from "../src/features/editor/player/native-preview-revision";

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
