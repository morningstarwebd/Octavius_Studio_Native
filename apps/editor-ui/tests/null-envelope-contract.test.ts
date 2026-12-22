/**
 * tests/null-envelope-contract.test.ts
 *
 * Regression for QUAL-05 / F10: a null or malformed project envelope from the
 * native side must fail closed (offShell / null), never throw a TypeError.
 *
 * The driver previously checked only the *pending* invoke result:
 *   const envPending = invokeNative<ProjectEnvelope>("octavius_project_envelope");
 *   if (!envPending) return ...;
 *   const env = await envPending;      // env can be null here
 *   confirmedFence = env.fence;        // TypeError
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
	createNativeContentRouter,
	reconcileReceipt,
} from "../src/features/editor/bridge/native-content-driver";
import { EngineStore, createEmptyProject, createTrack } from "../src/features/editor/engine/engine-core";
import { setProjectName } from "../src/features/editor/engine/commands";

const nullEnvelopeInvoke = <T>(cmd: string): Promise<T> => {
	if (cmd === "octavius_project_envelope") {
		return Promise.resolve(null as unknown as T);
	}
	return Promise.reject(new Error(`unexpected command ${cmd}`));
};

test("dispatchFenced fails closed on a null envelope instead of throwing", async () => {
	const router = createNativeContentRouter(nullEnvelopeInvoke);
	const outcome = await router.dispatchFenced!(setProjectName("A"));
	assert.equal(outcome.status, "offShell");
});

test("batchCommands fails closed on a null envelope instead of throwing", async () => {
	const router = createNativeContentRouter(nullEnvelopeInvoke);
	const result = await router.batchCommands!([setProjectName("A")]);
	assert.equal(result, null);
});

test("G1: split temporaryIds reconcile via TransactionReceipt and preserve downstream references", () => {
	const store = new EngineStore(createEmptyProject());
	const track = createTrack("video", { name: "V1", order: 0 });
	store.dispatch({ type: "ADD_TRACK", payload: { track } });
	store.dispatch({
		type: "ADD_CLIP",
		payload: {
			trackId: track.id,
			clip: {
				id: "c1",
				trackId: track.id,
				type: "video",
				name: "Clip 1",
				display: { from: 0, to: 2000 },
				trim: { from: 0, to: 2000 },
				details: {},
				appliedEffects: [],
				effectIds: [],
				keyframeIds: [],
				transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 },
			},
		},
	});
	store.dispatch({
		type: "SPLIT_CLIP",
		payload: { clipId: "c1", splitTimeMs: 1000, temporaryIds: { left: "tmp-l", right: "tmp-r" } },
	});
	assert.ok(store.getState().clips["tmp-l"]);
	assert.ok(store.getState().clips["tmp-r"]);

	const reconciled = reconcileReceipt(
		{
			transaction: "tx-1",
			commandTag: "SPLIT_CLIP",
			payloadDigest: 1,
			base: { epoch: "e", revision: 2 },
			result: { epoch: "e", revision: 3 },
			outcome: "committed",
			idMappings: [
				{ temporaryId: "tmp-l", authoritativeId: "auth-l", entityKind: "clip" },
				{ temporaryId: "tmp-r", authoritativeId: "auth-r", entityKind: "clip" },
			],
		},
		store.getState() as unknown as Record<string, unknown>,
	);
	const clips = reconciled.clips as Record<string, { id: string }>;
	const tracks = reconciled.tracks as Record<string, { clipIds: string[] }>;
	const ui = reconciled.ui as { selection: string[] };
	assert.equal(clips["tmp-l"], undefined);
	assert.equal(clips["auth-l"].id, "auth-l");
	assert.equal(clips["auth-r"].id, "auth-r");
	assert.deepEqual(tracks[track.id].clipIds, ["auth-l", "auth-r"]);
	assert.deepEqual(ui.selection, ["auth-l", "auth-r"]);
});
