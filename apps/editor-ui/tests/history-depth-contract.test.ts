/**
 * tests/history-depth-contract.test.ts
 *
 * Undo-depth contract (plan V2 Lock 2 + Amendment A parked list).
 *
 * THE CONTRACT:
 *   - Web build authority (this engine): MAX_HISTORY = 10. Pinned — changing it
 *     alters the shipped web product's undo behaviour.
 *   - Native authority (Rust): MAX_DEPTH = 120, pinned by
 *     `history_caps_at_120_per_plan` in
 *     rust/engine/crates/octavius-core/src/history.rs. Intentional plan-over-TS
 *     upgrade; user decision recorded 2026-09-19 ("Keep 120 steps").
 *   - No UI copy may state a depth other than the authority in force: swept
 *     2026-09-19, only "Undo ⌘Z" label exists (shortcuts-modal.tsx:42).
 *
 * RUN: node --import tsx --test tests/history-depth-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import { MAX_HISTORY } from "../src/features/editor/engine/engine-core";

test("web undo history stays capped at 10 (Lock 2: web authority unchanged)", () => {
	assert.equal(
		MAX_HISTORY,
		10,
		"the web engine cap is 10; native uses 120 (history.rs). Change neither without a plan amendment",
	);
});
