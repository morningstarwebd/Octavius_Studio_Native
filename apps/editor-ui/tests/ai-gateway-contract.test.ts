import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

// Phase 1 (AI Gateway foundation) invariants. Agent X traffic still uses the
// old path at this stage — these tests lock the native boundary so the
// transport swap (Phase 2) cannot silently widen secret access.
const shell = readFileSync("../desktop/src-tauri/src/lib.rs", "utf8");
const gateway = readFileSync("../desktop/src-tauri/src/ai/gateway.rs", "utf8");
const credentials = readFileSync(
	"../desktop/src-tauri/src/ai/credentials.rs",
	"utf8",
);
const workerSpawn = readFileSync(
	"../desktop/src-tauri/src/browser/runtime.rs",
	"utf8",
);

test("AI gateway commands are registered and retrieval is impossible", () => {
	for (const command of [
		"octavius_ai_status",
		"octavius_ai_configure",
		"octavius_ai_clear",
		"octavius_ai_generate",
		"octavius_ai_stream",
		"octavius_ai_cancel",
		"octavius_ai_discover",
		"octavius_ai_test",
	])
		assert.match(shell, new RegExp(command));
	assert.doesNotMatch(shell, /octavius_ai_get_key/);
	assert.doesNotMatch(gateway, /get_password/);
});

test("gateway attaches secrets only at the transport boundary", () => {
	assert.match(gateway, /bearer_auth/);
	assert.match(gateway, /redact_secrets/);
	assert.match(credentials, /Zeroizing/);
	assert.match(credentials, /keyring::Entry/);
	assert.doesNotMatch(credentials, /apiKey/);
});

test("browser worker environment remains secret-free", () => {
	assert.match(workerSpawn, /env_clear/);
	assert.doesNotMatch(workerSpawn, /API_KEY/);
});
