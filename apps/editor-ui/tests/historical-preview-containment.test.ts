/** Stage 1 VCS Preview containment. */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import {
	HISTORICAL_PREVIEW_AVAILABLE,
	requestHistoricalPreview,
} from "../src/features/editor/history/historical-preview";

const ROOT = join(process.cwd(), "src", "features", "editor");

test("historical preview action is gated until the isolated renderer exists", () => {
	assert.equal(HISTORICAL_PREVIEW_AVAILABLE, false);
});

test("gated preview performs no native read and no editor mutation", async () => {
	let previewCalls = 0;
	const notes: string[] = [];
	const result = await requestHistoricalPreview("version-04", {
		previewVersion: async () => {
			previewCalls++;
			return { id: "historical" };
		},
		notify: (message) => notes.push(message),
	});
	assert.deepEqual(result, { kind: "unavailable" });
	assert.equal(previewCalls, 0);
	assert.equal(notes.length, 1);
});

test("handlePreview no longer hydrates the live store", () => {
	const src = readFileSync(
		join(ROOT, "history", "history-workspace-modal.tsx"),
		"utf8",
	);
	const start = src.indexOf("const handlePreview");
	const end = src.indexOf("// Create Milestone action", start);
	assert.ok(start >= 0 && end > start, "handlePreview block not found");
	const block = src.slice(start, end);
	assert.match(block, /requestHistoricalPreview/);
	assert.doesNotMatch(block, /hydrateFromNativeProject/);
	assert.doesNotMatch(block, /LOAD_PROJECT|resetHistory|syncStoreTruthToNativeClock|markNativeAudioStale/);
});

test("restore, rollback and switch branch keep their authoritative workflow", () => {
	const src = readFileSync(
		join(ROOT, "history", "history-workspace-modal.tsx"),
		"utf8",
	);
	for (const name of ["handleRestore", "handleRollback", "handleSwitchBranch"]) {
		const start = src.indexOf(`const ${name}`);
		assert.ok(start >= 0, `${name} missing`);
		const end = src.indexOf("\n  };", start);
		const block = src.slice(start, end);
		assert.match(block, /hydrateFromNativeProject/, `${name} must still hydrate`);
	}
});
