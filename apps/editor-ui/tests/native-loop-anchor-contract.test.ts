/**
 * tests/native-loop-anchor-contract.test.ts
 *
 * Contract tests for the frontend half of mark-in/out looping.
 *
 * WHY THESE EXIST
 * ---------------
 * `octavius://playback-anchor` now carries `loop_enabled` / `loop_in_ms` /
 * `loop_out_ms` alongside the playhead it anchors. The Rust `PlaybackEngine`
 * folds the transport position at the out point (`loop_wrap`), so the browser's
 * rAF-derived playhead must apply the *same* fold or the displayed position
 * runs past the out point while the frames and store wrap.
 *
 * These tests pin the fold in `deriveAnchorPlayheadMs` against the engine's
 * exact arithmetic:
 *   - usable loop  = enabled AND out > in
 *   - fold         = in + (raw - out) % span   (overshoot preserved)
 * and prove the non-looping / paused / degenerate-anchor paths still fall back
 * to plain linear extrapolation.
 *
 * RUN: node --import tsx --test tests/native-loop-anchor-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { deriveAnchorPlayheadMs } from "../src/features/editor/player/native-playhead-anchor";
import type { NativePlaybackAnchor } from "../src/features/editor/player/native-transport";

/**
 * Build an anchor with a fixed base. With `anchor_playhead_ms: 0`,
 * `receivedAtMs: 0` and `playback_rate: 1` the raw extrapolated value equals
 * `nowMs`, which lets each test state the raw position directly.
 */
function anchor(overrides: Partial<NativePlaybackAnchor> = {}): NativePlaybackAnchor {
	return {
		sequence: 1,
		anchor_playhead_ms: 0,
		anchor_epoch_ms: 0,
		playback_rate: 1,
		playing: true,
		loop_enabled: true,
		loop_in_ms: 0,
		loop_out_ms: 1_600,
		...overrides,
	};
}

function derive(a: NativePlaybackAnchor, nowMs: number): number {
	return deriveAnchorPlayheadMs(a, 0, nowMs);
}

// ---------------------------------------------------------------------------
// The fold itself.
// ---------------------------------------------------------------------------

test("a position before the out point is returned unchanged", () => {
	assert.equal(derive(anchor(), 1_599), 1_599);
});

test("the exact out point folds to the in point (not to the out point)", () => {
	// raw === out must map to in. Mapping it to out would repeat the out frame
	// every wrap; skipping the fold would let the playhead rest past the loop.
	assert.equal(derive(anchor(), 1_600), 0);
});

test("an overshoot past the out point wraps preserving the overshoot", () => {
	assert.equal(derive(anchor(), 1_700), 100);
	assert.equal(derive(anchor(), 1_600 + 999), 999);
});

test("repeated wraps keep landing on the same modulus", () => {
	assert.equal(derive(anchor(), 1_600 * 3 + 500), 500);
	assert.equal(derive(anchor(), 1_600 * 7 + 1_234), 1_234);
});

test("a non-zero in point shifts the folded position", () => {
	const a = anchor({ loop_in_ms: 500, loop_out_ms: 1_500 });
	assert.equal(derive(a, 1_500), 500); // exact out -> in
	assert.equal(derive(a, 1_600), 600); // 100 ms overshoot
	assert.equal(derive(a, 1_500 + 1_000 * 2 + 250), 750);
});

test("playback_rate != 1 is folded after rate scaling", () => {
	const a = anchor({ playback_rate: 2 });
	// 900 ms elapsed * rate 2 = 1800 raw -> 200 past the out point.
	assert.equal(derive(a, 900), 200);
	assert.equal(derive(a, 800), 0); // raw 1600 -> exact out -> in
});

// ---------------------------------------------------------------------------
// Fallbacks: anything that is not a usable loop extrapolates linearly.
// ---------------------------------------------------------------------------

test("looping disabled returns the raw extrapolation", () => {
	assert.equal(derive(anchor({ loop_enabled: false }), 5_000), 5_000);
});

test("out <= in is an invalid range and does not fold", () => {
	assert.equal(derive(anchor({ loop_in_ms: 1_600, loop_out_ms: 1_000 }), 5_000), 5_000);
	assert.equal(derive(anchor({ loop_in_ms: 1_000, loop_out_ms: 1_000 }), 5_000), 5_000);
});

test("NaN loop bounds fail the range check instead of poisoning the result", () => {
	const nanOut = derive(anchor({ loop_out_ms: Number.NaN }), 5_000);
	const nanIn = derive(anchor({ loop_in_ms: Number.NaN }), 5_000);
	assert.ok(Number.isFinite(nanOut), `NaN out bound must not produce NaN (got ${nanOut})`);
	assert.ok(Number.isFinite(nanIn), `NaN in bound must not produce NaN (got ${nanIn})`);
	assert.equal(nanOut, 5_000);
	assert.equal(nanIn, 5_000);
});

test("a paused anchor is not folded (the engine froze the wrapped position)", () => {
	// `playing: false` makes the rate zero, so the derived value is the anchor
	// itself even though it sits outside the loop; folding it would move the
	// frozen position on every read.
	assert.equal(derive(anchor({ playing: false, anchor_playhead_ms: 9_000 }), 50_000), 9_000);
});

test("a negative in point never yields a negative playhead", () => {
	const a = anchor({ loop_in_ms: -500, loop_out_ms: 100 });
	assert.equal(derive(a, 200), 0);
});

// ---------------------------------------------------------------------------
// Structural: the fold must stay display-only (no transport/engine coupling).
// ---------------------------------------------------------------------------

test("the anchor module imports the fold from no engine or transport mutator", () => {
	// The browser must never re-enter the transport here; it only reads the
	// anchor. Guarding the import surface keeps this a pure derivation.
	const src = readFileSync(
		join(process.cwd(), "src/features/editor/player/native-playhead-anchor.ts"),
		"utf8",
	);
	for (const forbidden of ["invoke(", "driveNativeTransport", "setPlayhead"]) {
		assert.ok(!src.includes(forbidden), `anchor derivation must not call ${forbidden}`);
	}
});