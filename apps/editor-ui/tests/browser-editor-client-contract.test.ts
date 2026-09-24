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
