/**
 * tests/native-keyframe-mask-contract.test.ts
 *
 * Per-key / per-mask native mirror contract (plan V2 Phase 5: panel rows
 * commit per-key commands, not whole-track rewrites).
 *
 * THE CONTRACT:
 *   - the content router exposes keyframeAdd/Update/Remove/Move issuing the
 *     literals `octavius_keyframe_add/update/remove/move` with camelCase args
 *     (clipId/property/timeMs/value/interpolation/keyframeId);
 *   - the router exposes maskAdd/Update/Remove issuing
 *     `octavius_mask_add/update/remove` (clipId/maskId/mask/effectId);
 *   - use-keyframe-store per-op functions mirror natively: add/remove/move/
 *     value/interp via per-key legs; handle/preset (no per-key native op)
 *     via whole-track SET_KEYFRAME_TRACK through octavius_dispatch;
 *   - off-shell every leg resolves null and issues nothing.
 *
 * TDD: written BEFORE the legs exist. Failures prove the gap.
 *
 * RUN: node --import tsx --test tests/native-keyframe-mask-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import {
	createNativeContentRouter,
	type NativeInvoke,
} from "../src/features/editor/bridge/native-content-driver";

const HERE = dirname(fileURLToPath(import.meta.url));
const KF_STORE_SRC = join(HERE, "../src/features/editor/store/use-keyframe-store.ts");

interface Call {
	command: string;
	args: Record<string, unknown> | undefined;
}

function recordingInvoke(calls: Call[]): NativeInvoke {
	return <T>(command: string, args?: Record<string, unknown>) => {
		calls.push({ command, args });
		return Promise.resolve(true as unknown as T);
	};
}

test("keyframeAdd issues the literal with camelCase args", async () => {
	const calls: Call[] = [];
	const router = createNativeContentRouter(recordingInvoke(calls));

	await router.keyframeAdd({
		clipId: "c1",
		property: "opacity",
		timeMs: 500,
		value: 0.5,
		interpolation: "linear",
		keyframeId: "k1",
	});

	assert.deepEqual(calls, [
		{
			command: "octavius_keyframe_add",
			args: {
				clipId: "c1",
				property: "opacity",
				timeMs: 500,
				value: 0.5,
				interpolation: "linear",
				keyframeId: "k1",
			},
		},
	]);
});

test("keyframeUpdate/Remove/Move issue their literals", async () => {
	const calls: Call[] = [];
	const router = createNativeContentRouter(recordingInvoke(calls));

	await router.keyframeUpdate({ clipId: "c1", property: "opacity", keyframeId: "k1", value: 1 });
	await router.keyframeRemove({ clipId: "c1", property: "opacity", keyframeId: "k1" });
	await router.keyframeMove({ clipId: "c1", property: "opacity", keyframeId: "k1", timeMs: 750 });

	assert.deepEqual(
		calls.map((c) => c.command),
		["octavius_keyframe_update", "octavius_keyframe_remove", "octavius_keyframe_move"],
	);
	assert.deepEqual(calls[2].args, {
		clipId: "c1",
		property: "opacity",
		keyframeId: "k1",
		timeMs: 750,
	});
});

test("maskAdd/Update/Remove issue their literals", async () => {
	const calls: Call[] = [];
	const router = createNativeContentRouter(recordingInvoke(calls));
	const mask = { id: "m1", type: "oval" };

	await router.maskAdd({ clipId: "c1", mask });
	await router.maskUpdate({ clipId: "c1", maskId: "m1", mask });
	await router.maskRemove({ clipId: "c1", maskId: "m1" });

	assert.deepEqual(
		calls.map((c) => c.command),
		["octavius_mask_add", "octavius_mask_update", "octavius_mask_remove"],
	);
	assert.deepEqual(calls[0].args, { clipId: "c1", mask, effectId: null });
});

test("off-shell every per-key/per-mask leg resolves null", async () => {
	const router = createNativeContentRouter(() => null);
	assert.equal(
		await router.keyframeAdd({ clipId: "c", property: "p", timeMs: 0, value: 0 }),
		null,
	);
	assert.equal(await router.maskRemove({ clipId: "c", maskId: "m" }), null);
});

test("keyframe store per-op functions mirror natively (no silent local-only edits)", () => {
	// Static guards: add/remove/move/value/interp mirror per-key; handle/preset
	// (no per-key native op exists) mirror the whole track via octavius_dispatch.
	const src = readFileSync(KF_STORE_SRC, "utf8");
	for (const leg of ["keyframeAdd(", "keyframeRemove(", "keyframeMove(", "keyframeUpdate("]) {
		assert.ok(
			src.includes(leg),
			`use-keyframe-store must mirror per-key edits natively (${leg})`,
		);
	}
	assert.ok(
		src.includes("SET_KEYFRAME_TRACK") || src.includes("setKeyframeTrack"),
		"use-keyframe-store must keep the whole-track path for handle/preset edits",
	);
});

test("K1: per-key mirrors pair with a local-only whole-track leg", () => {
	// One edit must reach the native store once. Per-key ops mirror through
	// the per-key endpoints, so their whole-track dispatch must stay local;
	// only handle/preset ops (no per-key endpoint) cross via the facade.
	// The sixth local-only leg is `rollbackKeyframeTrack`'s re-sync after a
	// failed per-key mirror — it repairs the local projection and must not
	// open a second native write.
	const src = readFileSync(KF_STORE_SRC, "utf8");
	const localOnly = src.match(/syncToEngine\(clipId, property, true\)/g) ?? [];
	const perKeyMirrors = src.match(/mirrorKeyframeOp\("/g) ?? [];
	assert.equal(localOnly.length, 6, "five per-key ops plus the rollback re-sync keep the local-only leg");
	assert.equal(perKeyMirrors.length, 5, "five per-key ops mirror natively");
	assert.equal(
		/syncToEngine\(clipId, property\);\s*\n\s*(?:const \w+ = )?[^\n]*\n?\s*mirrorKeyframeOp\(/.test(src),
		false,
		"a per-key mirror must not follow a facade whole-track dispatch",
	);
});
