/**
 * tests/transition-family-coverage-contract.test.ts
 *
 * Phase 2C transition-family audit, pinned as a contract.
 *
 * THE CONTRACT:
 *   Every transition kind the TS family map classifies
 *   (`transitions/family-map.ts` FAMILY_OF_KIND, all six families) is in the
 *   native renderer's SUPPORTED_TRANSITION_KINDS
 *   (`rust/export/crates/evaluation/src/types.rs`). A transition added to the
 *   editor panel without native coverage fails here instead of silently
 *   degrading to cross-dissolve (or worse, to a black cut) once the browser
 *   preview is gone.
 *
 * This asserts *renderability*, not pixel parity: faithful-algorithm parity
 * stays owned by VERIFIED_TRANSITION_KINDS and the export preflight gate.
 *
 * RUN: node --import tsx --test tests/transition-family-coverage-contract.test.ts
 */

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const ROOT = join(here, "..", "..", "..");

const FAMILIES = [
	"blend",
	"wipe",
	"transform",
	"distortion",
	"perspective",
	"overlay",
] as const;

function tsFamilyKinds(): Array<{ kind: string; family: string }> {
	const src = readFileSync(
		join(ROOT, "apps/editor-ui/src/features/editor/transitions/family-map.ts"),
		"utf8",
	);
	const kinds = [
		...src.matchAll(
			/"([a-z0-9-]+)"\s*:\s*"(blend|wipe|transform|distortion|perspective|overlay)"/g,
		),
	].map((m) => ({ kind: m[1], family: m[2] }));
	assert.ok(kinds.length > 0, "family map must classify at least one kind");
	return kinds;
}

function rustSupportedKinds(): Set<string> {
	const src = readFileSync(
		join(ROOT, "rust/export/crates/evaluation/src/types.rs"),
		"utf8",
	);
	const start = src.indexOf("SUPPORTED_TRANSITION_KINDS");
	assert.ok(start >= 0, "SUPPORTED_TRANSITION_KINDS must exist");
	const block = src.slice(start, src.indexOf("Fidelity tiers", start));
	const kinds = block.match(/"([a-zA-Z0-9-]+)"/g) ?? [];
	assert.ok(kinds.length > 0, "supported list must not be empty");
	return new Set(kinds.map((s) => s.slice(1, -1)));
}

test("every TS family kind renders natively (no silent cross-dissolve)", () => {
	const supported = rustSupportedKinds();
	const missing = tsFamilyKinds().filter(({ kind }) => !supported.has(kind));
	assert.deepEqual(
		missing,
		[],
		`transition kinds without native coverage: ${missing
			.map(({ family, kind }) => `${family}/${kind}`)
			.join(", ")} — add a native port or declare the kind unsupported`,
	);
});

test("every one of the six families keeps native coverage", () => {
	const supported = rustSupportedKinds();
	const kinds = tsFamilyKinds();
	for (const family of FAMILIES) {
		const familyKinds = kinds.filter((k) => k.family === family);
		assert.ok(familyKinds.length > 0, `family ${family} must classify kinds`);
		const covered = familyKinds.filter(({ kind }) => supported.has(kind));
		assert.equal(
			covered.length,
			familyKinds.length,
			`family ${family}: ${covered.length}/${familyKinds.length} kinds covered`,
		);
	}
});
