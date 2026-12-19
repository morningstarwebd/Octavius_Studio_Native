/**
 * tests/native-preview-driver-contract.test.ts
 *
 * Contract tests for GATE 1.3 / 1.4 — the native preview write half
 * (ledger I.10.2 / App. H.11).
 *
 * WHAT THESE PROVE
 * ----------------
 *   - the toggle reaches `octavius_preview_config` and the scrub path reaches
 *     `octavius_render_frame`, with the right argument NAMES (Tauri renames
 *     command args to camelCase, so Rust's `time_ms` must be sent as `timeMs` —
 *     an easy and silent failure);
 *   - a default size of `0` is sent explicitly, so the shell uses the active
 *     preview size rather than the UI guessing one;
 *   - outside the Tauri shell nothing is issued and every call resolves to
 *     `null`, which is the caller's signal to leave the web path in charge;
 *   - the two payload shapes match the Rust structs field-for-field;
 *   - the call sites stay VISIBLE to the bridge-wiring gate;
 *   - no timers, and no project serialization.
 *
 * RUN: node --import tsx --test tests/native-preview-driver-contract.test.ts
 */

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import {
	NATIVE_PREVIEW_CONFIG_FIELDS,
	NATIVE_RENDERED_FRAME_FIELDS,
	type NativePreviewConfig,
	type NativePreviewInvoke,
	type NativeRenderedFrame,
	__nativePreviewReplayStateForTests,
	__resetNativePreviewDisplayForTests,
	__resetNativePreviewRenderingProfileForTests,
	adoptNativePreviewDefault,
	adoptNativePreviewDefaultDetailed,
	createNativePreviewRouter,
	getNativePreviewRenderingProfile,
	isNativePreviewEnabled,
	requestNativeFrame,
	resizeNativePreview,
	setNativePreviewEnabled,
	setNativePreviewRenderingProfile,
} from "../src/features/editor/player/native-preview-driver";
import { DEFAULT_RENDERING_PROFILE } from "../src/features/editor/player/preview-quality";

const HERE = dirname(fileURLToPath(import.meta.url));
const DRIVER_SRC = join(
	HERE,
	"../src/features/editor/player/native-preview-driver.ts",
);

const SAMPLE_CONFIG: NativePreviewConfig = {
	enabled: true,
	width: 640,
	height: 360,
	rendering_profile: DEFAULT_RENDERING_PROFILE,
};

const TINY_PNG_B64 =
	"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

const SAMPLE_FRAME: NativeRenderedFrame = {
	width: 640,
	height: 360,
	png_base64: TINY_PNG_B64,
	// Non-empty on purpose: an empty list would let the field be dropped without
	// any assertion noticing.
	skipped_sources: ["blob:http://localhost/abc"],
	// Proves which slider value a delivered frame represents (scrub path).
	revision: 41,
};

interface RecordedCall {
	command: string;
	args?: Record<string, unknown>;
}

/**
 * A recording `invoke`. The response is chosen per command so the two routes
 * cannot accidentally assert against each other's payload.
 */
function recordingInvoke(): {
	calls: RecordedCall[];
	invoke: NativePreviewInvoke;
} {
	const calls: RecordedCall[] = [];
	const invoke = ((command: string, args?: Record<string, unknown>) => {
		calls.push({ command, args });
		if (command === "octavius_preview_config") {
			return Promise.resolve(SAMPLE_CONFIG);
		}
		return Promise.resolve(SAMPLE_FRAME);
	}) as NativePreviewInvoke;
	return { calls, invoke };
}

/** An `invoke` that reports "not in the native shell". */
const absentInvoke: NativePreviewInvoke = () => null;

// ---------------------------------------------------------------------------
// routing + argument names
// ---------------------------------------------------------------------------

test("configure issues octavius_preview_config with enabled and an explicit 0 size", async () => {
	const { calls, invoke } = recordingInvoke();
	const router = createNativePreviewRouter(invoke);

	const result = await router.configure(true);
	assert.equal(calls.length, 1);
	assert.equal(calls[0].command, "octavius_preview_config");
	// `0` must be sent explicitly rather than omitted: it is the shell's
	// "use the active preview size" signal, and the shell clamps/derives from it.
	assert.deepEqual(calls[0].args, { enabled: true, width: 0, height: 0, renderingProfile: DEFAULT_RENDERING_PROFILE });
	assert.deepEqual(result, SAMPLE_CONFIG);
});

test("configure passes an explicit size through unchanged", async () => {
	const { calls, invoke } = recordingInvoke();
	const router = createNativePreviewRouter(invoke);

	await router.configure(false, 1280, 720);
	assert.deepEqual(calls[0].args, { enabled: false, width: 1280, height: 720, renderingProfile: DEFAULT_RENDERING_PROFILE });
});

test("renderFrame sends camelCase timeMs — not the Rust snake_case name", async () => {
	const { calls, invoke } = recordingInvoke();
	const router = createNativePreviewRouter(invoke);

	const result = await router.renderFrame(2500.5);
	assert.equal(calls[0].command, "octavius_render_frame");
	// THE trap: Tauri renames command args to camelCase, so Rust's
	// `time_ms: f64` is reached only via `timeMs`. Sending `time_ms` fails at
	// the boundary with no compile-time signal on either side.
	assert.deepEqual(calls[0].args, { timeMs: 2500.5, width: 0, height: 0 });
	assert.ok(
		!Object.hasOwn(calls[0].args as object, "time_ms"),
		"snake_case time_ms must never be sent",
	);
	assert.deepEqual(result, SAMPLE_FRAME);
});

test("renderFrame carries an explicit size when given one", async () => {
	const { calls, invoke } = recordingInvoke();
	const router = createNativePreviewRouter(invoke);

	await router.renderFrame(0, 32, 32);
	assert.deepEqual(calls[0].args, { timeMs: 0, width: 32, height: 32 });
});

test("the exported helpers drive the production router, not a private copy", async () => {
	// `setNativePreviewEnabled` / `requestNativeFrame` are bound to the REAL
	// `invokeNative`, so an injected router cannot observe them. Install a fake
	// Tauri host instead and assert what actually reaches the wire.
	const calls: RecordedCall[] = [];
	(globalThis as unknown as { window: unknown }).window = {
		__TAURI_INTERNALS__: {
			invoke(command: string, args?: Record<string, unknown>) {
				calls.push({ command, args });
				if (command === "octavius_preview_config") {
					return Promise.resolve(SAMPLE_CONFIG);
				}
				return Promise.resolve(SAMPLE_FRAME);
			},
			transformCallback: () => 1,
			unregisterCallback: () => {},
		},
	};
	try {
		const cfg = await setNativePreviewEnabled(true);
		assert.deepEqual(
			cfg,
			SAMPLE_CONFIG,
			"the helper must return the shell's config",
		);

		const frame = await requestNativeFrame(1000);
		assert.deepEqual(
			frame,
			SAMPLE_FRAME,
			"the helper must return the shell's frame",
		);

		assert.deepEqual(
			calls.map((c) => c.command),
			["octavius_preview_config", "octavius_render_frame"],
		);
		assert.deepEqual(calls[0].args, { enabled: true, width: 0, height: 0, renderingProfile: DEFAULT_RENDERING_PROFILE });
		assert.deepEqual(calls[1].args, { timeMs: 1000, width: 0, height: 0 });
	} finally {
		delete (globalThis as unknown as { window?: unknown }).window;
	}
});

test("the helpers are inert when no shell is present", async () => {
	// Same production path, no host: nothing must be issued and nothing thrown.
	assert.equal(await setNativePreviewEnabled(true), null);
	assert.equal(await requestNativeFrame(1000), null);
});

// ---------------------------------------------------------------------------
// inert outside the native shell
// ---------------------------------------------------------------------------

test("outside the shell every route resolves to null and issues nothing", async () => {
	const router = createNativePreviewRouter(absentInvoke);
	assert.equal(await router.configure(true), null);
	assert.equal(await router.renderFrame(1000), null);
});

// ---------------------------------------------------------------------------
// payload contracts
// ---------------------------------------------------------------------------

test("the config payload is exactly the four Rust PreviewConfig fields", () => {
	assert.deepEqual(
		[...NATIVE_PREVIEW_CONFIG_FIELDS],
		["enabled", "width", "height", "rendering_profile"],
	);
	assert.deepEqual(
		[...NATIVE_PREVIEW_CONFIG_FIELDS].sort(),
		Object.keys(SAMPLE_CONFIG).sort(),
	);
});

test("the rendered-frame payload is exactly the five Rust RenderedFrameView fields", () => {
	assert.deepEqual(
		[...NATIVE_RENDERED_FRAME_FIELDS],
		["width", "height", "png_base64", "skipped_sources", "revision"],
	);
	assert.deepEqual(
		[...NATIVE_RENDERED_FRAME_FIELDS].sort(),
		Object.keys(SAMPLE_FRAME).sort(),
	);
	// The body must stay bare — the UI adds the data-url prefix exactly once.
	assert.ok(!SAMPLE_FRAME.png_base64.startsWith("data:"));
	// The scrub payload is the one that paints while PAUSED, i.e. exactly when
	// the user is inspecting a still frame — so it must be able to say which
	// clips it is missing, or a black monitor reports as fully native.
	assert.deepEqual(SAMPLE_FRAME.skipped_sources, ["blob:http://localhost/abc"]);
	// And which project revision it was rendered from, so a log proves which
	// slider value reached the screen — not just that the renderer ran.
	assert.equal(SAMPLE_FRAME.revision, 41);
});

test("a rendered frame decodes to a real PNG", () => {
	const decoded = Buffer.from(SAMPLE_FRAME.png_base64, "base64");
	assert.equal(decoded.subarray(1, 4).toString("latin1"), "PNG");
});

// ---------------------------------------------------------------------------
// structural guards
// ---------------------------------------------------------------------------

test("the driver does not poll", () => {
	const src = readFileSync(DRIVER_SRC, "utf8");
	for (const token of [
		"setInterval",
		"setTimeout",
		"requestAnimationFrame",
		"setImmediate",
	]) {
		assert.ok(
			!src.includes(token),
			`must not use ${token} — the shell pushes frames`,
		);
	}
});

test("the driver cannot touch the store, the playhead or the project", () => {
	const src = readFileSync(DRIVER_SRC, "utf8");
	for (const forbidden of [
		"engine-core",
		"engine/commands",
		"live-playhead",
		"native-transport-driver",
		"engineStore",
		"JSON.stringify",
		"dispatch(",
	]) {
		assert.ok(
			!src.includes(forbidden),
			`native-preview-driver.ts must not reference ${forbidden}`,
		);
	}

	// Only the bridge and the pure rendering-profile value module may be
	// imported, so outside the shell this module has no reachable effect at
	// all. `preview-diag` is a bridge leaf (no imports) and `preview-quality`
	// contributes only typed constants/coercion here.
	const froms = [...src.matchAll(/^\s*import[\s\S]*?from\s+"([^"]+)"/gm)].map(
		(m) => m[1],
	);
	assert.deepEqual(froms, [
		"../bridge/native-event-bridge",
		"../bridge/preview-diag",
		"./preview-quality",
	]);
});

test("the gate's own pattern can see both command literals", () => {
	// The bridge-wiring gate scans for `invoke("<command>")`. Routing these
	// through a constants map would blind the tripwire for this surface.
	const src = readFileSync(DRIVER_SRC, "utf8");
	for (const command of ["octavius_preview_config", "octavius_render_frame"]) {
		assert.ok(
			src.includes(`"${command}"`),
			`the gate must see the literal ${command}`,
		);
	}
});

// ---------------------------------------------------------------------------
// Lock 6 — the default is a Rust policy, adopted, never assumed
// ---------------------------------------------------------------------------

test("Lock 6: adopting the shell default mirrors the shell's answer, not the probe", async () => {
	// The shell is authoritative. If it answers `enabled: true` (post-proof-gate
	// state) the UI must believe it, even though the probe passed `false`.
	const adoptedOn = await adoptNativePreviewDefault((enabled) => {
		assert.equal(
			enabled,
			__nativePreviewReplayStateForTests(),
			"probe sends the replay intent (pending enable included), never a stale confirmed value",
		);
		return Promise.resolve({ enabled: true, width: 640, height: 360, rendering_profile: DEFAULT_RENDERING_PROFILE });
	});
	assert.equal(adoptedOn, true);
	assert.equal(isNativePreviewEnabled(), true);
});

test("Lock 6: a probe failure keeps the previous belief (never lights up from an error)", async () => {
	// Ensure a known starting belief, then fail the probe.
	await adoptNativePreviewDefault(() =>
		Promise.resolve({ enabled: true, width: 640, height: 360, rendering_profile: DEFAULT_RENDERING_PROFILE }),
	);
	const after = await adoptNativePreviewDefault(() =>
		Promise.reject(new Error("ipc down")),
	);
	assert.equal(
		after,
		true,
		"a failed probe must not silently switch the preview off",
	);
});

test("Lock 6: off-shell (null answer) keeps the current belief", async () => {
	await adoptNativePreviewDefault(() =>
		Promise.resolve({ enabled: true, width: 640, height: 360, rendering_profile: DEFAULT_RENDERING_PROFILE }),
	);
	const after = await adoptNativePreviewDefault(() => Promise.resolve(null));
	assert.equal(after, true, "no shell ⇒ no new information, keep what we had");
});

test("Lock 6: the driver mentions the Rust policy owner so the flip has a home", () => {
	const src = readFileSync(DRIVER_SRC, "utf8");
	assert.ok(
		src.includes("preview_default.rs"),
		"the driver must point at the single Rust policy file that owns the default",
	);
});

// ---------------------------------------------------------------------------
// Display size — the surface's geometry is replayed, never re-derived
//
// These run LAST on purpose: they install a shell and record what reaches the
// wire, and the tests above pin the bare (`0,0`) derive signal while no
// resize has happened yet.
// ---------------------------------------------------------------------------

/** Install a recording Tauri host; returns the calls and a restore. */
function installRecordingShell(): {
	calls: RecordedCall[];
	restore: () => void;
} {
	const previous = (globalThis as { window?: unknown }).window;
	const calls: RecordedCall[] = [];
	(globalThis as { window: unknown }).window = {
		__TAURI_INTERNALS__: {
			invoke(command: string, args?: Record<string, unknown>) {
				calls.push({ command, args });
				return Promise.resolve(SAMPLE_CONFIG);
			},
			transformCallback: () => 1,
			unregisterCallback: () => {},
		},
	};
	return {
		calls,
		restore: () => {
			// Assignment (not `delete`): `isNativeShell` guards on
			// `typeof window === "undefined"`, which an `undefined` value
			// satisfies exactly as an absent property does.
			(globalThis as { window?: unknown }).window = previous;
		},
	};
}

test("resize records the display size and forwards it through configure", async () => {
	const { calls, restore } = installRecordingShell();
	try {
		resizeNativePreview(1920, 1080);
		await Promise.resolve();
		assert.equal(calls[0].command, "octavius_preview_config");
		assert.deepEqual(calls[0].args, {
			enabled: __nativePreviewReplayStateForTests(),
			width: 1920,
			height: 1080,
			renderingProfile: DEFAULT_RENDERING_PROFILE,
		});
	} finally {
		restore();
	}
});

test("a resize cannot disable a preview whose enable is still in flight", async () => {
	// REGRESSION: the first surface resize races the mount-time enable. Both are
	// `octavius_preview_config` writes; if the resize replays the last CONFIRMED
	// value it carries `enabled=false` and lands after the enable, parking the
	// render worker while the transport plays (audio advances, picture freezes).
	// The resize must replay the REQUESTED state, armed synchronously.
	await setNativePreviewEnabled(false); // known OFF belief, no window: inert

	const calls: RecordedCall[] = [];
	let release!: (config: NativePreviewConfig) => void;
	const pending = new Promise<NativePreviewConfig>((resolve) => {
		release = resolve;
	});
	const previous = (globalThis as { window?: unknown }).window;
	(globalThis as { window: unknown }).window = {
		__TAURI_INTERNALS__: {
			invoke(command: string, args?: Record<string, unknown>) {
				calls.push({ command, args });
				return command === "octavius_preview_config"
					? pending
					: Promise.resolve(SAMPLE_FRAME);
			},
			transformCallback: () => 1,
			unregisterCallback: () => {},
		},
	};
	try {
		const enable = setNativePreviewEnabled(true); // intentionally not awaited
		resizeNativePreview(800, 450);
		await Promise.resolve();
		assert.equal(calls.length, 2, "enable + resize must both reach the wire");
		assert.equal(calls[0].args?.enabled, true);
		assert.deepEqual(
			calls[1].args,
			{ enabled: true, width: 800, height: 450, renderingProfile: DEFAULT_RENDERING_PROFILE },
			"a size write during an in-flight enable must replay the INTENT (true), not the stale confirmed false",
		);
		release(SAMPLE_CONFIG);
		await enable;
		// Restore the geometry the later tests replay (displaySize is module state).
		resizeNativePreview(1920, 1080);
	} finally {
		(globalThis as { window?: unknown }).window = previous;
	}
});

test("a bare setNativePreviewEnabled replays the last display size", async () => {
	const { calls, restore } = installRecordingShell();
	try {
		await setNativePreviewEnabled(true);
		// NOT {0,0}: flipping the control must not throw away the geometry the
		// surface asked for — that was issue 1's silent resolution reset.
		assert.deepEqual(calls[0].args, {
			enabled: true,
			width: 1920,
			height: 1080,
			renderingProfile: DEFAULT_RENDERING_PROFILE,
		});
	} finally {
		restore();
	}
});

test("a bare adoption probe replays the display size too", async () => {
	const { calls, restore } = installRecordingShell();
	try {
		await adoptNativePreviewDefault();
		assert.equal(calls[0].command, "octavius_preview_config");
		assert.deepEqual(calls[0].args, {
			enabled: __nativePreviewReplayStateForTests(),
			width: 1920,
			height: 1080,
			renderingProfile: DEFAULT_RENDERING_PROFILE,
		});
	} finally {
		restore();
	}
});

test("detailed adoption separates a real answer from a kept belief", async () => {
	const failed = await adoptNativePreviewDefaultDetailed(() =>
		Promise.reject(new Error("ipc down")),
	);
	assert.deepEqual(
		failed,
		{ enabled: isNativePreviewEnabled(), fromShell: false },
		"a failed probe must be distinguishable, or a silent failure is mistaken for a state",
	);
	const answered = await adoptNativePreviewDefaultDetailed(() =>
		Promise.resolve({ enabled: true, width: 640, height: 360, rendering_profile: DEFAULT_RENDERING_PROFILE }),
	);
	assert.deepEqual(answered, { enabled: true, fromShell: true });
});

test("forgetting the display size restores the derive signal", async () => {
	__resetNativePreviewDisplayForTests();
	const { calls, restore } = installRecordingShell();
	try {
		await setNativePreviewEnabled(true);
		assert.deepEqual(
			calls[0].args,
			{ enabled: true, width: 0, height: 0, renderingProfile: DEFAULT_RENDERING_PROFILE },
			'before any resize the bare 0x0 must still mean "use the preview budget"',
		);
	} finally {
		restore();
	}
});

test("a rendering-profile change reaches the shell and is replayed on resize", async () => {
	__resetNativePreviewRenderingProfileForTests();
	const { calls, restore } = installRecordingShell();
	try {
		setNativePreviewRenderingProfile("rgba16_float_quality");
		await Promise.resolve();
		assert.equal(getNativePreviewRenderingProfile(), "rgba16_float_quality");
		assert.equal(calls[0].command, "octavius_preview_config");
		assert.equal(calls[0].args?.renderingProfile, "rgba16_float_quality");

		calls.length = 0;
		resizeNativePreview(640, 360);
		await Promise.resolve();
		assert.equal(
			calls[0].args?.renderingProfile,
			"rgba16_float_quality",
			"a geometry-only write must not restore the default precision",
		);
	} finally {
		restore();
		__resetNativePreviewRenderingProfileForTests();
	}
});

test("an unknown rendering profile cannot enter the driver", () => {
	__resetNativePreviewRenderingProfileForTests();
	setNativePreviewRenderingProfile("not-a-profile" as never);
	assert.equal(getNativePreviewRenderingProfile(), DEFAULT_RENDERING_PROFILE);
	__resetNativePreviewRenderingProfileForTests();
});
