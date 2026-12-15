/**
 * tests/native-readback-cost-contract.test.ts
 *
 * The readback is EXPENSIVE and it is called from animation loops.
 *
 * THE DEFECT THIS GUARDS
 * ----------------------
 * `readLatestNativeFrame` memoises by `sequence`, which reads like it makes
 * polling cheap. It does not: the memoisation only skips the *decode*. Every
 * call still issues `octavius_preview_readback` and still allocates the base64
 * payload — about 1.2 MB of string per frame at the default 640x360.
 *
 * The scope consumers (`scopes-grid`, `embedded-scopes`, `video-scopes-panel`)
 * each run their own `requestAnimationFrame` loop, and each was calling it once
 * per frame. That is up to three concurrent full-frame transfers per frame at
 * 60 Hz — hundreds of MB/s of garbage. Observed in the real app as: dragging
 * any panel resize handle makes the editor completely unresponsive and then
 * crashes the WebView.
 *
 * So two properties are asserted structurally, because the failure mode is a
 * silent performance regression that no functional test notices:
 *
 *   1. the scopes capture path is rate-limited and shared, not polled raw;
 *   2. the delivered frame is downscaled to scope resolution before the
 *      O(pixels) compute, instead of handing it a full-size frame.
 *
 * RUN: node --import tsx --test tests/native-readback-cost-contract.test.ts
 */

import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

const here = join(import.meta.dirname ?? ".", "..");

function read(rel: string): string {
	// The panel may be split into a module directory; fall back to joining the
	// parts if the original single file is no longer present.
	const single = join(here, rel);
	try {
		return readFileSync(single, "utf8");
	} catch {
		// <module>.tsx -> <module>/index.tsx + part_N.tsx
		const dir = rel.replace(/\.tsx$|\.ts$/, "");
		const children = readdirSync(join(here, dir), { withFileTypes: true });
		const joined = children
			.filter((d) => d.isFile() && /\.(ts|tsx)$/.test(d.name))
			.sort()
			.map((d) => readFileSync(join(here, dir, d.name), "utf8"));
		return joined.join("\n");
	}
}

/** Strip comments so prose about a symbol cannot satisfy a code assertion. */
function code(src: string): string {
	return src
		.replace(/\/\*[\s\S]*?\*\//g, "")
		.replace(/(^|[^:])\/\/.*$/gm, "$1");
}

const READBACK = "src/features/editor/preview-readback/preview-readback.ts";
const SCOPES = "src/features/editor/panels/video-scopes/compute-scopes.ts";

const SCOPE_CONSUMERS = [
	// color-workspace/scopes-grid + embedded-scopes quarantined in dead-code
	// Phase 1 (dead color workspace shell, never mounted).
	"src/features/editor/panels/video-scopes-panel.tsx",
];

test("a shared, rate-limited sampler exists for loop consumers", () => {
	const src = read(READBACK);
	assert.ok(
		src.includes("export function sampleNativeFrameThrottled"),
		`${READBACK} must export sampleNativeFrameThrottled — a loop consumer has no ` +
			`other way to bound the transfer rate`,
	);
});

test("the sampler both de-duplicates in-flight transfers and bounds the rate", () => {
	const src = code(read(READBACK));
	// One outstanding transfer, shared by all concurrent callers.
	assert.ok(
		src.includes("throttleInFlight"),
		"the sampler must share a single in-flight transfer between callers",
	);
	// A time gate, so the rate does not track the display refresh rate.
	assert.ok(
		/throttleLastAt\s*\+\s*<|now\s*-\s*throttleLastAt\s*</.test(src),
		"the sampler must refuse a transfer inside the interval",
	);
	assert.ok(
		/READBACK_THROTTLE_MS\s*=\s*\d+/.test(src),
		"the default interval must be a named constant so it is tunable and visible",
	);
});

test("the raw readback documents that it is NOT cheap to poll", () => {
	// Prose is load-bearing here: the single most likely future "simplification"
	// is a loop calling the raw readback because the memoisation looks free.
	const src = read(READBACK);
	assert.match(
		src,
		/sampleNativeFrameThrottled/,
		`${READBACK} must point loop consumers at the throttled sampler`,
	);
	assert.match(
		src,
		/memoisation below avoids the \*decode\*, not the \*transfer\*/,
		`${READBACK} must state that the memoisation does not skip the transfer`,
	);
});

test("every scope consumer captures through the throttled path", () => {
	for (const rel of SCOPE_CONSUMERS) {
		const src = read(rel);
		assert.ok(
			src.includes("captureFrameForScopes"),
			`${rel} must capture scopes via captureFrameForScopes`,
		);
		// None of them may reach for the raw readback directly.
		assert.ok(
			!src.includes("readLatestNativeFrame"),
			`${rel} must not call readLatestNativeFrame directly — it issues a ` +
				`full-frame IPC per call and these run in requestAnimationFrame loops`,
		);
	}
});

test("the scopes capture uses the throttled sampler", () => {
	const src = code(read(SCOPES));
	assert.ok(
		src.includes("sampleNativeFrameThrottled("),
		`${SCOPES} must sample through sampleNativeFrameThrottled`,
	);
	assert.ok(
		!src.includes("readLatestNativeFrame("),
		`${SCOPES} must not call the raw readback from a loop`,
	);
});

test("the delivered frame is downscaled before the O(pixels) scope compute", () => {
	const src = read(SCOPES);
	// computeScopes iterates every pixel with ~10 writes each. Handing it a
	// 640x360 frame instead of 320x180 quadruples the work per tick for detail
	// the 320-wide scope grids cannot show.
	assert.ok(
		src.includes("downscaleToScopeResolution"),
		`${SCOPES} must downscale the frame to scope resolution before computing`,
	);
	assert.ok(
		/CAPTURE_WIDTH\s*=\s*320/.test(src),
		"the scope capture width must remain the documented 320",
	);
});

test("scope consumers skip the recompute when the frame has not advanced", () => {
	// Without this guard the loop recomputes on every animation frame —
	// including every frame of a resize drag — even when the pixels are
	// identical, which is what made panel resizing unresponsive.
	for (const rel of SCOPE_CONSUMERS) {
		const src = read(rel);
		assert.ok(
			/lastSequence/.test(src),
			`${rel} must track the delivered frame sequence and skip an unchanged ` +
				`recompute`,
		);
		assert.ok(
			/sequence\s*===\s*lastSequence|sequence\s*!==\s*lastSequence/.test(src),
			`${rel} must compare the incoming sequence against the last one`,
		);
	}
});

test("the dead .player-container capture path is gone", () => {
	// Phase 3 removed the Remotion player, so a DOM query for `.player-container`
	// always returned null. `video-scopes-panel` still called that synchronous
	// path per frame, which meant the panel silently drew nothing at all.
	const src = code(read(SCOPES));
	assert.ok(
		!src.includes("player-container"),
		`${SCOPES} must not query .player-container — the Remotion player that ` +
			`provided it was deleted in Phase 3, so the path is dead code`,
	);
	assert.ok(
		!src.includes("captureFrameFromPlayer"),
		`${SCOPES} must not export the dead synchronous DOM capture`,
	);
});
