import assert from "node:assert/strict";
import { test } from "node:test";

import {
	decideAdoption,
	indexRegisteredAssets,
	isInsideProjectAssets,
	rowSourcePath,
} from "../src/features/editor/bridge/media-reconciliation";

/**
 * Linked-media reconciliation idempotency (F3 audit, 2026-12-04).
 *
 * Runtime evidence: a 2.3 GiB linked source (never copied into project
 * storage) was re-imported on every project open, and each import registered a
 * fresh MediaAsset UUID that no upload row referenced. The upload row stayed
 * singular, so the UI never showed it.
 *
 * The contract under test: adoption happens ONCE per logical asset id. A
 * linked row is never "inside project assets", so the id check — not the path
 * check — is what has to hold on the second and every later pass.
 */

const ASSETS_DIR =
	"C:\\Users\\tester\\AppData\\Roaming\\studio.octavius.editor\\projects\\project-abc\\assets";
const LINKED = "D:\\media\\raw\\linked_2_3g.mp4";

function decide(
	rowId: string,
	sourcePath: string,
	assets: Array<{ id: string; nativePath?: string | null }>,
) {
	const { registeredById, registeredByPath } = indexRegisteredAssets(assets);
	return decideAdoption({
		rowId,
		sourcePath,
		registeredById,
		registeredByPath,
	});
}

test("first pass over an unregistered linked row adopts it", () => {
	assert.deepEqual(decide("row-1", LINKED, []), { action: "adopt" });
});

test("second pass over the SAME id and path adopts nothing", () => {
	// Pass 1 registered the row's own id at the linked path (the row id is the
	// asset id — media-reconciliation.ts registers under `upload.id`).
	const registered = [{ id: "row-1", nativePath: LINKED }];
	assert.deepEqual(decide("row-1", LINKED, registered), { action: "skip" });
});

test("repeated reconciliation is idempotent across many passes", () => {
	const registered: Array<{ id: string; nativePath: string }> = [];
	let adopted = 0;
	for (let pass = 0; pass < 5; pass++) {
		const decision = decide("row-1", LINKED, registered);
		if (decision.action === "adopt") {
			adopted += 1;
			registered.push({ id: "row-1", nativePath: LINKED });
		}
	}
	assert.equal(adopted, 1, "one logical asset must be adopted exactly once");
	assert.equal(registered.length, 1, "no orphan registrations may accumulate");
});

test("separator and trailing-slash differences are the same file", () => {
	const registered = [
		{ id: "row-1", nativePath: "D:/media/raw/linked_2_3g.mp4/" },
	];
	assert.deepEqual(
		decide("row-1", "D:\\media\\raw\\linked_2_3g.mp4", registered),
		{
			action: "skip",
		},
	);
});

test("an id registered at a DIFFERENT path is reported, never re-imported", () => {
	const registered = [{ id: "row-1", nativePath: "D:\\media\\other.mp4" }];
	assert.deepEqual(decide("row-1", LINKED, registered), {
		action: "skip",
		reason: "id-path-conflict",
	});
});

test("an id registered with NO path still occupies that id", () => {
	const registered = [{ id: "row-1", nativePath: null }];
	assert.deepEqual(decide("row-1", LINKED, registered), {
		action: "skip",
		reason: "id-path-conflict",
	});
});

test("bytes already registered under another id are not adopted again", () => {
	const registered = [{ id: "someone-else", nativePath: LINKED }];
	assert.deepEqual(decide("row-1", LINKED, registered), {
		action: "skip",
		reason: "path-registered-under-other-id",
	});
});

test("a missing file does not suppress a first registration", () => {
	// Existence is the importer's job: it fails loudly as `adopt-error`. The
	// decision must stay "adopt" so a genuinely new row is never silently
	// dropped just because the file is offline right now.
	assert.deepEqual(decide("row-1", "D:\\media\\gone.mp4", []), {
		action: "adopt",
	});
});

test("a missing file does not re-authorize a registered row", () => {
	const registered = [{ id: "row-1", nativePath: LINKED }];
	assert.deepEqual(decide("row-1", LINKED, registered), { action: "skip" });
});

test("managed media keeps its existing behaviour (inside assets dir)", () => {
	const stored = `${ASSETS_DIR}\\6cd86c351150ad2a.mp4`;
	assert.equal(isInsideProjectAssets(ASSETS_DIR, stored), true);
	assert.equal(isInsideProjectAssets(ASSETS_DIR, LINKED), false);
});

test("rows without a resolvable source path are not candidates", () => {
	assert.equal(
		rowSourcePath({ nativePath: "", objectUrl: "blob:http://localhost/x" }),
		null,
	);
	assert.equal(rowSourcePath({ nativePath: null, objectUrl: null }), null);
});

test("a second row naming the same bytes in one pass is not adopted again", () => {
	// Mirrors the index update the loop performs after a successful adoption.
	const empty = indexRegisteredAssets([]);
	const first = decideAdoption({
		rowId: "row-1",
		sourcePath: LINKED,
		...empty,
	});
	assert.deepEqual(first, { action: "adopt" });

	// The loop re-indexes the row it just registered; derive the same maps.
	const afterAdoption = indexRegisteredAssets([
		{ id: "row-1", nativePath: LINKED },
	]);

	const second = decideAdoption({
		rowId: "row-2",
		sourcePath: LINKED,
		...afterAdoption,
	});
	assert.deepEqual(second, {
		action: "skip",
		reason: "path-registered-under-other-id",
	});
});
