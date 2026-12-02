/**
 * tests/native-seek-session-contract.test.ts
 *
 * Contract tests for the SEEKING interaction state — the missing third leg
 * of the transport state machine (`PLAYING / PAUSED / SEEKING`).
 *
 * WHAT THESE PROVE
 * ----------------
 *   - a drag captures whether playback was active, so the release resumes
 *     exactly that state (`transport_seek` pauses by design);
 *   - while a native seek session is active, stale event ticks cannot move
 *     the playhead backward under the pointer — but command responses (the
 *     seek's own newer sequence) still apply;
 *   - the browser's rAF playhead clock stands down while seeking, so it
 *     cannot overwrite the dragged position between ticks;
 *   - a web-only drag keeps legacy behavior bit-identical (no suppression).
 *
 * RUN: node --import tsx --test tests/native-seek-session-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
	applyNativeTransport,
	beginNativeSeek,
	finishNativeSeek,
	installNativeTransportDriver,
	isNativeSeeking,
	noteNativeSeek,
	uninstallNativeTransportDriver,
	__resetNativeSeekForTests,
} from "../src/features/editor/player/native-transport-driver";
import {
	beginNativeSeekSession,
	__resetNativeSeekSessionForTests,
	finishNativeSeekSession,
	isNativeSeekSessionActive,
	isNativeSeekSuppressing,
} from "../src/features/editor/player/native-seek-session";
import {
	__resetNativePlayheadClockForTests,
	livePlayheadRef,
	setNativePlayheadAuthority,
	stepNativePlayheadClock,
} from "../src/features/editor/player/live-playhead";
import { adoptTransportAnchor } from "../src/features/editor/player/native-playhead-anchor";
import { engineStore } from "../src/features/editor/engine/engine-core";
import { setPlayhead, setPlaying } from "../src/features/editor/engine/commands";
import type { NativePlaybackTransport } from "../src/features/editor/player/native-transport";
import {
	getVisibleNativePreviewImage,
	installNativePreview,
	publishNativePreviewImage,
	setNativePreviewGate,
	uninstallNativePreview,
} from "../src/features/editor/player/native-preview";

function transport(overrides: Partial<NativePlaybackTransport> = {}): NativePlaybackTransport {
	return {
		sequence: 11,
		playing: true,
		playhead_ms: 1234.5,
		playback_rate: 1,
		loop_enabled: false,
		loop_in_ms: 0,
		loop_out_ms: 5000,
		...overrides,
	};
}

/** A minimal fake Tauri host: event subscription + tick delivery. */
function installFakeHost(): {
	completeListen(eventId?: number): void;
	deliver(payload: NativePlaybackTransport): void;
	teardown(): void;
} {
	const callbacks = new Map<number, (data: unknown) => void>();
	let nextCallbackId = 1;
	let pendingListen: ((id: number) => void) | null = null;

	(globalThis as unknown as { window: unknown }).window = {
		__TAURI_INTERNALS__: {
			invoke(command: string): Promise<unknown> {
				if (command === "plugin:event|listen") {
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
		},
	};

	return {
		completeListen(eventId = 1) {
			const resolve = pendingListen;
			pendingListen = null;
			resolve?.(eventId);
		},
		deliver(payload) {
			for (const callback of callbacks.values()) {
				callback({ event: "octavius://playback-tick", payload, id: 1 });
			}
		},
		teardown() {
			delete (globalThis as unknown as { window?: unknown }).window;
		},
	};
}

function flush(): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, 0));
}

function reset(): void {
	uninstallNativeTransportDriver();
	uninstallNativePreview();
	__resetNativeSeekForTests();
	__resetNativeSeekSessionForTests();
	setNativePlayheadAuthority(false);
}

// ---------------------------------------------------------------------------
// Session lifecycle — capture, target, release
// ---------------------------------------------------------------------------

test("begin captures playback state; finish reports resume + target", () => {
	reset();
	engineStore.dispatch(setPlaying(true), { skipHistory: true });
	try {
		assert.equal(isNativeSeeking(), false, "precondition: idle");
		beginNativeSeek();
		assert.equal(isNativeSeeking(), true);
		assert.equal(isNativeSeekSessionActive(), true);

		// A nested begin keeps the first state — the gesture started playing.
		engineStore.dispatch(setPlaying(false), { skipHistory: true });
		beginNativeSeek();
		engineStore.dispatch(setPlayhead(5000), { skipHistory: true });
		noteNativeSeek();

		const done = finishNativeSeek();
		assert.equal(done.resume, true, "the drag began during playback");
		assert.equal(done.targetMs, 5000, "the release commits the noted target");
		assert.equal(isNativeSeeking(), false, "the session ends on release");
	} finally {
		engineStore.dispatch(setPlaying(false), { skipHistory: true });
		reset();
	}
});

test("a drag that begins paused stays paused on release", () => {
	reset();
	engineStore.dispatch(setPlaying(false), { skipHistory: true });
	try {
		beginNativeSeek();
		engineStore.dispatch(setPlayhead(2000), { skipHistory: true });
		noteNativeSeek();
		const done = finishNativeSeek();
		assert.equal(done.resume, false);
		assert.equal(done.targetMs, 2000);
	} finally {
		reset();
	}
});

test("finishing an idle session reports nothing to resume", () => {
	reset();
	assert.deepEqual(finishNativeSeek(), { targetMs: null, resume: false });
	assert.equal(finishNativeSeekSession(), null);
});

// ---------------------------------------------------------------------------
// Authority — stale ticks suppressed, command responses applied
// ---------------------------------------------------------------------------

test("a stale event tick cannot snap the playhead back mid-drag", async () => {
	reset();
	const host = installFakeHost();
	try {
		installNativeTransportDriver();
		host.completeListen(1);
		await flush();

		// Playing at 1200ms: the native clock owns the playhead. The anchor
		// clock adds real elapsed milliseconds, so assert a window, not a pin.
		host.deliver(transport({ sequence: 11, playing: true, playhead_ms: 1200 }));
		assert.ok(
			Math.abs(livePlayheadRef.current - 1200) < 500,
			`precondition: tick applied (got ${livePlayheadRef.current})`,
		);

		// The user grabs the playhead and drags to 15000ms.
		engineStore.dispatch(setPlaying(true), { skipHistory: true });
		beginNativeSeek();
		engineStore.dispatch(setPlayhead(15000), { skipHistory: true });
		noteNativeSeek();

		// A late tick from the pre-drag clock arrives: suppressed.
		host.deliver(transport({ sequence: 11, playing: true, playhead_ms: 1250 }));
		assert.equal(
			engineStore.getState().ui?.playheadTime,
			15000,
			"the dragged position must survive a stale tick",
		);

		// A newer tick is suppressed too — while seeking, only command
		// responses (the seek's own sequence) may move the playhead.
		host.deliver(transport({ sequence: 12, playing: true, playhead_ms: 1300 }));
		assert.equal(engineStore.getState().ui?.playheadTime, 15000);

		const done = finishNativeSeek();
		assert.equal(done.resume, true, "the drag began during playback");
	} finally {
		engineStore.dispatch(setPlaying(false), { skipHistory: true });
		host.teardown();
		reset();
	}
});

test("a command response still applies while seeking", () => {
	reset();
	try {
		// The seek command's own answer carries a newer sequence: it IS the
		// authoritative position the drag is waiting for.
		const applied = applyNativeTransport(
			transport({ sequence: 20, playing: false, playhead_ms: 15000 }),
			"command",
		);
		assert.equal(applied, true);
		assert.equal(livePlayheadRef.current, 15000);
	} finally {
		reset();
	}
});

test("a web-only drag suppresses nothing", async () => {
	reset();
	const host = installFakeHost();
	try {
		installNativeTransportDriver();
		host.completeListen(1);
		await flush();

		// Fresh sequences: transport ordering state persists across tests in
		// this file (uninstall is a no-op when never installed), so each test
		// owns a higher sequence band.
		host.deliver(transport({ sequence: 31, playing: true, playhead_ms: 1200 }));
		// Web-only gesture: the session is active but not native, so legacy
		// ticks keep flowing exactly as before.
		__resetNativeSeekSessionForTests();
		beginNativeSeekSession({ resumeAfterSeek: false, native: false });
		assert.equal(isNativeSeekSuppressing(), false);

		host.deliver(transport({ sequence: 31, playing: true, playhead_ms: 1250 }));
		assert.ok(
			Math.abs(livePlayheadRef.current - 1250) < 500,
			`web-only ticks are untouched (got ${livePlayheadRef.current})`,
		);
	} finally {
		host.teardown();
		reset();
	}
});

// ---------------------------------------------------------------------------
// rAF clock — no overwrite between ticks while seeking
// ---------------------------------------------------------------------------

test("the rAF anchor clock stands down while seeking", () => {
	reset();
	__resetNativePlayheadClockForTests();
	setNativePlayheadAuthority(true);
	try {
		adoptTransportAnchor({
			sequence: 900,
			anchor_playhead_ms: 1000,
			anchor_epoch_ms: 0,
			playback_rate: 1,
			playing: true,
			loop_enabled: false,
			loop_in_ms: 0,
			loop_out_ms: 1_600,
		});
		const t0 = performance.now();
		assert.notEqual(stepNativePlayheadClock(t0), null, "precondition: clock runs");

		beginNativeSeekSession({ resumeAfterSeek: true, native: true });
		assert.equal(
			stepNativePlayheadClock(t0 + 100),
			null,
			"the clock must not overwrite the dragged position",
		);
	} finally {
		reset();
	}
});

// ---------------------------------------------------------------------------
// Resume retention — the last good frame stays until the stream replaces it
// ---------------------------------------------------------------------------

test("resuming playback keeps the last frame until the stream replaces it", () => {
	reset();
	installNativePreview();
	setNativePreviewGate(true);
	try {
		publishNativePreviewImage({
			width: 64,
			height: 36,
			png_base64: "AAA=",
			skipped_sources: [],
		});
		assert.notEqual(
			getVisibleNativePreviewImage(),
			null,
			"precondition: a paused frame sits in the mirror",
		);

		// Fresh sequence band (ordering state persists across tests in file).
		assert.equal(
			applyNativeTransport(transport({ sequence: 101, playing: false, playhead_ms: 500 })),
			true,
		);
		assert.notEqual(
			getVisibleNativePreviewImage(),
			null,
			"pausing must keep the frame (it is the pause position)",
		);

		assert.equal(
			applyNativeTransport(transport({ sequence: 102, playing: true, playhead_ms: 500 })),
			true,
		);
		assert.notEqual(
			getVisibleNativePreviewImage(),
			null,
			"resuming must keep the last good frame: the shell has no web video underneath, so clearing paints waiting/black for the whole worker spin-up",
		);

		// The stream's first live publication replaces the retained frame —
		// that handoff, not the transition, is what moves pixels forward.
		const live = {
			width: 64,
			height: 36,
			png_base64: "BBB=",
			skipped_sources: [],
		};
		publishNativePreviewImage(live);
		assert.deepEqual(
			getVisibleNativePreviewImage(),
			live,
			"the first live publication replaces the retained frame",
		);

		// Steady-state ticks while already playing must NOT clear: that would
		// erase live stream frames as they arrive.
		assert.equal(
			applyNativeTransport(transport({ sequence: 103, playing: true, playhead_ms: 533 })),
			true,
		);
		assert.notEqual(
			getVisibleNativePreviewImage(),
			null,
			"ticks while playing must leave live frames alone",
		);
	} finally {
		reset();
	}
});
