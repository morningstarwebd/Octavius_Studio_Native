/**
 * Regression guard for the NumericField clamp migration.
 *
 * The shared `clamp(v, min, max)` defaults to infinite bounds. A migrated
 * call site that calls `clamp(v)` silently stops clamping and lets out-of-range
 * values reach engine state while the display still looks clamped.
 * This test pins the call sites, not just the helper.
 *
 * Run with: node --import tsx --test tests/globalization-numeric-field-contract.test.ts
 */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const SRC = "src/components/ui/numeric-field.tsx";
const code = readFileSync(SRC, "utf8");

test("NumericField imports the shared clamp", () => {
	assert.match(code, /import\s*\{[^}]*\bclamp\b[^}]*\}\s*from\s*"@\/lib\/numeric"/);
});

test("typed input clamps to the field min/max", () => {
	assert.match(code, /clamp\(v, min, max\)/);
	assert.doesNotMatch(code, /clamp\(v\)/);
});

test("scrub clamps to the field min/max", () => {
	assert.match(code, /clamp\(Math\.round\([^\n]*\) \* step, min, max\)/);
	assert.doesNotMatch(code, /clamp\(Math\.round\([^\n]*\) \* step\)/);
});
