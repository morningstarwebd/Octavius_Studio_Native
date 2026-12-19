/**
 * native-execution-ownership.test.ts — the AUTOMATED half of Track 2 Step 3.
 *
 * WHY THIS EXISTS
 * ---------------
 * "Verify native execution ownership" was a MANUAL step: open the shell, perform
 * playback / scrub / step, then read the execution-proof table. Two problems with
 * that:
 *
 *   1. It needs a human at the keyboard, so it does not run in CI and does not
 *      run after a refactor.
 *   2. Reading a table only tells you the *decision* each surface made. A surface
 *      that records `native` and can never retract it reports a false green for
 *      every async failure — which is exactly how a rejected dispatch
 *      (`invalid command: unknown variant 'SET_PLAYER_REF'`) stayed invisible
 *      while the table said the native path was running.
 *
 * So this file drives the REAL entry points against a fake shell and asserts the
 * OUTCOME of each gesture, not the intent. It is the test that would have caught
 * that class of defect.
 *
 * WHAT IT PROVES
 * --------------
 *   - every headlessly-reachable gated surface reports a verdict when the
 *     gestures are performed, and none is left `unreached`;
 *   - a dispatch that FAILS is reported as not-native, with the failure named;
 *   - enabling the native preview actually requests a frame and publishes it —
 *     the "enabling Native shows nothing until you press play" path, end to end.
 *
 * WHAT IT DOES NOT PROVE (be honest about the boundary)
 * ----------------------------------------------------
 *   - **Pixels.** The frame is stubbed; that a real H.264 file reaches the
 *     rendered frame is covered by the Rust tests in `media_providers.rs`.
 *   - **`preview.transport`.** That surface is recorded inside the
 *     `preview-transport.tsx` React component, which this environment cannot
 *     mount, so it stays GUI-only. Its failure paths are pinned by source-level
 *     assertions in `native-execution-proof.test.ts`. Extracting it would be the
 *     natural next step, but it would also split the `driveNativeTransport` /
 *     `driveNativeAudio` call pair out of that file and therefore change the
 *     count-parity invariant the transport guard enforces — a change worth
 *     making deliberately, not as a side effect.
 *
 * HOW THE FAKE SHELL WORKS
 * ------------------------
 * `isNativeShell()` is just "does `window.__TAURI_INTERNALS__` exist with these
 * three functions". Nothing else about Tauri is consulted on these paths, so a
 * stub router over the real command names exercises the real modules — routers,
 * drivers, mirror and proof — with no mocking of the code under test.
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
	EXECUTION_SURFACES,
	getExecutionProofSnapshot,
	resetExecutionProof,
	setExecutionProofEnabled,
	type ExecutionSurface,
} from "../src/features/editor/player/native-execution-proof";
import {
	driveNativeAudio,
	installNativeAudioDriver,
} from "../src/features/editor/player/native-audio-driver";
import {
	driveNativeTransport,
	installNativeTransportDriver,
} from "../src/features/editor/player/native-transport-driver";
import { pushNativePlayhead } from "../src/features/editor/player/live-playhead";
import {
	getNativePreviewImage,
	installNativePreview,
	uninstallNativePreview,
} from "../src/features/editor/player/native-preview";
import { setNativePreviewEnabled } from "../src/features/editor/player/native-preview-driver";
import { refreshNativePreviewNow } from "../src/features/editor/player/native-preview-scrub";

// ─── the fake shell ─────────────────────────────────────────────────────────

interface RecordedCall {
	command: string;
	args?: Record<string, unknown>;
}

interface FakeShell {
	calls: RecordedCall[];
	/** Commands whose invoke must reject, to exercise the failure path. */
	reject: Set<string>;
	/** Commands whose invoke resolves `null` — "the shell could not issue it". */
	answerNull: Set<string>;
	restore: () => void;
}

/** A complete, well-formed native transport, as Rust serializes it. */
let nextTransportSequence = 1;
function transport(over: Partial<Record<string, unknown>> = {}) {
	return {
		sequence: nextTransportSequence++,
		playing: false,
		playhead_ms: 0,
		playback_rate: 1,
		loop_enabled: false,
		loop_in_ms: 0,
		loop_out_ms: 0,
		...over,
	};
}

function installFakeShell(): FakeShell {
	const g = globalThis as unknown as { window?: unknown };
	const previous = g.window;
	const callbacks = new Map<number, (data: unknown) => void>();
	let nextId = 1;

	const calls: RecordedCall[] = [];
	const reject = new Set<string>();
	const answerNull = new Set<string>();

	const invoke = (command: string, args?: Record<string, unknown>): Promise<unknown> => {
		calls.push({ command, args });
		if (reject.has(command)) {
			return Promise.reject(new Error(`fake shell rejects ${command}`));
		}
		if (answerNull.has(command)) {
			return Promise.resolve(null);
		}
		switch (command) {
			// Event plumbing — the bridge only needs an id back.
			case "plugin:event|listen":
			case "plugin:event|unlisten":
				return Promise.resolve(nextId++);

			// Playback transport.
			case "octavius_playback_play":
				return Promise.resolve(transport({ playing: true }));
			case "octavius_playback_pause":
				return Promise.resolve(transport({ playing: false }));
			case "octavius_playback_seek":
				return Promise.resolve(transport({ playhead_ms: Number(args?.timeMs ?? 0) }));
			case "octavius_playback_step_frame":
				return Promise.resolve(transport());
			case "octavius_playback_set_rate":
				return Promise.resolve(transport({ playback_rate: Number(args?.rate ?? 1) }));
			case "octavius_playback_set_loop":
			case "octavius_playback_stop":
			case "octavius_playback_get_transport":
			case "octavius_playback_sync_from_store":
				return Promise.resolve(transport());

			// Native audio session — the only playback authority.
			case "octavius_audio_session_create":
				return Promise.resolve({ clipCount: 0, durationMs: 0 });
			case "octavius_audio_session_play":
			case "octavius_audio_session_pause":
			case "octavius_audio_session_seek":
			case "octavius_audio_session_dispose":
				return Promise.resolve(null);
			case "octavius_audio_session_is_active":
			case "octavius_audio_session_is_playing":
				return Promise.resolve(true);
			case "octavius_audio_session_playhead":
				return Promise.resolve(0);

			// Preview.
			case "octavius_preview_config":
				return Promise.resolve({
					enabled: Boolean(args?.enabled),
					width: 640,
					height: 360,
					rendering_profile:
						typeof args?.renderingProfile === "string"
							? args.renderingProfile
							: "rgba8_fast",
				});
			case "octavius_render_frame":
				// Deliberately `skipped_sources: []` — a frame that skipped media
				// must classify as `degraded`, and that is asserted separately.
				return Promise.resolve({
					width: 4,
					height: 4,
					png_base64: "AAAA",
					skipped_sources: [],
				});

			default:
				return Promise.resolve(null);
		}
	};

	g.window = {
		__TAURI_INTERNALS__: {
			invoke,
			transformCallback: (cb: (data: unknown) => void) => {
				const id = nextId++;
				callbacks.set(id, cb);
				return id;
			},
			unregisterCallback: (id: number) => {
				callbacks.delete(id);
			},
		},
	};

	return {
		calls,
		reject,
		answerNull,
		restore: () => {
			if (previous === undefined) delete g.window;
			else g.window = previous;
		},
	};
}

/** Bounded poll for an observable, so nothing here races a fixed sleep. */
async function waitFor(pred: () => boolean, what: string, budgetMs = 2000): Promise<void> {
	const giveUpAt = Date.now() + budgetMs;
	while (!pred() && Date.now() < giveUpAt) {
		await new Promise((r) => setTimeout(r, 5));
	}
	assert.ok(pred(), `${what} (not observed within ${budgetMs}ms)`);
}

/**
 * Install the fake shell + all three native surfaces, enable the proof, and run
 * `body`. Everything is torn down and the proof turned back off afterwards, so
 * the module singletons cannot leak into another test file.
 */
async function withNativeSurfaces(
	body: (shell: FakeShell) => Promise<void>,
): Promise<void> {
	const shell = installFakeShell();
	const teardownTransport = installNativeTransportDriver();
	const teardownAudio = installNativeAudioDriver();
	const teardownPreview = installNativePreview();
	setExecutionProofEnabled(true);
	resetExecutionProof();
	try {
		await body(shell);
	} finally {
		resetExecutionProof();
		setExecutionProofEnabled(false);
		teardownPreview();
		uninstallNativePreview();
		teardownAudio();
		teardownTransport();
		shell.restore();
	}
}

/** The verdict a surface reported, or a readable failure. */
function verdict(surface: ExecutionSurface) {
	const rec = getExecutionProofSnapshot().surfaces[surface];
	assert.ok(rec, `${surface} never reported — it is still \`unreached\``);
	return rec;
}

// ─── 1. the gestures actually reach native ──────────────────────────────────

test("performing the transport gestures reaches every headlessly-drivable surface", async () => {
	await withNativeSurfaces(async (shell) => {
		// A real gesture: play, then a seek, then a step — exactly what the manual
		// protocol asks the tester to do.
		await driveNativeTransport({ type: "play" });
		await driveNativeAudio({ type: "play" });
		await driveNativeTransport({ type: "seek", timeMs: 500 });
		await driveNativeAudio({ type: "seek", timeMs: 500 });
		await driveNativeTransport({ type: "stepFrames", frames: 1 });
		await driveNativeAudio({ type: "seek", timeMs: 533 });

		const sent = shell.calls.map((c) => c.command);
		assert.ok(
			sent.includes("octavius_playback_play"),
			"the play gesture must reach Rust, not just the store",
		);
		assert.ok(
			sent.includes("octavius_playback_seek"),
			"the seek gesture must reach Rust",
		);
		assert.ok(
			shell.calls.some((call) =>
				call.command === "octavius_audio_session_create" && call.args?.followTransport === true
			),
			"the audio session must adopt native transport when it finishes loading",
		);
		assert.equal(
			sent.some((command) =>
				command === "octavius_audio_session_play" || command === "octavius_audio_session_seek"
			),
			false,
			"the timeline command already owns audio playback and seeks",
		);

		// The surfaces the proof reports for these gestures.
		assert.equal(verdict("timeline.transport").path, "native");
		assert.equal(verdict("timeline.audio").path, "native");

		// `live.playhead` is driven by the native clock's own writer. Push a tick
		// the way `applyNativeTransport` does when a snapshot arrives.
		pushNativePlayhead(500);
		assert.equal(verdict("live.playhead").path, "native");

		// And the surfaces that no headless gesture can reach must be the ONLY
		// ones left unreached — asserted by name so a regression is legible.
		const unreached = getExecutionProofSnapshot().unreached;
		assert.deepEqual(
			[...unreached].sort(),
			["player.preview-raster", "preview.transport"],
			"only the raster (needs pixels) and the React-owned preview transport may be unreached",
		);
	});
});

// ─── 2. a FAILED dispatch must not be reported as native ────────────────────

test("a rejected transport dispatch is reported as NOT native, and the failure is named", async () => {
	await withNativeSurfaces(async (shell) => {
		shell.reject.add("octavius_playback_play");

		// The driver logs the failure (I.3: never pretend it worked). Capture it so
		// the assertion below can require that it happened, and so the test output
		// stays readable.
		const logged: unknown[][] = [];
		const originalError = console.error;
		console.error = (...args: unknown[]) => {
			logged.push(args);
		};
		try {
			await driveNativeTransport({ type: "play" });
		} finally {
			console.error = originalError;
		}

		const rec = verdict("timeline.transport");
		// THE WHOLE POINT: the intent was `native`, the outcome was not. Before
		// `reviseExecution` this read `native (intent:play)` and the rejection was
		// visible only in the console — the `SET_PLAYER_REF` failure made silent.
		assert.equal(
			rec.path,
			"typescript",
			"a dispatch that failed must not be reported as native",
		);
		assert.equal(rec.reason, "native-dispatch-failed");
		assert.equal(rec.count, 1, "one gesture is one invocation, revised not re-recorded");
		assert.ok(
			logged.length > 0,
			"the failure must also be surfaced, not silently absorbed",
		);
	});
});

test("a command the shell cannot issue at all is reported as not native", async () => {
	await withNativeSurfaces(async (shell) => {
		// `null` is what the real router produces when `invoke` is unavailable —
		// nothing was sent, so the web path is what actually drove the gesture.
		// Recording the intent here would claim native for a command that never
		// left the webview.
		shell.answerNull.add("octavius_playback_set_rate");

		await driveNativeTransport({ type: "rate", rate: 2 });

		const rec = verdict("timeline.transport");
		assert.equal(rec.path, "typescript", "nothing was sent, so native did not run");
		assert.equal(rec.reason, "native-invoke-unavailable");
		assert.equal(rec.count, 1, "one gesture is one invocation, revised not re-recorded");
	});
});

// ─── 3. enabling the native preview must actually request a frame ───────────

test("enabling the native preview requests a frame and publishes it", async () => {
	await withNativeSurfaces(async (shell) => {
		// The user-facing half of Track 2: without an on-demand frame, turning the
		// switch on while PAUSED shows nothing until play is pressed, which reads
		// as a broken switch (and is exactly "enabling Native makes it black").
		const config = await setNativePreviewEnabled(true);
		assert.equal(config?.enabled, true, "the shell confirmed the loop is on");

		refreshNativePreviewNow();

		await waitFor(
			() => shell.calls.some((c) => c.command === "octavius_render_frame"),
			"enabling the preview must request a frame on demand",
		);

		await waitFor(
			() => getNativePreviewImage() !== null,
			"the requested frame must be published to the mirror the monitor paints from",
		);

		const image = getNativePreviewImage();
		assert.equal(image?.width, 4);
		assert.deepEqual(
			image?.skipped_sources,
			[],
			"a frame that skipped nothing carries an empty list, not a missing field",
		);

		// Turning it off must stop the on-demand path rather than keep rendering
		// frames the user switched off.
		await setNativePreviewEnabled(false);
		const before = shell.calls.filter((c) => c.command === "octavius_render_frame").length;
		refreshNativePreviewNow();
		await new Promise((r) => setTimeout(r, 20));
		assert.equal(
			shell.calls.filter((c) => c.command === "octavius_render_frame").length,
			before,
			"a disabled preview must not request frames",
		);
	});
});

// ─── 4. the surfaces the proof knows about are all accounted for ────────────

test("the proof accounts for every surface, and the harness reaches all but two", async () => {
	await withNativeSurfaces(async () => {
		await driveNativeTransport({ type: "pause" });
		await driveNativeAudio({ type: "pause" });

		const snap = getExecutionProofSnapshot();
		const accounted = new Set([...Object.keys(snap.surfaces), ...snap.unreached]);
		assert.equal(
			accounted.size,
			EXECUTION_SURFACES.length,
			"every surface is either recorded or explicitly unreached",
		);
		for (const surface of EXECUTION_SURFACES) {
			assert.ok(accounted.has(surface), `${surface} is accounted for`);
		}
	});
});
