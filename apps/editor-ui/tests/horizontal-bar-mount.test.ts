/**
 * Horizontal bar panel: REMOVED by explicit user direction (supersedes
 * TXT-009, which had required mounting it on large screens). The bottom
 * Preset/Words/Styles/Colors/Stroke/Shadow bar (ControlItemHorizontal)
 * must NOT be mounted in editor.tsx.
 *
 * The component files themselves were deleted by dead-code commit
 * `8a7b4e259`, so the two component-internal tests that used to pin their
 * behaviour are gone with the source. The surviving contract — editor.tsx
 * never mounts the bar — is pinned below.
 *
 * RUN: node --import tsx --test tests/horizontal-bar-mount.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const EDITOR_SRC = join(HERE, "../src/features/editor/editor.tsx");

function codeOnly(src: string): string {
	return src
		.replace(/\/\*[\s\S]*?\*\//g, "")
		.replace(/\/\/.*$/gm, "");
}

test("editor.tsx does NOT mount ControlItemHorizontal (user-directed removal)", () => {
	const src = codeOnly(readFileSync(EDITOR_SRC, "utf8"));
	assert.ok(
		!src.includes("ControlItemHorizontal"),
		"ControlItemHorizontal must not be imported or mounted in editor.tsx (panel removed by user direction)",
	);
});