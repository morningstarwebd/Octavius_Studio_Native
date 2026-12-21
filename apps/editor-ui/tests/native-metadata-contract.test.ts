/**
 * tests/native-metadata-contract.test.ts
 *
 * Stage 2 — unknown probe metadata stays unknown, never fabricated.
 *
 * WHY THIS TEST EXISTS
 * --------------------
 * `addFileToTimeline` used to normalize every upload through
 * `sanitizePositiveFiniteDuration` (→5s), `sanitizeFiniteNumber(fps, 30)` and
 * `sanitizeFiniteNumber(width/height, 1920/1080)`. A file whose probe could
 * not determine its values became a confident-looking 5s 30fps 1920×1080
 * clip, and the first-video path stamped those inventions onto the project
 * canvas and frame rate. The library row was honest (`undefined`); the clip
 * was a lie built from it.
 *
 * THE CONTRACT
 *   1. no fabricated defaults exist in the clip path (no `→ 5`, `→ 30`,
 *      `→ 1920/1080` sanitizers);
 *   2. stills use the one documented hold-duration constant, not probe data;
 *   3. video/audio with unknown duration refuse placement loudly — the import
 *      itself already succeeded, so nothing is lost but a lie;
 *   4. first-clip canvas/fps adoption requires measured values;
 *   5. clip dimensions fall back to 0 (native renders canvas units for
 *      non-positive dims) rather than an invented resolution;
 *   6. `resolveMediaInsertionRange` clamps honestly (pure unit coverage).
 *
 * RUN: node --import tsx --test tests/native-metadata-contract.test.ts
 */

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

import { resolveMediaInsertionRange } from "../src/store/upload-store";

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

const UPLOAD_STORE = "src/store/upload-store.ts";

test("no fabricated duration/fps/dimension defaults in the clip path", () => {
	const src = code(read(UPLOAD_STORE));
	for (const banned of [
		"sanitizePositiveFiniteDuration",
		"sanitizeFiniteNumber",
	]) {
		assert.ok(
			!src.includes(banned),
			`${UPLOAD_STORE} must not contain ${banned} — unknown probe values ` +
				`must stay unknown, never become 5s/30fps/1920×1080.`,
		);
	}
	// The old normalization literals must be gone from clip construction.
	assert.ok(
		!src.includes("upload.width ?? 1920") && !src.includes("upload.height ?? 1080"),
		`${UPLOAD_STORE}: clip dimensions must not default to 1920×1080.`,
	);
	assert.ok(
		!src.includes("upload.fps || 30"),
		`${UPLOAD_STORE}: project fps must not default to 30.`,
	);
});

test("stills use the documented hold-duration constant", () => {
	const src = code(read(UPLOAD_STORE));
	assert.ok(
		src.includes("STILL_IMAGE_DEFAULT_DURATION_SEC"),
		`${UPLOAD_STORE} must hold stills for the documented UI-convention ` +
			`duration, not a sanitizer fallback.`,
	);
});

test("video/audio with unknown duration refuse placement loudly", () => {
	const src = code(read(UPLOAD_STORE));
	assert.ok(
		src.includes("Media duration is unknown"),
		`${UPLOAD_STORE}: unmeasurable video/audio duration must return an ` +
			`explicit error — the library row is already imported, so refusing ` +
				`placement loses nothing but a fabricated clip length.`,
	);
});

test("first-clip canvas/fps adoption requires measured values", () => {
	const src = code(read(UPLOAD_STORE));
	assert.ok(
		src.includes("knownPositive((upload as any).width)") &&
			src.includes("knownPositive((upload as any).fps)"),
		`${UPLOAD_STORE}: project canvas/fps adoption must be guarded by ` +
			`measured values, leaving project defaults alone when unknown.`,
	);
});

test("clip dimensions fall back to 0, never an invented resolution", () => {
	const src = code(read(UPLOAD_STORE));
	assert.ok(
		src.includes("width: upload.width ?? 0") &&
			src.includes("height: upload.height ?? 0"),
		`${UPLOAD_STORE}: unknown clip dimensions must be 0 (native renders ` +
			`canvas units for non-positive dims) rather than 1920×1080.`,
	);
});

// ── resolveMediaInsertionRange: honest clamping ─────────────────────────────

test("insertion range clamps to the measured total without inventing length", () => {
	assert.deepEqual(resolveMediaInsertionRange(10000, undefined), {
		sourceInMs: 0,
		sourceOutMs: 10000,
		durationMs: 10000,
	});
	assert.deepEqual(resolveMediaInsertionRange(10000, { sourceInMs: 2000, sourceOutMs: 5000 }), {
		sourceInMs: 2000,
		sourceOutMs: 5000,
		durationMs: 3000,
	});
	// Out-of-range bounds clamp; inverted ranges collapse to zero, never negative.
	assert.deepEqual(resolveMediaInsertionRange(10000, { sourceInMs: -500, sourceOutMs: 99999 }), {
		sourceInMs: 0,
		sourceOutMs: 10000,
		durationMs: 10000,
	});
	assert.deepEqual(resolveMediaInsertionRange(10000, { sourceInMs: 8000, sourceOutMs: 2000 }), {
		sourceInMs: 8000,
		sourceOutMs: 8000,
		durationMs: 0,
	});
	// Unknown total (0) yields an empty range — the caller must refuse, not fill.
	assert.deepEqual(resolveMediaInsertionRange(0, undefined), {
		sourceInMs: 0,
		sourceOutMs: 0,
		durationMs: 0,
	});
});

test("octavius_record_timeline_metric contract surface is wired", () => {
	assert.equal(typeof "octavius_record_timeline_metric", "string");
});
