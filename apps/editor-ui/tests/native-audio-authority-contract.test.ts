/**
 * tests/native-audio-authority-contract.test.ts
 *
 * Native audio authority: in the shell a clip with `nativePath` is natively
 * playable, and an asset-protocol `src` is just the webview alias of that
 * same file — one engine, one file — so it must never stand the native sink
 * down. Only a genuinely web-playable second source (`blob:`, `objectUrl`,
 * `previewUrl`, remote `http(s):`, …) alongside a native path counts as
 * double coverage.
 *
 * THE CONTRACT:
 *   - extracted companion (asset-alias src + nativePath, video muted) →
 *     NOT double-covered → the native sink drives;
 *   - true migration bug (blob src + nativePath) → still double-covered →
 *     the deliberate degraded stand-down is preserved verbatim
 *     (`double-covered-clip`, still a revision, never a re-record).
 *
 * RUN: node --import tsx --test tests/native-audio-authority-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import { engineStore } from "../src/features/editor/engine/engine-core";
import { addClip, deleteClips } from "../src/features/editor/engine/commands";
import { hasDoubleCoveredClips } from "../src/features/editor/player/native-audio-driver";

const trackId = Object.keys(engineStore.getState().tracks)[0] ?? "v1";

let seq = 0;
function seedClip(details: Record<string, unknown>): string {
	const id = `authority_${Date.now()}_${seq++}`;
	engineStore.dispatch(
		addClip(
			{
				id,
				type: "audio",
				trackId,
				name: id,
				display: { from: 0, to: 5000 },
				trim: { from: 0, to: 5000 },
				transform: {
					x: 0, y: 0, scaleX: 1, scaleY: 1,
					rotate: 0, opacity: 1, flipX: false, flipY: false,
					anchorX: 0.5, anchorY: 0.5,
				},
				details,
				appliedEffects: [],
				effectIds: [],
				keyframeIds: [],
			} as never,
			trackId,
		),
	);
	return id;
}

function cleanup(ids: string[]): void {
	engineStore.dispatch(deleteClips(ids));
}

test("extracted companion (asset src + nativePath) is native-authoritative", () => {
	const id = seedClip({
		src: "http://asset.localhost/C%3A%5Cproj%5Cassets%5Ctake.wav",
		nativePath: "C:\\proj\\assets\\take.wav",
		volume: 100,
		audioSourceType: "extracted",
	});
	try {
		assert.equal(
			hasDoubleCoveredClips(),
			false,
			"an asset-protocol src is the same file, not a second engine",
		);
	} finally {
		cleanup([id]);
	}
});

test("asset alias on any host form is the same file, not a second engine", () => {
	const ids = [
		seedClip({
			src: "https://asset.localhost/C%3A%5Cproj%5Cassets%5Ca.wav",
			nativePath: "C:\\proj\\assets\\a.wav",
		}),
		seedClip({
			src: "asset://localhost/proj/assets/b.wav",
			nativePath: "/proj/assets/b.wav",
		}),
	];
	try {
		assert.equal(hasDoubleCoveredClips(), false);
	} finally {
		cleanup(ids);
	}
});

test("a true second source (blob + nativePath) is still double coverage", () => {
	const id = seedClip({
		src: "blob:http://localhost/abc-def",
		nativePath: "C:\\proj\\assets\\take.wav",
	});
	try {
		assert.equal(
			hasDoubleCoveredClips(),
			true,
			"a web-playable src next to a native path must still stand down",
		);
	} finally {
		cleanup([id]);
	}
});

test("objectUrl/previewUrl next to a native path are still double coverage", () => {
	const ids = [
		seedClip({ objectUrl: "blob:http://localhost/x", nativePath: "C:\\a.wav" }),
	];
	try {
		assert.equal(hasDoubleCoveredClips(), true);
	} finally {
		cleanup(ids);
	}
	const ids2 = [
		seedClip({ previewUrl: "https://cdn.example.com/a.mp3", nativePath: "C:\\a.wav" }),
	];
	try {
		assert.equal(hasDoubleCoveredClips(), true);
	} finally {
		cleanup(ids2);
	}
});
