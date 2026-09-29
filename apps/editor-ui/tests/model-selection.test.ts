/**
 * Model-selection reconciliation (Audit Bug 3, frontend half).
 *
 * `discoverModels` used to do this:
 *
 *   if (!ordered.includes(model)) setModel(preset.defaultModel ?? ordered[0])
 *
 * so opening the settings dialog silently REPLACED whatever model the user
 * had chosen — or that the gateway had just activated — whenever discovery
 * did not list it (custom base URLs, renamed ids, `:free` suffixed aliases,
 * provider-side churn). The user then saved, the dialog toasted success, and
 * a different model was in use than the one on screen.
 *
 * Rule: the user's explicit selection always wins. Discovery may ADD options
 * and may fill an EMPTY selection, but never overwrite a non-empty one.
 *
 * Run with: node --import tsx --test tests/model-selection.test.ts
 */
import assert from "node:assert/strict";
import { test } from "node:test";
import { reconcileModelSelection } from "../src/features/editor/ai/ui/model-selection";

test("MODEL-KEPT: a listed current model is unchanged", () => {
	const res = reconcileModelSelection({
		discovered: ["a", "b", "c"],
		current: "b",
		defaultModel: "a",
	});
	assert.equal(res.model, "b");
	assert.deepEqual(res.options, ["a", "b", "c"]);
	assert.equal(res.keptUnknown, false);
});

test("MODEL-KEPT: an UNLISTED current model is never overwritten", () => {
	const res = reconcileModelSelection({
		discovered: ["a", "b"],
		current: "my-custom-model",
		defaultModel: "a",
	});
	assert.equal(
		res.model,
		"my-custom-model",
		"discovery must not replace an explicit choice",
	);
	assert.equal(res.keptUnknown, true);
	// …but it must remain visible and selectable in the picker.
	assert.deepEqual(res.options, ["my-custom-model", "a", "b"]);
});

test("MODEL-KEPT: an unlisted model survives an empty discovery list", () => {
	const res = reconcileModelSelection({
		discovered: [],
		current: "byok-model",
		defaultModel: "a",
	});
	assert.equal(res.model, "byok-model");
	assert.deepEqual(res.options, ["byok-model"]);
	assert.equal(res.keptUnknown, true);
});

test("MODEL-EMPTY: no selection falls back to the preset default", () => {
	const res = reconcileModelSelection({
		discovered: ["x", "y"],
		current: "",
		defaultModel: "y",
	});
	assert.equal(res.model, "y");
	assert.deepEqual(res.options, ["x", "y"]);
	assert.equal(res.keptUnknown, false);
});

test("MODEL-EMPTY: no default falls back to the first discovered model", () => {
	const res = reconcileModelSelection({
		discovered: ["x", "y"],
		current: "",
		defaultModel: undefined,
	});
	assert.equal(res.model, "x");
});

test("MODEL-EMPTY: no default in the list also falls back to the first", () => {
	const res = reconcileModelSelection({
		discovered: ["x", "y"],
		current: "",
		defaultModel: "not-discovered",
	});
	assert.equal(res.model, "x");
});

test("MODEL-EMPTY: nothing to pick leaves the field empty", () => {
	const res = reconcileModelSelection({
		discovered: [],
		current: "",
		defaultModel: "a",
	});
	assert.equal(res.model, "");
	assert.deepEqual(res.options, []);
});

test("MODEL-REASON: the decision states why", () => {
	assert.match(
		reconcileModelSelection({
			discovered: ["a"],
			current: "b",
			defaultModel: "a",
		}).reason,
		/not listed|kept/i,
	);
	assert.match(
		reconcileModelSelection({
			discovered: ["a"],
			current: "",
			defaultModel: "a",
		}).reason,
		/default|fallback/i,
	);
});
