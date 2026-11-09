/**
 * tests/native-effect-contract.test.ts
 *
 * Effect command-builder contract (plan V2 Phase 11 groundwork).
 *
 * SCOPE NOTE (read before extending)
 * ----------------------------------
 * Phase 11 (native effect EXECUTION) is not started. This file covers only the
 * part that already exists and must not regress while execution stays parked
 * (Lock 8): the four effect command builders stay PURE — they build a frozen
 * `EditorCommand` and dispatch nothing themselves. That purity is what lets the
 * ONE dispatch facade (Lock 1) own the platform branch; if a builder ever grew
 * its own `invoke`, the gate in `verify/bridge-wiring-gate.mjs` would go blind
 * and native/web could diverge.
 *
 * The effect STATE plumbing is covered by the Rust reducer tests and by the
 * multipass-chain tests on the TS side; this file deliberately does not
 * re-assert pixel behaviour that Phase 11 will own.
 *
 * RUN: node --import tsx --test tests/native-effect-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";

import {
	applyEffect,
	removeEffect,
	updateEffectParams,
	toggleEffect,
} from "../src/features/editor/engine/commands";

test("applyEffect builds APPLY_EFFECT with kind/params/default-enabled and mints an id", () => {
	const cmd = applyEffect("clip-1", "blur", { radius: 5 });
	assert.equal(cmd.type, "APPLY_EFFECT");
	if (cmd.type !== "APPLY_EFFECT") return;
	assert.equal(cmd.payload.clipId, "clip-1");
	assert.equal(cmd.payload.effect.kind, "blur");
	assert.deepEqual(cmd.payload.effect.params, { radius: 5 });
	assert.equal(cmd.payload.effect.enabled, true);
	assert.ok(cmd.payload.effect.id, "an effect id must be minted when none is given");
});

test("applyEffect honours an explicit effectId (per-instance isolation depends on it)", () => {
	const cmd = applyEffect("clip-1", "blur", { radius: 5 }, "my-effect-id");
	if (cmd.type !== "APPLY_EFFECT") return assert.fail("wrong command type");
	assert.equal(cmd.payload.effect.id, "my-effect-id");
});

test("two same-kind effects on one clip get distinct ids (same-kind multi-instance)", () => {
	const a = applyEffect("clip-1", "blur", { radius: 1 });
	const b = applyEffect("clip-1", "blur", { radius: 2 });
	if (a.type !== "APPLY_EFFECT" || b.type !== "APPLY_EFFECT") return assert.fail("wrong type");
	assert.notEqual(a.payload.effect.id, b.payload.effect.id);
});

test("removeEffect builds REMOVE_EFFECT with clipId + effectId", () => {
	const cmd = removeEffect("clip-1", "my-effect-id");
	assert.equal(cmd.type, "REMOVE_EFFECT");
	if (cmd.type !== "REMOVE_EFFECT") return;
	assert.equal(cmd.payload.clipId, "clip-1");
	assert.equal(cmd.payload.effectId, "my-effect-id");
});

test("updateEffectParams builds UPDATE_EFFECT carrying the params verbatim", () => {
	const cmd = updateEffectParams("clip-1", "my-effect-id", { radius: 10, enabled: false });
	assert.equal(cmd.type, "UPDATE_EFFECT");
	if (cmd.type !== "UPDATE_EFFECT") return;
	assert.equal(cmd.payload.clipId, "clip-1");
	assert.equal(cmd.payload.effectId, "my-effect-id");
	assert.deepEqual(cmd.payload.params, { radius: 10, enabled: false });
});

test("toggleEffect builds TOGGLE_EFFECT with the explicit enabled flag", () => {
	const cmd = toggleEffect("clip-1", "my-effect-id", true);
	assert.equal(cmd.type, "TOGGLE_EFFECT");
	if (cmd.type !== "TOGGLE_EFFECT") return;
	assert.equal(cmd.payload.clipId, "clip-1");
	assert.equal(cmd.payload.effectId, "my-effect-id");
	assert.equal(cmd.payload.enabled, true);
});

test("effect builders are pure — no dispatch facade import in commands.ts", () => {
	// Lock 1 invariant: builders never dispatch. If commands.ts imported the
	// facade, effect commands would take a platform branch at build time and the
	// wiring gate could no longer see the single literal that owns the branch.
	const commandsParts = [
		join(__dirname, "..", "src/features/editor/engine/commands", "index.ts"),
		join(__dirname, "..", "src/features/editor/engine/commands", "part_01.ts"),
		join(__dirname, "..", "src/features/editor/engine/commands", "part_02.ts"),
		join(__dirname, "..", "src/features/editor/engine/commands", "part_03.ts"),
	];
	const src = commandsParts.map((p) => readFileSync(p, "utf8")).join("\n");
	assert.ok(
		!src.includes("dispatch-facade") && !src.includes("native-content-driver"),
		"commands.ts must stay a pure builder module (Lock 1)",
	);
});
