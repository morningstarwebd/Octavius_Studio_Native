/**
 * TXT-010 — layout-store setTrackItem must never clear the selection.
 *
 * Defect: use-layout-store setTrackItem dispatched setSelection([])
 * for a null item. The horizontal-bar sync effect
 * (control-item-horizontal/part_02) calls setTrackItem(null) whenever
 * there is no SINGLE active clip — which includes every
 * multi-selection — so the sync immediately wiped any multi-selection
 * on desktop once TXT-009 mounted the bar. Selection is owned by the
 * interaction handlers (TXT-001 resolver); the layout sync must not
 * write it destructively.
 *
 * RUN: node --import tsx --test tests/layout-trackitem-selection.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const STORE_SRC = join(
	HERE,
	"../src/features/editor/store/use-layout-store.ts",
);

function codeOnly(src: string): string {
	return src
		.replace(/\/\*[\s\S]*?\*\//g, "")
		.replace(/\/\/.*$/gm, "");
}

test("setTrackItem never dispatches an empty selection", () => {
	const src = codeOnly(readFileSync(STORE_SRC, "utf8"));
	const start = src.indexOf("const setTrackItem");
	assert.ok(start >= 0, "setTrackItem definition not found");
	const body = src.slice(start, start + 700);
	assert.ok(
		!/setSelectionCmd\(\[\]\)/.test(body) && !/setSelection\(\[\]\)/.test(body),
		"setTrackItem must not dispatch setSelection([]) (TXT-010 regression: null item wiped multi-selection)",
	);
});

test("setTrackItem still selects the item when it has an id", () => {
	const src = codeOnly(readFileSync(STORE_SRC, "utf8"));
	const start = src.indexOf("const setTrackItem");
	assert.ok(start >= 0, "setTrackItem definition not found");
	const body = src.slice(start, start + 700);
	assert.ok(
		body.includes("setSelectionCmd([item.id])"),
		"setTrackItem(clip) should keep its select-the-item intent",
	);
});

test("no empty-selection dispatch anywhere in the layout store", () => {
	const src = codeOnly(readFileSync(STORE_SRC, "utf8"));
	assert.ok(
		!/setSelectionCmd\(\[\]\)/.test(src),
		"use-layout-store must not contain setSelectionCmd([]) (TXT-010)",
	);
});
