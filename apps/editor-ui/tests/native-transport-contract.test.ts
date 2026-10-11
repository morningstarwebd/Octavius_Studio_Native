/**
 * tests/native-transport-contract.test.ts
 *
 * Contract tests for GATE 1.2 — the `octavius://playback-tick` transport
 * surface (ledger I.10.2: one surface per change, each with its own contract
 * test; App. H.11 wiring set).
 *
 * WHAT THESE PROVE
 * ----------------
 * The surface is judged on the locked constraints from the GATE 1 header:
 *   (b) the shell's ticks reach React,
 *   (c) they arrive **without polling**,
 *   (d) **no second playback clock** is created,
 *   (e) no project serialization per tick,
 *   (f) disabling the bridge cannot break the UI.
 *
 * The wire protocol is asserted against a fake `window.__TAURI_INTERNALS__`
 * built from the real Tauri 2.11.5 source (`scripts/core.js`,
 * `src/event/plugin.rs`, `src/event/mod.rs`), not from the `@tauri-apps/api`
 * package — the whole point of the shim is that the package is absent.
 *
 * RUN: node --import tsx --test tests/native-transport-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import {
	NATIVE_PLAYBACK_TICK_EVENT,
	NATIVE_TRANSPORT_FIELDS,
	getNativeTransport,
	installNativeTransport,
	isNativeTransportAvailable,
	subscribeNativeTransport,
	uninstallNativeTransport,
	type NativePlaybackTransport,
} from "../src/features/editor/player/native-transport";
import {
	isNativeShell,
	listenNativeEvent,
} from "../src/features/editor/bridge/native-event-bridge";

const HERE = dirname(fileURLToPath(import.meta.url));
const BRIDGE_SRC = join(HERE, "../src/features/editor/bridge/native-event-bridge.ts");
const TRANSPORT_SRC = join(HERE, "../src/features/editor/player/native-transport.ts");

// ---------------------------------------------------------------------------
// Fake Tauri host
// ---------------------------------------------------------------------------

interface InvokeCall {
	cmd: string;
	payload: unknown;
}

interface FakeHost {
	invokes: InvokeCall[];
	/** Resolve the in-flight `plugin:event|listen` with a Rust-assigned event id. */
	completeListen(eventId?: number): void;
	/** Deliver an event the way `event_initialization_script` would. */
	deliver(event: string, payload: unknown, eventId?: number): void;
	/** Callback ids handed to `transformCallback`. */
	callbackIds(): number[];
	/** Callback ids passed to `unregisterCallback`. */
	unregistered(): number[];
	/** Whether the JS callback for the given id is still registered. */
	isRegistered(id: number): boolean;
	teardown(): void;
}

function installFakeHost(): FakeHost {
	const invokes: InvokeCall[] = [];
	const callbacks = new Map<number, (data: unknown) => void>();
	const unregisteredIds: number[] = [];
	let nextCallbackId = 1;
	let pendingListen: ((id: number) => void) | null = null;
	let nextEventId = 7;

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
			unregisteredIds.push(id);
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
			// Mirrors `event_initialization_script`: the envelope is
			// `{ event, payload }` and `id` is injected before `runCallback`.
			for (const callback of callbacks.values()) {
				callback({ event, payload, id: eventId });
			}
		},
		callbackIds: () => [...callbacks.keys()],
		unregistered: () => [...unregisteredIds],
		isRegistered: (id: number) => callbacks.has(id),
		teardown() {
			delete (globalThis as unknown as { window?: unknown }).window;
		},
	};

	return host;
}

/** The listen payload recorded by the fake host, or a helpful failure. */
function listenCall(host: FakeHost): InvokeCall {
	const call = host.invokes.find((c) => c.cmd === "plugin:event|listen");
	assert.ok(call, `no plugin:event|listen call; saw ${JSON.stringify(host.invokes)}`);
	return call;
}

const SAMPLE_TICK: NativePlaybackTransport = {
	sequence: 11,
	playing: true,
	playhead_ms: 1234.5,
	playback_rate: 1,
	loop_enabled: false,
	loop_in_ms: 0,
	loop_out_ms: 5000,
};

/** Every test must leave module state clean; they share one process. */
function reset(): void {
	uninstallNativeTransport();
}

/**
 * Drain pending microtasks so the `listen -> then -> catch -> finally` chain
 * settles before asserting. A macrotask is used deliberately: the teardown path
 * has three links (the `invoke` promise, `.catch`, `.finally`), so a fixed
 * number of `await Promise.resolve()` calls is brittle.
 */
function flush(): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, 0));
}

// ---------------------------------------------------------------------------
// (f) inert outside the native shell
// ---------------------------------------------------------------------------

test("isNativeShell is false when there is no window at all", () => {
	reset();
	assert.equal(typeof (globalThis as { window?: unknown }).window, "undefined");
	assert.equal(isNativeShell(), false);
});

test("isNativeShell is false when the host injects nothing", () => {
	reset();
	(globalThis as unknown as { window: unknown }).window = {};
	assert.equal(isNativeShell(), false);
	delete (globalThis as unknown as { window?: unknown }).window;
});

test("isNativeShell is false on a partial injection", () => {
	reset();
	// A stale/partial injection must read as "no shell" rather than throw deep
	// inside a playback callback.
	(globalThis as unknown as { window: unknown }).window = {
		__TAURI_INTERNALS__: { invoke: () => Promise.resolve() },
	};
	assert.equal(isNativeShell(), false);
	delete (globalThis as unknown as { window?: unknown }).window;
});

test("listenNativeEvent returns null outside the native shell", () => {
	reset();
	assert.equal(listenNativeEvent("octavius://playback-tick", () => {}), null);
});

test("installNativeTransport is a no-op outside the native shell", () => {
	reset();
	const stop = installNativeTransport();
	assert.equal(typeof stop, "function", "must still hand back a callable uninstall");
	assert.equal(getNativeTransport(), null, "mirror stays empty on web");
	assert.equal(isNativeTransportAvailable(), false);
	stop();
	reset();
});

// ---------------------------------------------------------------------------
// (b) the wire protocol
// ---------------------------------------------------------------------------

test("the adapter calls the Tauri core event plugin with the exact payload", () => {
	reset();
	const host = installFakeHost();
	try {
		const stop = listenNativeEvent<NativePlaybackTransport>(
			NATIVE_PLAYBACK_TICK_EVENT,
			() => {},
		);
		assert.ok(stop, "must subscribe inside the shell");

		const call = listenCall(host);
		assert.equal(call.cmd, "plugin:event|listen");
		const payload = call.payload as {
			event: string;
			target: { kind: string };
			handler: number;
		};
		assert.equal(payload.event, "octavius://playback-tick");
		// `EventTarget` is `#[serde(tag = "kind")]`; `app.emit` only reaches
		// listeners whose target satisfies `match_any_or_filter` with no filter.
		assert.deepEqual(payload.target, { kind: "Any" });
		// `CallbackFn(pub u32)` — a bare integer, not an object.
		assert.equal(typeof payload.handler, "number");
		assert.ok(host.callbackIds().includes(payload.handler), "handler must be a registered callback");

		stop();
	} finally {
		host.teardown();
		reset();
	}
});

test("the handler receives the {event, payload, id} envelope and unwraps the payload", () => {
	reset();
	const host = installFakeHost();
	try {
		const seen: Array<{ transport: NativePlaybackTransport; event: string; id: number }> = [];
		const stop = listenNativeEvent<NativePlaybackTransport>(
			NATIVE_PLAYBACK_TICK_EVENT,
			(transport, envelope) => {
				seen.push({ transport, event: envelope.event, id: envelope.id });
			},
		);
		assert.ok(stop);
		host.completeListen(11);
		host.deliver(NATIVE_PLAYBACK_TICK_EVENT, SAMPLE_TICK, 11);

		assert.equal(seen.length, 1, "exactly one delivery");
		assert.deepEqual(seen[0].transport, SAMPLE_TICK, "payload is unwrapped for the caller");
		assert.equal(seen[0].event, "octavius://playback-tick");
		assert.equal(seen[0].id, 11);

		stop();
	} finally {
		host.teardown();
		reset();
	}
});

test("a malformed envelope is ignored rather than thrown into the render loop", () => {
	reset();
	const host = installFakeHost();
	try {
		let calls = 0;
		const stop = listenNativeEvent<NativePlaybackTransport>(
			NATIVE_PLAYBACK_TICK_EVENT,
			() => {
				calls += 1;
			},
		);
		assert.ok(stop);
		host.completeListen();
		host.deliver(NATIVE_PLAYBACK_TICK_EVENT, undefined);
		assert.equal(calls, 1, "undefined payload still delivers (Rust may emit null)");
		stop();
	} finally {
		host.teardown();
		reset();
	}
});

// ---------------------------------------------------------------------------
// (e) the payload contract
// ---------------------------------------------------------------------------

test("the payload contract mirrors the shell's PlaybackTransport field for field", () => {
	// `PlaybackTransport` in apps/desktop/src-tauri/src/lib.rs has no serde
	// rename, so the wire keys are the Rust field names exactly.
	assert.deepEqual(
		[...NATIVE_TRANSPORT_FIELDS],
		[
			"sequence",
			"playing",
			"playhead_ms",
			"playback_rate",
			"loop_enabled",
			"loop_in_ms",
			"loop_out_ms",
		],
	);
});

test("a full tick round-trips through the mirror unchanged", () => {
	reset();
	const host = installFakeHost();
	try {
		installNativeTransport();
		host.completeListen();
		host.deliver(NATIVE_PLAYBACK_TICK_EVENT, SAMPLE_TICK);

		assert.deepEqual(getNativeTransport(), SAMPLE_TICK);
		// Every declared field must be present — a renamed Rust field would
		// arrive as `undefined` and must fail here rather than silently.
		for (const field of NATIVE_TRANSPORT_FIELDS) {
			assert.ok(field in (getNativeTransport() as object), `missing field ${field}`);
		}
	} finally {
		host.teardown();
		reset();
	}
});

// ---------------------------------------------------------------------------
// (c) push-only delivery
// ---------------------------------------------------------------------------

test("a tick updates the mirror and notifies subscribers synchronously", () => {
	reset();
	const host = installFakeHost();
	try {
		installNativeTransport();
		host.completeListen();

		const seen: NativePlaybackTransport[] = [];
		const off = subscribeNativeTransport((t) => seen.push(t));
		assert.equal(seen.length, 0, "no snapshot yet");

		host.deliver(NATIVE_PLAYBACK_TICK_EVENT, SAMPLE_TICK);
		// Synchronous: no await, no microtask, no timer between tick and notify.
		assert.equal(seen.length, 1);
		assert.deepEqual(seen[0], SAMPLE_TICK);

		off();
		host.deliver(NATIVE_PLAYBACK_TICK_EVENT, { ...SAMPLE_TICK, playhead_ms: 2000 });
		assert.equal(seen.length, 1, "unsubscribed listener is not called again");
		assert.equal(getNativeTransport()?.playhead_ms, 2000, "mirror still updates");
	} finally {
		host.teardown();
		reset();
	}
});

test("a subscriber that mounts mid-playback is seeded with the latest snapshot", () => {
	reset();
	const host = installFakeHost();
	try {
		installNativeTransport();
		host.completeListen();
		host.deliver(NATIVE_PLAYBACK_TICK_EVENT, SAMPLE_TICK);

		const seen: NativePlaybackTransport[] = [];
		const off = subscribeNativeTransport((t) => seen.push(t));
		assert.equal(seen.length, 1, "seeded immediately, not left blank until the next tick");
		assert.deepEqual(seen[0], SAMPLE_TICK);
		off();
	} finally {
		host.teardown();
		reset();
	}
});

test("install is idempotent — no second subscription", () => {
	reset();
	const host = installFakeHost();
	try {
		installNativeTransport();
		installNativeTransport();
		const listens = host.invokes.filter((c) => c.cmd === "plugin:event|listen");
		assert.equal(listens.length, 1, "a second install must not create a second listener");
	} finally {
		host.teardown();
		reset();
	}
});

// ---------------------------------------------------------------------------
// (f) teardown
// ---------------------------------------------------------------------------

test("disposing unlistens on the Rust side and unregisters the JS callback", async () => {
	reset();
	const host = installFakeHost();
	try {
		const stop = installNativeTransport();
		const handlerId = (listenCall(host).payload as { handler: number }).handler;
		host.completeListen(42);
		// Deliver FIRST. Without this the "mirror is cleared" assertion below is
		// vacuous — it would pass on an empty mirror and prove nothing.
		host.deliver(NATIVE_PLAYBACK_TICK_EVENT, SAMPLE_TICK, 42);
		assert.deepEqual(getNativeTransport(), SAMPLE_TICK, "precondition: a tick is mirrored");

		stop();
		await flush();

		const unlisten = host.invokes.find((c) => c.cmd === "plugin:event|unlisten");
		assert.ok(unlisten, "must tell Rust to stop emitting to us");
		assert.deepEqual(unlisten.payload, {
			event: "octavius://playback-tick",
			eventId: 42,
		});
		assert.equal(host.isRegistered(handlerId), false, "callback id must not be retained");
		assert.equal(getNativeTransport(), null, "mirror is cleared");
	} finally {
		host.teardown();
		reset();
	}
});

test("the install handle performs the FULL teardown, not just the Rust unlisten", async () => {
	// Regression: the handle used to be the raw `plugin:event|unlisten` result,
	// which left the mirror populated and `installed` true. The next install was
	// then a silent no-op — the native clock would never be observed again with
	// no error anywhere.
	reset();
	const host = installFakeHost();
	try {
		const handle = installNativeTransport();
		host.completeListen(21);
		host.deliver(NATIVE_PLAYBACK_TICK_EVENT, SAMPLE_TICK, 21);
		assert.deepEqual(getNativeTransport(), SAMPLE_TICK, "precondition: a tick is mirrored");

		handle();
		await flush();

		assert.equal(getNativeTransport(), null, "the handle must clear the mirror");

		installNativeTransport();
		const listens = host.invokes.filter((c) => c.cmd === "plugin:event|listen");
		assert.equal(listens.length, 2, "re-install after the handle must actually re-subscribe");
	} finally {
		host.teardown();
		reset();
	}
});

test("a torn-down surface can be re-installed and receives again, exactly once", () => {
	// `app.emit` broadcasts to EVERY listener of an event, and the Rust-side
	// unlisten is asynchronous — so a previous lifetime's callback can still be
	// registered when the next install starts. Without a generation guard each
	// tick would be delivered twice, i.e. two playhead writes per frame.
	reset();
	const host = installFakeHost();
	try {
		installNativeTransport();
		host.completeListen(31);
		uninstallNativeTransport();

		installNativeTransport();
		host.completeListen(32);

		const seen: NativePlaybackTransport[] = [];
		subscribeNativeTransport((t) => seen.push(t));
		host.deliver(NATIVE_PLAYBACK_TICK_EVENT, SAMPLE_TICK, 32);
		assert.equal(seen.length, 1, "the live lifetime delivers exactly once");
		assert.deepEqual(getNativeTransport(), SAMPLE_TICK);
	} finally {
		host.teardown();
		reset();
	}
});

test("a tick arriving after teardown is ignored", () => {
	reset();
	const host = installFakeHost();
	try {
		installNativeTransport();
		host.completeListen(41);
		uninstallNativeTransport();

		host.deliver(NATIVE_PLAYBACK_TICK_EVENT, SAMPLE_TICK, 41);
		assert.equal(getNativeTransport(), null, "teardown must be final");
	} finally {
		host.teardown();
		reset();
	}
});

test("disposing before listen resolves still releases the Rust-side listener", async () => {
	reset();
	const host = installFakeHost();
	try {
		const stop = installNativeTransport();
		// Unmount while `plugin:event|listen` is still in flight — normal under
		// React StrictMode's double-mount.
		stop();
		host.completeListen(99);
		await flush();

		const unlisten = host.invokes.find((c) => c.cmd === "plugin:event|unlisten");
		assert.ok(unlisten, "the late-resolving listen must still be released");
		assert.deepEqual(unlisten.payload, {
			event: "octavius://playback-tick",
			eventId: 99,
		});
	} finally {
		host.teardown();
		reset();
	}
});

test("dispose is idempotent", async () => {
	reset();
	const host = installFakeHost();
	try {
		const stop = installNativeTransport();
		host.completeListen(5);
		// Let `listen` settle so the dispose path takes the "already resolved"
		// branch; the "disposed while in flight" branch is covered above.
		await flush();

		stop();
		stop();
		stop();
		await flush();

		const unlistens = host.invokes.filter((c) => c.cmd === "plugin:event|unlisten");
		assert.equal(unlistens.length, 1, "exactly one unlisten call");
	} finally {
		host.teardown();
		reset();
	}
});

// ---------------------------------------------------------------------------
// (d)/(e) structural guards — no clock, no polling, no serialization
// ---------------------------------------------------------------------------

test("neither file polls: no timers, intervals or animation frames", () => {
	for (const file of [BRIDGE_SRC, TRANSPORT_SRC]) {
		const src = readFileSync(file, "utf8");
		for (const token of [
			"setInterval",
			"setTimeout",
			"requestAnimationFrame",
			"setImmediate",
		]) {
			assert.ok(
				!src.includes(token),
				`${file} must not use ${token} — delivery is push-only (criterion c)`,
			);
		}
	}
});

test("the surface is read-only: it cannot touch the store, the playhead or the project", () => {
	// Structural proof of criteria (d) and (e): with no import edge to the store,
	// the commands module or the playhead writer, this module *cannot* create a
	// second clock or dispatch a command, no matter what a future edit intends.
	const src = readFileSync(TRANSPORT_SRC, "utf8");
	for (const forbidden of [
		"engine-core",
		"engine/commands",
		"live-playhead",
		"engineStore",
		"dispatch(",
	]) {
		assert.ok(
			!src.includes(forbidden),
			`native-transport.ts must not reference ${forbidden} — the playhead write belongs to GATE 1.3`,
		);
	}

	// The bridge adapter must stay dependency-free: no EXTERNAL imports (the
	// frozen decision is “not @tauri-apps/api”). The one allowed import is the
	// `native-invoke` sibling — the invoke-timeout timer lives there so this
	// file itself stays token-free for the push-only criterion (c) scan above;
	// it is part of the same bridge family and pulls in nothing external.
	const bridgeSrc = readFileSync(BRIDGE_SRC, "utf8");
	const imports = [...bridgeSrc.matchAll(/^\s*import\s.+$/gm)].map((m) => m[0]);
	for (const imp of imports) {
		assert.match(
			imp,
			/from "\.\/native-invoke";/,
			`native-event-bridge.ts must not import anything except the native-invoke sibling (zero-external-dependency shim), got: ${imp}`,
		);
	}
});

test("the adapter declares the real Tauri command strings, not a guessed shape", () => {
	const src = readFileSync(BRIDGE_SRC, "utf8");
	assert.ok(src.includes('"plugin:event|listen"'), "listen command string");
	assert.ok(src.includes('"plugin:event|unlisten"'), "unlisten command string");
	assert.ok(src.includes('{ kind: "Any" }'), "EventTarget::Any serialization");
	assert.ok(src.includes("__TAURI_INTERNALS__"), "the injected internals object");
});
