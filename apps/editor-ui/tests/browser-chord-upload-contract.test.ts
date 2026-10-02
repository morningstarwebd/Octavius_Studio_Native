// C33 - the keyboard fence, and the upload policy route.
//
// Both are contract tests rather than behavioural ones, because both properties
// are *about the boundary* and neither can be observed from inside a fake browser:
//
//   - The chord allowlist exists so a compromised caller that can write to the
//     worker's stdin cannot synthesise a key the tool layer never offered
//     (`runtime.rs:10-12`). The worker-side copy is defence in depth against the
//     Rust fence, and the two are asserted equal by
//     `services/browser-agent-runtime/test/actions-act-chords.test.mjs`.
//
//   - `browser_upload` reads the local filesystem, which no other browser tool
//     does. Its safety therefore has ONE implementation - `upload_policy.rs` -
//     and the failure mode to guard against is a second, more permissive one
//     appearing anywhere else.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const toolsSource = readFileSync(
	new URL("../src/features/editor/ai/tools/browser-tools.ts", import.meta.url),
	"utf8",
);
const capabilityMap = readFileSync(
	new URL("../src/features/editor/ai/capability-map.ts", import.meta.url),
	"utf8",
);
const clientSource = readFileSync(
	new URL("../src/features/browser-agent/browser-agent-client.ts", import.meta.url),
	"utf8",
);
const uploadPolicy = readFileSync(
	new URL(
		"../../../apps/desktop/src-tauri/src/browser/upload_policy.rs",
		import.meta.url,
	),
	"utf8",
);
const pathPolicy = readFileSync(
	new URL("../../../apps/desktop/src-tauri/src/browser/path_policy.rs", import.meta.url),
	"utf8",
);

/**
 * Strip Rust comments.
 *
 * `upload_policy.rs` *names* `validate_download` in its module doc precisely to
 * explain why it does not use it. A substring scan over the raw source therefore
 * reports a delegation that does not exist, and a test that cries wolf gets
 * deleted rather than fixed.
 */
const rustCode = (source: string): string =>
	source.replace(/\/\*[\s\S]*?\*\//g, " ").replace(/(^|[^:])\/\/.*$/gm, "$1");

/**
 * Join a tool's description back into one string.
 *
 * The descriptions are written as concatenations of quoted fragments, sometimes
 * starting with a template literal so they can interpolate `REF_LIFECYCLE`. Both
 * forms are handled; a regex that only understood one of them silently reported
 * an empty description and every assertion below would have been about "".
 */
const describeOf = (source: string, tool: string): string => {
	const start = source.indexOf(`${tool}: tool({`);
	assert.notEqual(start, -1, `${tool} was not found`);
	const descriptionAt = source.indexOf("description:", start);
	assert.notEqual(descriptionAt, -1, `${tool} has no description`);
	const body = source.slice(descriptionAt + "description:".length, descriptionAt + 1400);
	// Take everything up to the closing `,` that precedes `inputSchema`.
	const end = body.indexOf("inputSchema");
	const fragments = body.slice(0, end === -1 ? body.length : end);
	return fragments
		.replace(/`/g, '"')
		.replace(/\$\{REF_LIFECYCLE\}/g, "ref lifecycle")
		.replace(/"\s*\+\s*\n?\s*"/g, "")
		.replace(/^[\s"]+|[\s",]+$/g, "")
		.replace(/\s+/g, " ");
};

// --- the keyboard fence -------------------------------------------------

test("browser_keyboard exists", () => {
	assert.ok(toolsSource.includes("browser_keyboard: tool({"), "browser_keyboard is missing");
});

const keyboardDescription = describeOf(toolsSource, "browser_keyboard");

test("its description states the allowlist is CLOSED", () => {
	// "Here are some allowed keys" reads as a sample. "Closed" is the fact that
	// stops a model trying Ctrl+Shift+P and then guessing at workarounds.
	assert.match(
		keyboardDescription,
		/allowlist is CLOSED/i,
		`description does not say the list is closed: ${keyboardDescription.slice(0, 120)}`,
	);
});

test("its description lists the ALLOWED keys, not just the denied ones", () => {
	for (const key of ["Enter", "Tab", "Escape", "ArrowUp", "Space"]) {
		assert.ok(keyboardDescription.includes(key), `${key} is not in the description`);
	}
	for (const chord of ["Ctrl+V", "Ctrl+Z", "Shift+Tab", "Alt+ArrowLeft"]) {
		assert.ok(keyboardDescription.includes(chord), `${chord} is not in the description`);
	}
	assert.ok(/F1-F12|F1–F12/.test(keyboardDescription), "the function keys are not listed");
});

test("its description names EVERY browser-chrome denial", () => {
	// The half that matters most. A model that does not know Ctrl+T is refused
	// will try it, get `CHORD_DENIED_BROWSER_CHROME`, and have no idea whether to
	// try a variant.
	for (const denied of [
		"Ctrl+W",
		"Ctrl+T",
		"Ctrl+N",
		"Ctrl+Shift+N",
		"Ctrl+Shift+T",
		"Ctrl+L",
		"F5",
	]) {
		assert.ok(
			keyboardDescription.includes(denied),
			`${denied} is not named in the description`,
		);
	}
	assert.match(
		keyboardDescription,
		/REFUSED|denied/i,
		"the description does not say these are refused",
	);
});

test("its description routes the model to the right tool for each denial", () => {
	// "Ctrl+T is refused" is a dead end. "Use browser_new_tab" is an instruction.
	assert.match(keyboardDescription, /browser_new_tab/);
	assert.match(keyboardDescription, /browser_navigate/);
});

test("the spec is a free string, not an enum", () => {
	// Deliberate: an enum would duplicate the allowlist in TypeScript, and a
	// second copy of a security list is a second thing to get wrong. The
	// authoritative fence is Rust's, and this tool is a thin pass-through to it.
	assert.match(toolsSource, /spec:\s*\n?\s*z\s*\n?\s*\.string\(\)/);
	assert.ok(
		!/spec:\s*z\s*\.enum/.test(toolsSource),
		"the spec became an enum, which duplicates the Rust allowlist in TS",
	);
});

test("the Rust fence is the one that decides", () => {
	// `chord_policy.rs` owns the lists. The editor must not hold a second copy it
	// could enforce with.
	assert.ok(uploadPolicy.length > 0, "upload_policy.rs could not be read");
	assert.match(
		readFileSync(
			new URL("../../../apps/desktop/src-tauri/src/browser/chord_policy.rs", import.meta.url),
			"utf8",
		),
		/pub const DENIED_BROWSER_CHROME/,
	);
});

// --- the upload policy --------------------------------------------------

test("browser_upload exists and requires approval", () => {
	// The one genuinely new capability with its own security surface: it reads
	// the local filesystem, which no other browser tool does.
	assert.ok(toolsSource.includes("browser_upload: tool({"), "browser_upload is missing");
	// Whitespace-tolerant on purpose. Biome owns the formatting of
	// `capability-map.ts`, and a regex pinned to `{ id: "browser_upload"` breaks
	// the moment it rewraps the entry onto several lines - a failure that says
	// nothing about the approval flag the assertion is actually about.
	assert.match(
		capabilityMap,
		/id: "browser_upload"[\s\S]{0,800}?approval: true/,
		"browser_upload is not marked approval: true in the capability map",
	);
});

test("browser_upload does not reuse the INBOUND download policy", () => {
	// The two directions have opposite risk profiles. `validate_download` checks
	// that a file coming IN lands somewhere safe; `validate_upload` checks that a
	// file going OUT is one the user meant to send. Reusing the first accepts a
	// file for a purpose it was never sized for, and reports
	// `DOWNLOAD_PATH_REJECTED` for an upload - which is actively misleading.
	assert.match(uploadPolicy, /pub fn validate_upload/);
	assert.ok(
		!/validate_download/.test(toolsSource),
		"the editor routes an upload through the download policy",
	);
	assert.ok(
		!/validate_download/.test(clientSource),
		"the client routes an upload through the download policy",
	);
	assert.ok(
		!/\bvalidate_download\b/.test(rustCode(uploadPolicy)),
		"upload_policy.rs delegates to the download policy",
	);
});

test("upload_policy is genuinely a separate module with its own codes", () => {
	// The two policies must not share an error prefix, or a log line cannot tell
	// a refused download from a refused upload.
	const uploadCodes = new Set(
		[...uploadPolicy.matchAll(/"(UPLOAD_[A-Z_]+)"/g)].map((m) => m[1]),
	);
	assert.ok(uploadCodes.size >= 3, `upload_policy.rs has only ${uploadCodes.size} codes`);
	for (const code of uploadCodes) {
		assert.ok(
			!pathPolicy.includes(code),
			`${code} appears in BOTH policies, so a log cannot tell them apart`,
		);
	}
});

test("the editor does not pre-validate an upload path itself", () => {
	// Rust sets `preValidated` on the command after checking it. If the editor
	// could set that flag, the fence would be a suggestion.
	assert.ok(
		!/preValidated:\s*true/.test(clientSource),
		"the client mints its own pre-validation flag",
	);
	assert.match(
		clientSource,
		/pre-validated by Rust|Rust sets `preValidated`|validated by/,
		"the client does not document who validates the path",
	);
});

test("the worker's upload path refuses anything not pre-validated", () => {
	// Defence in depth, and the reason the editor cannot shortcut the fence: even
	// if the flag were forged, the worker refuses.
	const forms = readFileSync(
		new URL(
			"../../../services/browser-agent-runtime/src/actions/forms.mjs",
			import.meta.url,
		),
		"utf8",
	);
	assert.match(forms, /UPLOAD_NOT_PREVALIDATED/);
	assert.match(forms, /if \(!options\.preValidated\)/);
});

test("the upload description says it is policy-checked, not merely that it exists", () => {
	const description = describeOf(toolsSource, "browser_upload");
	assert.match(description, /allowlist/i);
	assert.match(description, /Rust/);
	assert.match(
		description,
		/safe to download is NOT automatically safe/,
		`the description does not distinguish the outbound list from the inbound one: ${description.slice(0, 200)}`,
	);
});
