/**
 * tests/native-preview-overlay-contract.test.ts
 *
 * Contract tests for the GATE 1.3 CONSUMER — the layer that actually paints the
 * native render loop's pixels (ledger I.10.2: one surface per change, each with
 * its own contract test).
 *
 * WHY THIS FILE EXISTS SEPARATELY
 * -------------------------------
 * `native-preview.ts` was tested for *transport* (does a frame reach React), but
 * nothing asserted that a frame ever reaches the **screen**. A mirror with no
 * consumer passes every transport test and still shows the user the wrong
 * pixels. These tests close that gap, and — more importantly — they prove the
 * I.6 claim rather than asserting it in prose: the component is rendered with
 * **no `window` at all** and must produce empty output, so the frozen web
 * reference's DOM is unchanged.
 *
 * HOW IT IS RENDERED WITHOUT A DOM
 * --------------------------------
 * `react-dom/server`'s `renderToStaticMarkup` drives `useSyncExternalStore`
 * through its SSR snapshot, which is the same module read as the client one.
 * That is enough to pin the two states that matter (nothing / a frame) and the
 * exact markup of the painted raster.
 *
 * RUN: node --import tsx --test tests/native-preview-overlay-contract.test.ts
 */

import assert from "node:assert/strict";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";

import {
	type NativePreviewFrame,
	installNativePreview,
	setNativePreviewGate,
	uninstallNativePreview,
} from "../src/features/editor/player/native-preview";
import NativePreviewOverlay, {
	NATIVE_PREVIEW_OVERLAY_ATTR,
} from "../src/features/editor/player/native-preview-overlay";
import type { NativePlaybackTransport } from "../src/features/editor/player/native-transport";

const HERE = dirname(fileURLToPath(import.meta.url));
const SRC = join(HERE, "../src/features/editor");
const OVERLAY_SRC = join(SRC, "player/native-preview-overlay.tsx");
const SCENE_SRC = join(SRC, "scene/scene.tsx");
const SURFACE_SRC = join(SRC, "scene/native-preview-surface.tsx");
// NOTE (Phase 3): player/player.tsx is unmounted and no longer part of this
// contract. It is deleted outright in Phase 5.

// ---------------------------------------------------------------------------
// Fake Tauri host (same shape as native-preview-contract.test.ts)

interface FakeHost {
	completeListen(eventId?: number): void;
	deliver(event: string, payload: unknown, eventId?: number): void;
	teardown(): void;
}

function installFakeHost(): FakeHost {
	const callbacks = new Map<number, (data: unknown) => void>();
	let nextCallbackId = 1;
	let pendingListen: ((id: number) => void) | null = null;
	let nextEventId = 7;

	const internals = {
		invoke(cmd: string, _payload?: unknown): Promise<unknown> {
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

	return {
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
}

/** A 1x1 transparent PNG — the smallest real payload the shell can send. */
const TINY_PNG_B64 =
	"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

const SAMPLE_TRANSPORT: NativePlaybackTransport = {
	sequence: 11,
	playing: true,
	playhead_ms: 1234.5,
	playback_rate: 1,
	loop_enabled: false,
	loop_in_ms: 0,
	loop_out_ms: 5000,
};

const SAMPLE_FRAME: NativePreviewFrame = {
	transport: SAMPLE_TRANSPORT,
	width: 640,
	height: 360,
	png_base64: TINY_PNG_B64,
	frame_index: 37,
	transport_sequence: 7,
	ring_sequence: 92,
	generation: 4,
	timestamp_us: 1_234_500,
};

/** Render the consumer the way React would, with no DOM available. */
function render(): string {
	return renderToStaticMarkup(React.createElement(NativePreviewOverlay));
}

/** Drain pending microtasks (teardown is three promise links deep). */
function flush(): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, 0));
}

/**
 * Source with comments removed.
 *
 * A structural guard that scans raw text matches *prose* as readily as code —
 * this file's own doc comment names the very literal the "never builds the
 * prefix" test forbids, and the mirror's comment names `native-transport`.
 * Stripping comments first makes the guards assert what they claim to.
 */
function code(path: string): string {
	return readFileSync(path, "utf8")
		.replace(/\/\*[\s\S]*?\*\//g, " ")
		.replace(/(^|[^:])\/\/.*$/gm, "$1 ");
}

function reset(): void {
	uninstallNativePreview();
	// P1: uninstall early-returns when never installed — close the gate
	// explicitly so every test starts with Native OFF.
	setNativePreviewGate(false);
	delete (globalThis as unknown as { window?: unknown }).window;
}

/** Open the P1 gate the way the toggle does when the shell confirms ON. */
function openGate(): void {
	setNativePreviewGate(true);
}

// ---------------------------------------------------------------------------
// (f) I.6 — the change must be provably inert in the browser
// ---------------------------------------------------------------------------

test("renders nothing at all on the web build", () => {
	reset();
	assert.equal(
		typeof (globalThis as { window?: unknown }).window,
		"undefined",
		"precondition: no shell",
	);
	assert.equal(
		render(),
		"",
		"the frozen web DOM must be byte-identical — the overlay paints nothing",
	);
});

test("renders nothing when a shell is present but no frame has streamed", () => {
	reset();
	const host = installFakeHost();
	installNativePreview();
	host.completeListen();

	// Shell present, preview idle: `null` is a meaningful state ("no native
	// pixels"), NOT "a black frame". Painting a black rectangle here would
	// black out the live tree.
	assert.equal(render(), "");

	host.teardown();
	reset();
});

test("renders nothing on a partial injection", () => {
	reset();
	(globalThis as unknown as { window: unknown }).window = {
		__TAURI_INTERNALS__: { invoke: () => Promise.resolve() },
	};
	installNativePreview();
	assert.equal(render(), "");
	reset();
});

// ---------------------------------------------------------------------------
// The frame actually reaches the screen
// ---------------------------------------------------------------------------

test("paints a streamed frame as an <img>", () => {
	reset();
	const host = installFakeHost();
	installNativePreview();
	host.completeListen();
	openGate();
	host.deliver("octavius://preview-frame", SAMPLE_FRAME);

	const markup = render();
	assert.ok(
		markup.startsWith("<img"),
		`expected an img element, got: ${markup}`,
	);
	assert.ok(
		markup.includes(`src="data:image/png;base64,${TINY_PNG_B64}"`),
		"the src must be the frame's bytes behind a data-url prefix",
	);

	host.teardown();
	reset();
});

test("reports the image lifecycle instead of assuming delivery painted", () => {
	const source = code(OVERLAY_SRC);
	assert.ok(
		source.includes("onLoad={() => reportNativePreviewDecoded(frame)}"),
		"successful image loads must be reported with the frame revision",
	);
	assert.ok(
		source.includes("onError={() => reportNativePreviewDecodeError()}"),
		"image decode failures must be recorded, not read as successful paints",
	);
});

test("adds the data-url prefix exactly once", () => {
	reset();
	const host = installFakeHost();
	installNativePreview();
	host.completeListen();
	openGate();
	host.deliver("octavius://preview-frame", SAMPLE_FRAME);

	const markup = render();
	// A doubled prefix (`data:image/png;base64,data:image/png;base64,…`) is a
	// silent blank monitor, which is why the Rust side asserts its body carries
	// no prefix and this side asserts it appears once.
	const prefixCount = (markup.match(/data:image\/png;base64,/g) ?? []).length;
	assert.equal(prefixCount, 1, `prefix must appear once, saw ${prefixCount}`);

	host.teardown();
	reset();
});

test("is purely visual — never intercepts input, never crops", () => {
	reset();
	const host = installFakeHost();
	installNativePreview();
	host.completeListen();
	openGate();
	host.deliver("octavius://preview-frame", SAMPLE_FRAME);

	const markup = render();
	assert.ok(
		markup.includes("pointer-events:none"),
		"a preview raster must not swallow scrubbing or selection",
	);
	assert.ok(
		markup.includes("position:absolute"),
		"must overlay the live tree rather than displace it",
	);
	assert.ok(
		markup.includes("object-fit:contain"),
		"a 1px aspect rounding difference must letterbox, not crop",
	);
	assert.ok(
		markup.includes('alt=""'),
		"decorative: the live tree is the real content",
	);

	host.teardown();
	reset();
});

test("marks itself with the documented attribute", () => {
	reset();
	const host = installFakeHost();
	installNativePreview();
	host.completeListen();
	openGate();
	host.deliver("octavius://preview-frame", SAMPLE_FRAME);

	assert.ok(
		render().includes(`${NATIVE_PREVIEW_OVERLAY_ATTR}=""`),
		"the raster layer must be selectable in the DOM",
	);

	host.teardown();
	reset();
});

test("stops painting after teardown", async () => {
	reset();
	const host = installFakeHost();
	installNativePreview();
	host.completeListen();
	openGate();
	host.deliver("octavius://preview-frame", SAMPLE_FRAME);
	assert.ok(render() !== "", "precondition: painting before teardown");

	uninstallNativePreview();
	await flush();
	assert.equal(
		render(),
		"",
		"teardown must drop the frame, not keep the last one",
	);

	host.teardown();
	reset();
});

test("a frame from a retired lifetime cannot resurrect the raster", async () => {
	reset();
	const host = installFakeHost();
	installNativePreview();
	host.completeListen();
	openGate();
	host.deliver("octavius://preview-frame", SAMPLE_FRAME);
	assert.ok(render() !== "", "precondition: painting");

	uninstallNativePreview();
	await flush();
	// The Rust-side unlisten is asynchronous, so the old callback can still be
	// registered for a moment. `app.emit` broadcasts to every listener, so a
	// stale callback would repaint a frame the user has switched off.
	host.deliver("octavius://preview-frame", SAMPLE_FRAME);
	assert.equal(render(), "", "a retired lifetime must not repaint");

	host.teardown();
	reset();
});

// ---------------------------------------------------------------------------
// P1 — Native OFF means zero native pixels on screen
// ---------------------------------------------------------------------------

test("paints nothing while the gate is closed, even with a stored frame", () => {
	reset();
	const host = installFakeHost();
	installNativePreview();
	host.completeListen();
	// A frame lands while the gate is closed (stale stream frame after
	// disable): the mirror stores it, but the overlay must stay empty.
	host.deliver("octavius://preview-frame", SAMPLE_FRAME);
	assert.equal(
		render(),
		"",
		"Native OFF must never cover the web renderer, cached frame or not",
	);

	host.teardown();
	reset();
});

test("closing the gate unpaints a visible frame (the stuck-black fix)", () => {
	reset();
	const host = installFakeHost();
	installNativePreview();
	host.completeListen();
	openGate();
	host.deliver("octavius://preview-frame", SAMPLE_FRAME);
	assert.ok(render() !== "", "precondition: painting while open");

	// What the toggle does on OFF: close the gate (drops pixels atomically).
	setNativePreviewGate(false);
	assert.equal(
		render(),
		"",
		"disabling must instantly unpaint — no reload may be required",
	);

	host.teardown();
	reset();
});

// ---------------------------------------------------------------------------
// Structural guards — the properties that keep this change I.6-safe
// ---------------------------------------------------------------------------

test("the overlay writes nothing: no store, no commands, no playhead, no clock", () => {
	const source = code(OVERLAY_SRC);
	for (const forbidden of [
		"engine-core",
		"engine-provider",
		"engine/commands",
		"live-playhead",
		"native-transport",
		"setInterval",
		"setTimeout",
		"requestAnimationFrame",
	]) {
		assert.ok(
			!source.includes(forbidden),
			`the consumer must not reference "${forbidden}" — it paints, nothing else`,
		);
	}
});

test("the overlay imports only the preview mirror", () => {
	const source = code(OVERLAY_SRC);
	const imports = [
		...source.matchAll(/^\s*import[\s\S]*?from\s+"([^"]+)"/gm),
	].map((m) => m[1]);
	const relative = imports.filter((spec) => spec.startsWith("."));
	assert.deepEqual(
		relative,
		["./native-preview"],
		"one runtime edge only — the read-only mirror",
	);
});

test("the overlay never builds the data-url prefix itself", () => {
	const source = code(OVERLAY_SRC);
	// It must delegate to `nativePreviewDataUrl`; a literal prefix here plus the
	// one in the mirror would double up.
	assert.ok(
		!source.includes("data:image/png"),
		"the prefix belongs to nativePreviewDataUrl alone",
	);
	assert.ok(
		source.includes("nativePreviewDataUrl("),
		"and it must actually use it",
	);
});

// ---------------------------------------------------------------------------
// The call site — the consumer must be mounted, and on top
// ---------------------------------------------------------------------------

test("the program monitor mounts the surface, and the surface paints the overlay", () => {
	// Phase 3: scene.tsx renders NativePreviewSurface (the sole pixel surface),
	// which renders NativePreviewOverlay. No Remotion player is mounted.
	const scene = readFileSync(SCENE_SRC, "utf8");
	assert.ok(
		scene.includes("<NativePreviewSurface"),
		"scene.tsx must render the native surface",
	);
	// The surface reconfigures the shell to the pixels the monitor will paint
	// (canvas × zoom, aspect-preserved) — without these props it could only
	// ever send the preview-budget derivation (issues 1 + 8).
	assert.ok(
		scene.includes("canvasWidth={canvasSize.width}") &&
			scene.includes("canvasHeight={canvasSize.height}") &&
			scene.includes("zoom={zoom}"),
		"the surface must receive the stage geometry it forwards to the shell",
	);
	assert.ok(scene.includes('from "./native-preview-surface"'), "and import it");
	assert.ok(
		!scene.includes("<Player"),
		"scene.tsx must not mount the browser player anymore",
	);
	const surface = readFileSync(SURFACE_SRC, "utf8");
	assert.ok(
		surface.includes("<NativePreviewOverlay />"),
		"the surface must render the consumer",
	);
	assert.ok(
		surface.includes('from "../player/native-preview-overlay"'),
		"and import it",
	);
});

test("no browser pixel layer survives beside the native surface", () => {
	// The overlay used to paint ABOVE the live tree and the cached video; now
	// there is nothing underneath it — that is the whole point of Phase 3.
	const scene = readFileSync(SCENE_SRC, "utf8");
	assert.ok(
		!scene.includes("<RemotionPlayer") && !scene.includes("SwapCachedVideoSrc"),
		"scene.tsx must mount neither the live tree nor the cached video",
	);
	const surface = readFileSync(SURFACE_SRC, "utf8");
	assert.ok(
		!surface.includes("<video") && !surface.includes("RemotionPlayer"),
		"the surface must paint native pixels only",
	);
});

test("the program monitor is the only consumer", () => {
	const importers: string[] = [];
	// Import edges only: prose may name the overlay (or this contract) without
	// mounting anything, and that must not count as a consumer.
	const IMPORT_RE = /from\s*["'][^"']*native-preview-overlay["']/;
	const walk = (dir: string) => {
		for (const entry of readdirSync(dir)) {
			const full = join(dir, entry);
			if (statSync(full).isDirectory()) {
				walk(full);
				continue;
			}
			if (!/\.(ts|tsx)$/.test(entry)) continue;
			if (full === OVERLAY_SRC) continue;
			if (IMPORT_RE.test(readFileSync(full, "utf8"))) {
				importers.push(full.slice(SRC.length + 1).replace(/\\/g, "/"));
			}
		}
	};
	walk(SRC);
	assert.deepEqual(
		importers,
		["scene/native-preview-surface.tsx"],
		"one mount point keeps the blast radius to a single call site (I.6)",
	);
});
