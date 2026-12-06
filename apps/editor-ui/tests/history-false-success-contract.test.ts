/**
 * history-false-success-contract.test.ts — Color History actions (PN-6/PN-7):
 * the version inspector invented change counts, and Cherry-pick /
 * Delete-branch buttons only showed notices describing themselves while
 * refresh failures masqueraded as an empty project. These source
 * contracts pin the honest behavior (repo contract-test style).
 */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const modal = readFileSync(
	"src/features/editor/history/history-workspace-modal.tsx",
	"utf8",
);
const client = readFileSync(
	"src/features/editor/bridge/native-vcs-client.ts",
	"utf8",
);
const navbar = readFileSync("src/features/editor/navbar.tsx", "utf8");
const saveDialog = readFileSync(
	"src/features/editor/history/save-version-dialog.tsx",
	"utf8",
);

test("inspector never invents change counts, dates, or descriptions", () => {
	for (const invented of [
		"clips_added || 0) || 3",
		"effects_changed || 2",
		"keyframes_changed || 4",
		"captions_changed || 1",
		"<span>Audio 1</span>",
		"<span>Masks 1</span>",
		"<span>Media 3</span>",
		"CAPTION MEIN",
		"Mar 23, 2026, 3:20 PM",
		"Applied color grade, adjusted contrast and saturation",
		"Incremental project snapshot.",
		"1h 30m ago",
		"cartesia_audio_2026-03-23",
	]) {
		assert.equal(modal.includes(invented), false, `fabrication remains: ${invented}`);
	}
	assert.equal(navbar.includes("cartesia_audio_2026-03-23"), false);
	assert.match(modal, /Unknown date/);
	assert.match(modal, /No description recorded for this version\./);
	assert.match(modal, /No thumbnail/);
});

test("cherry-pick is wired to the native delta path, not a notice-only stub", () => {
	assert.equal(
		modal.includes("Cherry-pick applies selected commit onto active branch."),
		false,
		"notice-only cherry-pick stub remains",
	);
	assert.match(modal, /onClick=\{\(\) => void handleCherryPick\(\)\}/);
	assert.match(client, /octavius_vcs_cherry_pick/);
	assert.match(client, /async cherryPick\(/);
});

test("branch deletion is honestly unavailable instead of a fake action", () => {
	assert.equal(
		modal.includes("Branch deletion requires selecting an unreferenced branch."),
		false,
		"notice-only delete stub remains",
	);
	assert.match(modal, /Branch deletion is not available yet/);
	assert.match(modal, /disabled\s*\n\s*className="h-8 w-8 rounded-lg border border-red-500\/40/);
});

test("refresh failures surface as an alert, never as an empty project", () => {
	assert.match(modal, /role="alert"/);
	assert.match(modal, /Could not load version history:/);
	assert.match(modal, /setLoadError\(/);
});

test("unavailable-off-shell actions say so instead of going silent", () => {
	assert.match(modal, /Restore is unavailable outside the desktop app\./);
	assert.match(modal, /Rollback is unavailable outside the desktop app\./);
	assert.match(modal, /Branch switching is unavailable outside the desktop app\./);
	assert.match(saveDialog, /Version saving is unavailable outside the desktop app\./);
});
