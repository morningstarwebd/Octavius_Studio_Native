/**
 * tests/native-migration-authority-contract.test.ts
 *
 * Phase 0C — legacy-media migration must be AUTHORITATIVE, not a local mirror.
 *
 * WHY THIS TEST EXISTS
 * --------------------
 * `bridge/native-migration.ts` originally wrote both of its updates with
 * `engineStore.dispatch`. That is the local mirror only. The clip
 * `details.src` rewrite — the single most important line in the file, the one
 * that tells the renderer a clip's media is a native path instead of an
 * unopenable `blob:` URL — never reached the Rust store, which is the component
 * that has to resolve that path. The project *looked* migrated in the UI while
 * the renderer still read `blob:`, i.e. a black clip: precisely the failure
 * Phase 0 exists to eliminate, reintroduced by Phase 0 itself.
 *
 * Nothing failed loudly. The migration reported success. So this is asserted
 * structurally, the same way the repo guards its other silent-failure
 * invariants.
 *
 * THE CONTRACT
 *   1. every project-state write in the migration goes through
 *      `dispatchEditorCommand`, never `engineStore.dispatch`;
 *   2. the native outcome is awaited, and a `false` is recorded as a named skip
 *      rather than counted as a migration;
 *   3. the fresh-upload path adopts the native import's media id, so the file
 *      does not exist twice in the media library;
 *   4. the facade is genuinely used by both callers (guards against the
 *      import being deleted and the call silently becoming a no-op).
 *
 * RUN: node --import tsx --test tests/native-migration-authority-contract.test.ts
 */

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

const here = join(import.meta.dirname ?? ".", "..");

function read(rel: string): string {
	return readFileSync(join(here, rel), "utf8");
}

/** Strip comments so prose about a symbol cannot satisfy a code assertion. */
function code(src: string): string {
	return src
		.replace(/\/\*[\s\S]*?\*\//g, "")
		.replace(/(^|[^:])\/\/.*$/gm, "$1");
}

const MIGRATION = "src/features/editor/bridge/native-migration.ts";
const UPLOAD_STORE = "src/store/upload-store.ts";

test("the migration never writes project state straight into the local store", () => {
	const src = code(read(MIGRATION));
	assert.ok(
		!src.includes("engineStore.dispatch("),
		`${MIGRATION} must not call engineStore.dispatch — that is the local mirror ` +
			`only, so a migrated clip src would never reach the renderer. Use ` +
			`dispatchEditorCommand.`,
	);
});

test("both migration writes go through the dispatch facade", () => {
	const src = code(read(MIGRATION));
	assert.ok(
		src.includes("dispatchEditorCommand("),
		`${MIGRATION} must route its writes through dispatchEditorCommand`,
	);
	// The two writes that matter: the upload row's stored path, and the clip's
	// src. Both must be facade calls, not just "the file imports the facade".
	for (const factory of ["updateUpload(", "updateDetails("]) {
		assert.ok(
			src.includes(`dispatchEditorCommand(\n\t\t\t\t${factory}`) ||
				src.includes(`dispatchEditorCommand(${factory}`),
			`${MIGRATION} must send ${factory} through the facade`,
		);
	}
});

test("a rejected native dispatch is a named skip, not a silent success", () => {
	const src = code(read(MIGRATION));
	// The failure mode this closes: the local leg succeeds, the native leg
	// fails, and the code counts the row as migrated anyway.
	assert.ok(
		src.includes("native-dispatch-rejected"),
		`${MIGRATION} must name a rejected native dispatch as a skip reason`,
	);
	const rejections = src.split("native-dispatch-rejected").length - 1;
	assert.ok(
		rejections >= 2,
		`${MIGRATION} must check the native outcome for BOTH writes (found ${rejections} ` +
			`check site(s)); an unchecked local-only write looks migrated but is not`,
	);
	assert.ok(
		/committed\s*===\s*false/.test(src),
		`${MIGRATION} must treat a false native outcome as a failure`,
	);
});

test("the migration imports the facade it depends on", () => {
	const src = read(MIGRATION);
	assert.ok(
		/from "\.\/dispatch-facade"/.test(src),
		`${MIGRATION} must import dispatchEditorCommand from ./dispatch-facade`,
	);
});

test("a fresh upload adopts the native import's media id (no duplicate row)", () => {
	const src = code(read(UPLOAD_STORE));
	// The native command is the only writer of media identity now — the browser
	// pipeline that minted a competing local id is gone, so the upload row must
	// take the import's id verbatim rather than invent its own.
	assert.ok(
		src.includes("const nativeAssetId = imported.id"),
		`${UPLOAD_STORE} must adopt the native import's id as the single media identity`,
	);
	assert.ok(
		!src.includes("result.assetId"),
		`${UPLOAD_STORE} must not reference a pipeline asset id — the browser ` +
			`import pipeline no longer exists, so any reference is a dead branch`,
	);
	// Both the media asset and its upload row must use the shared id, otherwise
	// the file still appears twice.
	const idUses = src.split("id: nativeAssetId").length - 1;
	assert.ok(
		idUses >= 2,
		`${UPLOAD_STORE} must use the shared id for BOTH the media asset and the ` +
			`upload row (found ${idUses} use(s))`,
	);
});

test("the fresh-upload path routes its project-state writes through the facade", () => {
	const src = code(read(UPLOAD_STORE));
	// The import block specifically: the media asset and the upload row. Both are
	// project state that must survive a reload, so both need the native leg.
	for (const factory of ["addMediaAssetCmd(", "addUploadCmd("]) {
		assert.ok(
			src.includes(`dispatchEditorCommand(${factory}`),
			`${UPLOAD_STORE} must send ${factory} through the facade — a local-only ` +
				`write here leaves the media library empty after a reload`,
		);
	}
});
