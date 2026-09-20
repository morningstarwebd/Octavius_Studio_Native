/**
 * tests/text-template-contract.test.ts
 *
 * Template-apply contract (plan V2 Phase 6: caption template application must
 * reach native state — Rust owns `template_details_patch`, but the UI applier
 * bypassed the bridge entirely).
 *
 * THE CONTRACT:
 *   - `applyCaptionTemplate` routes UPDATE_DETAILS through the ONE dispatch
 *     facade (module-level bound dispatcher; the module is non-React so it
 *     cannot use the hook), not bare engineStore.dispatch;
 *   - font identity needs NO editor-store change: inference runs at the
 *     snapshot boundary on both paths (export adapter + Rust face-identity
 *     recovery), so the stores stay symmetric.
 *
 * TDD: written BEFORE the routing exists. Failures prove the gap.
 *
 * RUN: node --import tsx --test tests/text-template-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const APPLY_SRC = join(HERE, "../src/features/editor/data/caption-template-apply.ts");

function codeOnly(src: string): string {
	return src
		.replace(/\/\*[\s\S]*?\*\//g, "")
		.replace(/\/\/.*$/gm, "");
}

test("template application routes through the dispatch facade", () => {
	const src = codeOnly(readFileSync(APPLY_SRC, "utf8"));
	assert.ok(
		!src.includes("engineStore.dispatch(\n\t\t\tupdateDetails") &&
			!src.includes("engineStore.dispatch(updateDetails"),
		"applyCaptionTemplate must not bypass the facade via bare engineStore.dispatch " +
			"(the facade's own local-leg binding is the only exception)",
	);
	assert.ok(
		src.includes("dispatch-facade") || src.includes("createEditorDispatcher"),
		"applyCaptionTemplate must route through the ONE dispatch facade (Lock 1)",
	);
});
