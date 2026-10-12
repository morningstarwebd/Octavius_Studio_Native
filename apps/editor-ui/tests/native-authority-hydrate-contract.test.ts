/**
 * tests/native-authority-hydrate-contract.test.ts
 *
 * A declined render-affecting command publishes NO project-changed event, so
 * the optimistic local mirror would diverge forever without ACTIVE
 * reconciliation. These tests pin `reconcileNativeDecline` with injected
 * seams: order (truth → hydrate → refresh), the null-project failure path,
 * and the non-authority degradation (preview-only refresh, no history wipe).
 *
 * RUN: node --import tsx --test tests/native-authority-hydrate-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
	reconcileNativeDecline,
	type DeclineReconcileDeps,
} from "../src/features/editor/bridge/native-authority-hydrate";

function makeDeps(
	overrides: Partial<DeclineReconcileDeps> = {},
): { deps: DeclineReconcileDeps; calls: string[]; reported: unknown[] } {
	const calls: string[] = [];
	const reported: unknown[] = [];
	const project = { clips: {}, tracks: {} };
	const deps: DeclineReconcileDeps = {
		getProject: () => {
			calls.push("getProject");
			return Promise.resolve(project);
		},
		hydrate: () => {
			calls.push("hydrate");
			return Promise.resolve();
		},
		refreshPreview: () => {
			calls.push("refreshPreview");
		},
		isAuthority: () => true,
		reportError: (error) => {
			reported.push(error);
		},
		...overrides,
	};
	return { deps, calls, reported };
}

test("authority mode reconciles truth, then hydrates, then refreshes", async () => {
	const { deps, calls, reported } = makeDeps();
	await reconcileNativeDecline("UPDATE_CLIP", deps);
	assert.deepEqual(
		calls,
		["getProject", "hydrate", "refreshPreview"],
		"reconcile must re-read truth before hydrating and refresh after",
	);
	assert.deepEqual(reported, [], "success reports nothing");
});

test("an unavailable project is reported and hydrates nothing", async () => {
	const { deps, calls, reported } = makeDeps({
		getProject: () => {
			calls.push("getProject");
			return Promise.resolve(null);
		},
	});
	await reconcileNativeDecline("UPDATE_CLIP", deps);
	assert.deepEqual(calls, ["getProject"], "no hydrate without truth");
	assert.equal(reported.length, 1, "the failure must be reported, never silent");
	assert.match(
		String((reported[0] as Error)?.message ?? reported[0]),
		/UPDATE_CLIP/,
		"the report names the declined command",
	);
});

test("a throwing pipeline is reported and never propagates", async () => {
	const { deps, reported } = makeDeps({
		hydrate: () => Promise.reject(new Error("hydrate exploded")),
	});
	await assert.doesNotReject(
		reconcileNativeDecline("APPLY_EFFECT", deps),
		"reconcile must never throw into the dispatch path",
	);
	assert.equal(reported.length, 1);
});

test("outside authority only the preview refreshes (local history is real there)", async () => {
	const { deps, calls, reported } = makeDeps({ isAuthority: () => false });
	await reconcileNativeDecline("UPDATE_CLIP", deps);
	assert.deepEqual(
		calls,
		["refreshPreview"],
		"mirror mode must not hydrate (LOAD_PROJECT would wipe real local history)",
	);
	assert.deepEqual(reported, [], "degraded reconcile still succeeds");
});
