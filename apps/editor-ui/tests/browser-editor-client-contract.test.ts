import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const client = readFileSync(
	"src/features/browser-agent/browser-agent-client.ts",
	"utf8",
);
const shell = readFileSync("../desktop/src-tauri/src/lib.rs", "utf8");
const importCommand = "octavius_browser_import_download";
const timelineCommand = "octavius_browser_add_to_timeline";

test("browser downloads enter native media and timeline authority", () => {
	assert.match(client, new RegExp(importCommand));
	assert.match(client, new RegExp(timelineCommand));
	assert.match(shell, /fn octavius_browser_import_download/);
	assert.match(shell, /fn octavius_browser_add_to_timeline/);
	assert.match(shell, /commit_external_drop/);
	assert.match(shell, /expected_revision/);
});

test("owned chromium is fail-closed with provenance", () => {
	const runtime = readFileSync(
		"../desktop/src-tauri/src/browser/runtime.rs",
		"utf8",
	);
	assert.match(runtime, /chromium::resolve/);
	assert.match(runtime, /BROWSER_RUNTIME_UNAVAILABLE/);
	assert.match(shell, /browser_asset_provenance/);
	assert.match(runtime, /download_source_url/);
	assert.doesNotMatch(runtime, /msedge\.exe/);
	assert.doesNotMatch(runtime, /Google\\Chrome/);
});

test("floating browser workspace is mounted in the editor", () => {
	const editor = readFileSync("src/features/editor/editor.tsx", "utf8");
	assert.match(editor, /BrowserAgentWindow/);
	const windowUi = readFileSync(
		"src/features/browser-agent/browser-agent-window.tsx",
		"utf8",
	);
	assert.match(windowUi, /Take Control/);
	assert.match(windowUi, /Resume Agent/);
	assert.match(windowUi, /untrusted web content/);
});
