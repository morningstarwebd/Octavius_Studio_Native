import assert from "node:assert/strict";
import { test } from "node:test";
/**
 * agent-x-parity-matrix.test.ts — locked plan 08, Phase 20.
 *
 * The parity matrix is the ANSWER to "I don't want to discover another missing
 * feature later". Every human-editable capability must have exactly one row:
 *
 *   Human UI → Agent tool → Engine API → Inputs (field class) → Resolver
 *            → Verification → Undo → Profile
 *
 * This test enforces the SHAPE of the contract and the two rules that keep it
 * honest:
 *   1. no empty cells
 *   2. every agent tool named in the matrix really exists in the registry
 *      (a matrix that names a nonexistent tool is worse than no matrix)
 */
import { readFileSync } from "node:fs";
import { test as t } from "node:test";
import { buildEditorTools } from "../src/features/editor/ai/tools/registry";
import { TOOL_PROFILES } from "../src/features/editor/ai/tools/tool-profiles";

const REPO = process.cwd().replace(/[\\/]apps[\\/]editor-ui$/, "");
const MATRIX = readFileSync(
	`${REPO}/docs/40_ARCHITECTURE_SURVEYS/system_INFO/agent-x/agent-x-implementation-plan/08-parity-matrix.md`,
	"utf8",
);

/** Rows are the markdown table lines that carry a capability name. */
function dataRows(): string[][] {
	return MATRIX.split("\n")
		.filter((l) => l.trim().startsWith("|") && !/^\|\s*-+/.test(l))
		.filter((l) => !/^\|\s*Editor capability/.test(l))
		.map((l) =>
			l
				.split("|")
				.slice(1, -1)
				.map((c) => c.trim()),
		)
		.filter((cells) => cells.length >= 9 && cells[0].length > 0);
}

test("the matrix has a header and a template row", () => {
	assert.match(MATRIX, /Editor capability/);
	assert.match(MATRIX, /Human UI control/);
	assert.match(MATRIX, /Agent tool/);
	assert.match(MATRIX, /Field class|Required inputs/);
	assert.match(MATRIX, /Verification/);
	assert.match(MATRIX, /Undo/);
	assert.match(MATRIX, /Profile/);
});

test("no matrix row has an empty cell", () => {
	const rows = dataRows();
	assert.ok(rows.length >= 6, `expected real rows, found ${rows.length}`);
	const bad: string[] = [];
	for (const row of rows) {
		row.forEach((cell, i) => {
			// The trailing "…" placeholder row documents intent, not a real row.
			if (row[0].startsWith("…")) return;
			if (!cell) bad.push(`${row[0]} column ${i + 1}`);
		});
	}
	assert.deepEqual(bad, [], "empty cells hide unimplemented capability");
});

test("every tool named in the matrix exists in the registry", () => {
	const registry = new Set(Object.keys(buildEditorTools()));
	const rows = dataRows().filter((r) => !r[0].startsWith("…"));
	for (const row of rows) {
		for (const token of row[2].match(/`([a-z0-9_]+)`/g) ?? []) {
			const name = token.replace(/`/g, "");
			// Family references (e.g. `browser_*`) are covered by prefix match.
			if (name.endsWith("*")) {
				const prefix = name.slice(0, -1);
				assert.ok(
					[...registry].some((r) => r.startsWith(prefix)),
					`${row[0]}: no registry tool matches ${name}`,
				);
				continue;
			}
			assert.ok(registry.has(name), `${row[0]}: unknown tool ${name}`);
		}
	}
});

test("every profile named in the matrix is a real profile", () => {
	const known = new Set(Object.keys(TOOL_PROFILES));
	const rows = dataRows().filter((r) => !r[0].startsWith("…"));
	for (const row of rows) {
		for (const token of row[8].match(/`?([a-z_]+)`?/g) ?? []) {
			const name = token.replace(/`/g, "").trim();
			if (!name || name === "n" || name === "a") continue;
			if (!/^[a-z_]+$/.test(name)) continue;
			assert.ok(known.has(name), `${row[0]}: unknown profile ${name}`);
		}
	}
});

test("rows that declare user-choice inputs must not name a UI control", () => {
	// "user-choice" means ASK IN NATURAL LANGUAGE. A row that pairs it with a
	// dropdown/checkbox has drifted back toward configuration UI.
	const rows = dataRows().filter((r) => /user-choice/i.test(r[4]));
	for (const row of rows) {
		assert.doesNotMatch(
			row[4],
			/dropdown|checkbox|picker|button/i,
			`${row[0]}: user-choice must be a natural-language question`,
		);
	}
});

test("every mutating capability declares a verification strategy", () => {
	const rows = dataRows().filter((r) => !r[0].startsWith("…"));
	for (const row of rows) {
		assert.ok(
			row[6].length > 0 && !/^ok:true$/i.test(row[6]),
			`${row[0]}: verification must name a real re-read, not "ok:true"`,
		);
	}
});
