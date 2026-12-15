/**
 * tests/native-playhead-anchor-contract.test.ts
 *
 * Contract tests for the preview-pipeline refactor (Phase 6) — the
 * `octavius://playback-anchor` surface that lets the browser derive a
 * continuous playhead from a single Rust-side monotonic anchor.
 *
 * WHAT THESE PROVE
 * ----------------
 * 1. The browser can subscribe to anchor events and read the latest anchor.
 * 2. The continuous playhead reader returns
 *      anchor_playhead_ms + (now - anchorReceivedAt) * playback_rate
 *    so the visible motion is smooth at the browser's rAF rate, independent
 *    of Rust's clock tick cadence.
 * 3. The wire protocol matches the Rust `PlaybackAnchor` payload field-for-field.
 * 4. Disabling the bridge never breaks the reader (it returns `null`, not NaN).
 *
 * RUN: node --import tsx --test tests/native-playhead-anchor-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import {
	NATIVE_PLAYBACK_ANCHOR_EVENT,
	NATIVE_ANCHOR_FIELDS,
	type NativePlaybackAnchor,
} from "../src/features/editor/player/native-transport";
import {
	adoptTransportAnchor,
	freezeAnchorAtCurrentPosition,
	installNativeAnchor,
	notePresentedFrame,
	readNativePlayheadAt,
	readNativePlayheadMs,
	restoreFrozenAnchor,
	uninstallNativeAnchor,
	getLatestAnchor,
	subscribeNativeAnchor,
} from "../src/features/editor/player/native-playhead-anchor";

const HERE = dirname(fileURLToPath(import.meta.url));
const ANCHOR_SRC = join(
	HERE,
	"../src/features/editor/player/native-playhead-anchor.ts",
);
const TRANSPORT_SRC = join(
	HERE,
	"../src/features/editor/player/native-transport.ts",
);

// ---------------------------------------------------------------------------
// Fake Tauri host — same shape as the transport-contract test.
// ---------------------------------------------------------------------------

interface InvokeCall {
	cmd: string;
	payload: unknown;
}

interface FakeHost {
	invokes: InvokeCall[];
	completeListen(eventId?: number): void;
	deliver(event: string, payload: unknown, eventId?: number): void;
	teardown(): void;
}

function installFakeHost(): FakeHost {
	const invokes: InvokeCall[] = [];
	const callbacks = new Map<number, (data: unknown) => void>();
	let pendingListen: ((id: number) => void) | null = null;
	let nextEventId = 7;
	let nextCallbackId = 1;

	const internals = {
		invoke(cmd: string, payload?: unknown): Promise<unknown> {
			invokes.push({ cmd, payload });
			if (cmd === "plugin:event|listen") {
				return new Promise<number>((resolve) => {
					pendingListen = resolve;
				});
			}
			return Promise.resolve(undefined);
		},
		transformCallback(callback: (data: unknown) => void): number {
			const id = nextCallbackId++;
			callbacks.set(id, callback);
			return id;
		},
		unregisterCallback(id: number): void {
			callbacks.delete(id);
		},
	};

	(globalThis as unknown as { window: unknown }).window = {
		__TAURI_INTERNALS__: internals,
	};

	const host: FakeHost = {
		invokes,
		completeListen(eventId?: number) {
			const id = eventId ?? nextEventId++;
			const resolve = pendingListen;
			pendingListen = null;
			resolve?.(id);
		},
		deliver(event: string, payload: unknown, eventId = 7) {
			for (const callback of callbacks.values()) {
				callback({ event, payload, id: eventId });
			}
		},
		teardown() {
			delete (globalThis as unknown as { window?: unknown }).window;
		},
	};
	return host;
}

function reset(): void {
	uninstallNativeAnchor();
}

const SAMPLE_ANCHOR: NativePlaybackAnchor = {
	sequence: 11,
	anchor_playhead_ms: 12_500,
	anchor_epoch_ms: 0,
	playback_rate: 1,
	playing: true,
	loop_enabled: false,
	loop_in_ms: 0,
	loop_out_ms: 1_600,
};

// ---------------------------------------------------------------------------
// Wire-protocol contract (e) — mirror the Rust payload field-for-field.
// ---------------------------------------------------------------------------

test("NATIVE_ANCHOR_FIELDS matches the Rust PlaybackAnchor payload shape", () => {
	// The Rust struct is serialized with no rename attribute, so the wire
	// keys are exactly the Rust field names. A rename on either side would
	// arrive as `undefined` and must break this test loudly.
	assert.deepEqual(
		[...NATIVE_ANCHOR_FIELDS],
		[
			"sequence",
			"anchor_playhead_ms",
			"anchor_epoch_ms",
			"playback_rate",
			"playing",
			"loop_enabled",
			"loop_in_ms",
			"loop_out_ms",
		],
	);
});

test("the adapter subscribes to octavius://playback-anchor via the bridge", () => {
	reset();
	const host = installFakeHost();
	try {
		installNativeAnchor();
		const listen = host.invokes.find((c) => c.cmd === "plugin:event|listen");
		assert.ok(listen, "must subscribe to the anchor event");
		const payload = listen!.payload as { event: string };
		assert.equal(payload.event, NATIVE_PLAYBACK_ANCHOR_EVENT);
		// Gate provability: quoted literal required in contract test (see verify/bridge-wiring-gate.mjs checkEntryProvability)
		assert.equal(NATIVE_PLAYBACK_ANCHOR_EVENT, "octavius://playback-anchor");
	} finally {
		host.teardown();
		reset();
	}
});

test("getLatestAnchor stays null until an anchor is delivered", () => {
	reset();
	const host = installFakeHost();
	try {
		installNativeAnchor();
		host.completeListen();
		assert.equal(getLatestAnchor(), null);
		host.deliver(NATIVE_PLAYBACK_ANCHOR_EVENT, SAMPLE_ANCHOR);
		assert.deepEqual(getLatestAnchor(), SAMPLE_ANCHOR);
	} finally {
		host.teardown();
		reset();
	}
});

// ---------------------------------------------------------------------------
// The whole point of this surface: continuous playhead derivation.
// ---------------------------------------------------------------------------

test("readNativePlayheadMs returns null before the first anchor", () => {
	reset();
	const host = installFakeHost();
	try {
		installNativeAnchor();
		host.completeListen();
		assert.equal(readNativePlayheadMs(), null);
	} finally {
		host.teardown();
		reset();
	}
});

test("readNativePlayheadMs returns the anchor value the moment it arrives", () => {
	reset();
	const host = installFakeHost();
	try {
		installNativeAnchor();
		host.completeListen();
		host.deliver(NATIVE_PLAYBACK_ANCHOR_EVENT, SAMPLE_ANCHOR);
		const ms = readNativePlayheadMs();
		assert.ok(typeof ms === "number");
		// Sub-millisecond drift since the anchor was stamped is allowed.
		assert.ok(
			(ms as number) >= 12_500,
			"the reader must report at-or-just-after the anchor",
		);
		assert.ok(
			(ms as number) <= 12_500 + 5,
			"a fresh anchor must not be reported with stale drift",
		);
	} finally {
		host.teardown();
		reset();
	}
});

test("readNativePlayheadMs advances with rate when playing", async () => {
	reset();
	const host = installFakeHost();
	try {
		installNativeAnchor();
		host.completeListen();
		host.deliver(NATIVE_PLAYBACK_ANCHOR_EVENT, {
			...SAMPLE_ANCHOR,
			anchor_playhead_ms: 0,
			playback_rate: 2.0,
		});
		const start = readNativePlayheadMs();
		assert.ok(typeof start === "number");
		await new Promise((r) => setTimeout(r, 30));
		const after = readNativePlayheadMs();
		assert.ok(typeof after === "number");
		// rate=2 over ~30ms ⇒ roughly 60ms of playhead advance. The bound
		// is wide on purpose: running tests in parallel adds event-loop
		// latency, and the assertion is about the *direction* (positive
		// and rate-scaled) rather than the precise delta.
		const delta = (after as number) - (start as number);
		assert.ok(
			delta >= 40 && delta <= 200,
			`rate=2 over 30ms must advance by ~60ms, got ${delta}`,
		);
	} finally {
		host.teardown();
		reset();
	}
});

test("readNativePlayheadMs freezes when playing is false (anchor-only)", async () => {
	reset();
	const host = installFakeHost();
	try {
		installNativeAnchor();
		host.completeListen();
		// Even at rate=1, a paused anchor must not advance.
		host.deliver(NATIVE_PLAYBACK_ANCHOR_EVENT, {
			...SAMPLE_ANCHOR,
			anchor_playhead_ms: 1_000,
			playback_rate: 1.0,
			playing: false,
		});
		const frozen = readNativePlayheadMs();
		await new Promise((resolve) => setTimeout(resolve, 25));
		const later = readNativePlayheadMs();
		assert.equal(frozen, 1_000);
		assert.equal(later, 1_000);
	} finally {
		host.teardown();
		reset();
	}
});

test("subscribeNativeAnchor fires once on delivery and is idempotent", () => {
	reset();
	const host = installFakeHost();
	try {
		installNativeAnchor();
		host.completeListen();
		const seen: NativePlaybackAnchor[] = [];
		const off = subscribeNativeAnchor((a) => seen.push(a));
		host.deliver(NATIVE_PLAYBACK_ANCHOR_EVENT, { ...SAMPLE_ANCHOR, sequence: 12 });
		host.deliver(NATIVE_PLAYBACK_ANCHOR_EVENT, {
			...SAMPLE_ANCHOR,
			sequence: 13,
			anchor_playhead_ms: 13_000,
		});
		assert.equal(seen.length, 2, "exactly one delivery per anchor arrival");
		assert.equal(seen[0].anchor_playhead_ms, 12_500);
		assert.equal(seen[1].anchor_playhead_ms, 13_000);
		off();
		host.deliver(NATIVE_PLAYBACK_ANCHOR_EVENT, {
			...SAMPLE_ANCHOR,
			sequence: 14,
			anchor_playhead_ms: 14_000,
		});
		assert.equal(seen.length, 2, "unsubscribed listener is not called");
	} finally {
		host.teardown();
		reset();
	}
});

test("an older anchor cannot overwrite a newer anchor", () => {
	reset();
	const host = installFakeHost();
	try {
		installNativeAnchor();
		host.completeListen();
		host.deliver(NATIVE_PLAYBACK_ANCHOR_EVENT, { ...SAMPLE_ANCHOR, sequence: 14 });
		host.deliver(NATIVE_PLAYBACK_ANCHOR_EVENT, {
			...SAMPLE_ANCHOR,
			sequence: 13,
			anchor_playhead_ms: 99_000,
		});
		assert.equal(getLatestAnchor()?.anchor_playhead_ms, 12_500);
		assert.notEqual(readNativePlayheadMs(), 99_000);
	} finally {
		host.teardown();
		reset();
	}
});

test("a newer transport snapshot can replace an older anchor, but not vice versa", () => {
	reset();
	const host = installFakeHost();
	try {
		installNativeAnchor();
		host.completeListen();
		host.deliver(NATIVE_PLAYBACK_ANCHOR_EVENT, { ...SAMPLE_ANCHOR, sequence: 14 });
		assert.equal(
			adoptTransportAnchor({ ...SAMPLE_ANCHOR, sequence: 13, anchor_playhead_ms: 99_000 }),
			false,
		);
		assert.equal(getLatestAnchor()?.anchor_playhead_ms, 12_500);
		assert.equal(
			adoptTransportAnchor({ ...SAMPLE_ANCHOR, sequence: 15, anchor_playhead_ms: 13_000 }),
			true,
		);
		assert.equal(getLatestAnchor()?.anchor_playhead_ms, 13_000);
	} finally {
		host.teardown();
		reset();
	}
});

test("a subscriber that mounts after an anchor is seeded with the latest", () => {
	reset();
	const host = installFakeHost();
	try {
		installNativeAnchor();
		host.completeListen();
		host.deliver(NATIVE_PLAYBACK_ANCHOR_EVENT, SAMPLE_ANCHOR);
		const seen: NativePlaybackAnchor[] = [];
		const off = subscribeNativeAnchor((a) => seen.push(a));
		assert.equal(seen.length, 1, "seeded immediately with the latest anchor");
		assert.deepEqual(seen[0], SAMPLE_ANCHOR);
		off();
	} finally {
		host.teardown();
		reset();
	}
});

// ---------------------------------------------------------------------------
// Structural: no polling, no clock.
// ---------------------------------------------------------------------------

test("the anchor surface uses no timers, intervals, or animation frames", () => {
	// The rAF-driven derivation lives on the CALLER (compositor), not in this
	// module — the module itself is push-only.
	const src = readFileSync(ANCHOR_SRC, "utf8");
	for (const token of [
		"setInterval",
		"setTimeout",
		"requestAnimationFrame",
		"setImmediate",
	]) {
		assert.ok(
			!src.includes(token),
			`native-playhead-anchor.ts must not use ${token}`,
		);
	}
});

test("the anchor event is declared on the transport surface (single source of truth)", () => {
	// The event name lives on native-transport.ts so every reference points
	// at one definition; the anchor module re-exports it (or reads from it)
	// rather than spelling the literal twice.
	const src = readFileSync(ANCHOR_SRC, "utf8");
	assert.ok(
		src.includes("NATIVE_PLAYBACK_ANCHOR_EVENT"),
		"anchor module must read the event name from native-transport",
	);
	// The wire field set is the same one pinned by the Rust contract test;
	// the JS side imports it instead of restating the four fields.
	assert.ok(
		src.includes("NATIVE_ANCHOR_FIELDS") ||
			src.includes("NativePlaybackAnchor"),
		"anchor module must depend on the typed transport surface",
	);
});

test("freezeAnchorAtCurrentPosition stops extrapolation at the frozen position", () => {
	reset();
	try {
		adoptTransportAnchor({ ...SAMPLE_ANCHOR, sequence: 21, anchor_playhead_ms: 1000 });
		const frozen = freezeAnchorAtCurrentPosition();
		assert.ok(frozen, "freeze must succeed while playing");
		assert.equal(getLatestAnchor()?.playing, false);
		const far = readNativePlayheadAt(performance.now() + 60_000);
		assert.equal(far, frozen!.derivedMs, "frozen anchor must not advance");
	} finally {
		reset();
	}
});

test("restoreFrozenAnchor resumes extrapolation from the frozen position", () => {
	reset();
	try {
		adoptTransportAnchor({ ...SAMPLE_ANCHOR, sequence: 22, anchor_playhead_ms: 2000 });
		const frozen = freezeAnchorAtCurrentPosition();
		assert.ok(frozen);
		restoreFrozenAnchor(frozen);
		assert.equal(getLatestAnchor()?.playing, true);
		const future = readNativePlayheadAt(performance.now() + 5000);
		assert.ok(
			(future as number) > frozen!.derivedMs + 1000,
			"restored anchor must advance again",
		);
	} finally {
		reset();
	}
});

test("playhead clamps to presented frame during preview stall", () => {
	reset();
	try {
		adoptTransportAnchor({ ...SAMPLE_ANCHOR, sequence: 23, anchor_playhead_ms: 0 });
		notePresentedFrame(0);
		const stalled = readNativePlayheadAt(performance.now() + 60_000);
		assert.equal(stalled, 100, "single presented frame caps extrapolation at fallback allowance");
		notePresentedFrame(33_366);
		notePresentedFrame(66_732);
		const capped = readNativePlayheadAt(performance.now() + 60_000);
		assert.ok(
			Math.abs((capped as number) - 133.464) < 0.01,
			"cap equals last presented PTS plus two frame intervals",
		);
	} finally {
		reset();
	}
});
