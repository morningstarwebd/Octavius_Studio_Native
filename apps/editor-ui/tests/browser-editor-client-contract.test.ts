import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

/** Module roots are thin; the bodies live in per-concern submodules. */
const readTree = (dir: string): string =>
	readdirSync(dir, { recursive: true, encoding: "utf8" })
		.filter((file) => file.endsWith(".rs"))
		.sort()
		.map((file) => readFileSync(join(dir, file), "utf8"))
		.join("\n");

const client = readFileSync(
	"src/features/browser-agent/browser-agent-client.ts",
	"utf8",
);
const shell = [
	readFileSync("../desktop/src-tauri/src/lib.rs", "utf8"),
	readFileSync("../desktop/src-tauri/src/app.rs", "utf8"),
	readTree("../desktop/src-tauri/src/commands"),
].join("\n");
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

test("the embedded browser is fail-closed, and downloads carry provenance", () => {
	const runtime = `${readFileSync("../desktop/src-tauri/src/browser/runtime.rs", "utf8")}\n${readTree("../desktop/src-tauri/src/browser/runtime")}`;
	const host = `${readFileSync("../desktop/src-tauri/src/browser/host.rs", "utf8")}\n${readTree("../desktop/src-tauri/src/browser/host")}`;

	// This used to assert `chromium::resolve` and `BROWSER_RUNTIME_UNAVAILABLE`
	// — i.e. that the *bundled Chromium* was resolved fail-closed. There is no
	// bundled Chromium and no resolution step any more, so the property is
	// restated where it now lives: the WebView2 runtime has one fail-closed
	// discriminator, and it is a distinct code because it cannot clear by
	// retrying.
	assert.match(
		host,
		/HOST_RUNTIME_BROKEN/,
		"the WebView2 runtime failure must have its own non-retryable code",
	);
	assert.match(
		host,
		/fn runtime_version\(\)/,
		"a pure loader query must exist so 'runtime broken' is distinguishable from 'our call is wrong'",
	);
	assert.doesNotMatch(
		host,
		/fn launch|Command::new/,
		"the host must never spawn a browser process",
	);

	// Provenance is unaffected by the transport change and must survive it.
	assert.match(shell, /browser_asset_provenance/);
	assert.match(runtime, /download_source_url/);

	// No silent fallback to whatever browser the machine happens to have. This
	// is the half that outlives the runtime change.
	for (const forbidden of [
		/msedge\.exe/i,
		/Google\\Chrome/,
		/chromium::resolve/,
	]) {
		assert.doesNotMatch(
			runtime,
			forbidden,
			`a system-browser reference reappeared in runtime.rs: ${forbidden}`,
		);
	}
});

test("floating browser workspace is mounted in the editor", () => {
	const editor = readFileSync("src/features/editor/editor.tsx", "utf8");
	assert.match(editor, /BrowserAgentWindow/);
	const windowUi = readFileSync(
		"src/features/browser-agent/browser-agent-window.tsx",
		"utf8",
	);
	// Surface-only contract: no Take Control / Resume Agent buttons in the
	// panel. Takeover is automatic (native input hooks promote the human on
	// real Chromium input) and agent-driven (browser_take_control /
	// browser_resume tools + browserService). The panel must not duplicate
	// browser-adjacent controls around the native surface.
	assert.doesNotMatch(windowUi, /Take Control/);
	assert.doesNotMatch(windowUi, /Resume Agent/);
	assert.match(windowUi, /never renders screenshots or a fake DOM/);
});
