/**
 * tests/color-grading-engine-deprecation-contract.test.ts
 *
 * Contract: the orphan `ColorGradingEngine` says so.
 *
 * ── Why this file exists ────────────────────────────────────────────────
 *
 * `render/color-grading-engine.ts` looks like the colour pipeline: it has
 * a Curves shader, a pass order, and a `process()` that walks the Lumetri
 * modules. It is NOT the pipeline. The shipped desktop app renders through
 * Rust — the CPU renderer (`rust/export/crates/renderer/src/lumetri.rs`)
 * and the WGSL kernel (`rust/export/crates/gpu/src/executor.rs`) — and
 * those DO execute Curves, in the right order.
 *
 * The orphan had a Curves pass that was a comment and an EMPTY block: it
 * read like "curves are applied here" while doing nothing. A reader who
 * trusted the file would have believed the product's grade skipped
 * curves, or — worse — "fixed" this module into a second source of truth.
 *
 * The chosen resolution is the smaller honest one: label the module as
 * reference-only, name the live renderer as the authority, and delete the
 * misleading empty pass. The pass is NOT implemented here; it is
 * implemented in Rust.
 */

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const SRC = join(HERE, "../src/features/editor");
const ENGINE_SRC = join(SRC, "render/color-grading-engine.ts");

function read(path: string): string {
	return readFileSync(path, "utf8");
}

/** Source with comments stripped, so prose cannot satisfy a code guard. */
function code(path: string): string {
	return read(path)
		.replace(/\/\*[\s\S]*?\*\//g, " ")
		.replace(/(^|[^:])\/\/.*$/gm, "$1 ");
}

test("the engine is labelled as deprecated / reference-only", () => {
	const source = read(ENGINE_SRC);
	assert.ok(
		source.includes("DEPRECATED"),
		"the module must say, in its own header, that it is deprecated",
	);
	assert.ok(
		/REFERENCE ONLY/i.test(source),
		"the module must say it is reference-only",
	);
	assert.ok(
		/source of truth/i.test(source) ||
			/live renderer is the authority/i.test(source),
		"the module must name the live renderer as the authority",
	);
});

test("the header names the live renderers", () => {
	const source = read(ENGINE_SRC);
	assert.ok(
		source.includes("lumetri.rs") && source.includes("executor.rs"),
		"the header must point at the Rust CPU renderer and the WGSL kernel",
	);
});

test("the misleading empty Curves pass is gone", () => {
	const source = code(ENGINE_SRC);
	// The old shape: `if (params.curves?.enabled !== false) { }` — an empty
	// block that read like a pass.
	assert.ok(
		!/if\s*\(\s*params\.curves\?\.enabled\s*!==\s*false\s*\)\s*\{[^}]*\}/.test(
			source,
		),
		"the empty curves pass must be removed",
	);
	assert.ok(
		!source.includes("Would need curve LUT texture"),
		"the placeholder comment must be gone",
	);
});

test("the pass position is documented instead of faked", () => {
	const source = read(ENGINE_SRC);
	assert.ok(
		source.includes("Pass 4: Curves"),
		"the canonical pass position must still be marked, with an explanation",
	);
	assert.ok(
		source.includes("NOT IMPLEMENTED IN THIS ENGINE"),
		"the pass must say it is not implemented here",
	);
});
