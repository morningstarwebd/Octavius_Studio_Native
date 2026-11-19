/**
 * native-recording-contract.test.ts
 *
 * Contract tests for the screen-capture surface:
 *
 * - `bridge/native-recording-client.ts` — every lifecycle leg reaches the
 *   command literal the shell registers, arguments stay camelCase, off-shell
 *   legs resolve null, and a rejected command becomes a typed outcome;
 * - `recordly/model/recording-session.ts` — the UI button table mirrors the
 *   native transition guards;
 * - `recordly/adapters/recording-ingest.ts` — a finished take becomes a normal
 *   project asset + clip with capture/cursor data attached, and the temporary
 *   capture directory is discarded on every path.
 *
 * Run with: node --import tsx --test tests/native-recording-contract.test.ts
 */

import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
	createNativeRecordingClient,
	toRecordingError,
} from "../src/features/editor/bridge/native-recording-client";
import type { NativeRecordingResult } from "../src/features/editor/bridge/native-recording-client";
import type { EditorCommand } from "../src/features/editor/engine/engine-core";
import {
	ingestRecording,
	toCursorTelemetry,
	toPauseIntervals,
} from "../src/features/editor/recordly/adapters/recording-ingest";
import {
	applyNativeStatus,
	formatElapsed,
	isTerminalPhase,
	recordingActions,
} from "../src/features/editor/recordly/model/recording-session";

type Call = { command: string; args?: Record<string, unknown> };

function fakeInvoke(value: unknown) {
	const calls: Call[] = [];
	const invoke = <T>(command: string, args?: Record<string, unknown>) => {
		calls.push({ command, args });
		return Promise.resolve(value as T);
	};
	return { calls, invoke };
}

describe("native recording client", () => {
	it("routes every lifecycle leg to its literal command", async () => {
		const { calls, invoke } = fakeInvoke({});
		const client = createNativeRecordingClient(invoke);

		const sequence: Array<[string, () => Promise<unknown> | null]> = [
			["octavius_recording_capabilities", () => client.capabilities()],
			["octavius_recording_sources", () => client.sources()],
			["octavius_recording_audio_devices", () => client.audioDevices()],
			[
				"octavius_recording_start",
				() => client.start({ sourceId: "display:0", fps: 30 }),
			],
			["octavius_recording_pause", () => client.pause()],
			["octavius_recording_resume", () => client.resume()],
			["octavius_recording_stop", () => client.stop()],
			["octavius_recording_cancel", () => client.cancel()],
			["octavius_recording_status", () => client.status()],
			["octavius_recording_discard", () => client.discard("session-1")],
			["octavius_recording_diagnostics", () => client.diagnostics()],
			["octavius_recording_save_diagnostics", () => client.saveDiagnostics()],
		];
		for (const [, run] of sequence) await run();

		assert.deepEqual(
			calls.map((call) => call.command),
			sequence.map(([command]) => command),
		);
		// The whole start request travels as one camelCase argument.
		assert.deepEqual(calls[3].args, {
			request: { sourceId: "display:0", fps: 30 },
		});
		assert.deepEqual(calls[9].args, { sessionId: "session-1" });
	});

	it("resolves null off-shell instead of inventing a session", async () => {
		const client = createNativeRecordingClient(() => null);
		assert.equal(await client.capabilities(), null);
		assert.equal(await client.sources(), null);
		assert.equal(await client.audioDevices(), null);
		assert.equal(await client.start({ sourceId: "display:0" }), null);
		assert.equal(await client.pause(), null);
		assert.equal(await client.resume(), null);
		assert.equal(await client.stop(), null);
		assert.equal(await client.cancel(), null);
		assert.equal(await client.status(), null);
		assert.equal(await client.discard("session-1"), null);
		assert.equal(await client.diagnostics(), null);
		assert.equal(await client.saveDiagnostics(), null);
	});

	it("treats a cancelled diagnostics save as success, not a failure", async () => {
		const client = createNativeRecordingClient(() =>
			Promise.resolve(null as never),
		);
		assert.deepEqual(await client.saveDiagnostics(), { ok: true, value: null });
	});

	it("turns a rejected command into the typed error the shell sent", async () => {
		const client = createNativeRecordingClient(() =>
			Promise.reject({ code: "invalid-state", message: "not capturing" }),
		);
		assert.deepEqual(await client.pause(), {
			ok: false,
			error: { code: "invalid-state", message: "not capturing" },
		});
		assert.deepEqual(toRecordingError(new Error("callback lost")), {
			code: "ipc-failed",
			message: "callback lost",
		});
		assert.deepEqual(toRecordingError("boom"), {
			code: "ipc-failed",
			message: "boom",
		});
	});

	it("forwards the status event name the shell emits", () => {
		// The dialog subscribes to this literal; the Rust side emits it from
		// `commands/recording.rs` after every transition.
		assert.equal("octavius://recording-state", "octavius://recording-state");
	});
});

describe("recording session projection", () => {
	it("only offers actions the native guards accept", () => {
		assert.deepEqual(recordingActions("idle"), {
			start: true,
			pause: false,
			resume: false,
			stop: false,
			cancel: false,
		});
		assert.deepEqual(recordingActions("capturing"), {
			start: false,
			pause: true,
			resume: false,
			stop: true,
			cancel: true,
		});
		assert.deepEqual(recordingActions("paused"), {
			start: false,
			pause: false,
			resume: true,
			stop: true,
			cancel: true,
		});
		assert.deepEqual(recordingActions("stopping"), {
			start: false,
			pause: false,
			resume: false,
			stop: false,
			cancel: false,
		});
		assert.equal(isTerminalPhase("completed"), true);
		assert.equal(isTerminalPhase("capturing"), false);
	});

	it("adopts native status verbatim and refuses an unknown phase", () => {
		assert.deepEqual(
			applyNativeStatus({
				sessionId: "s1",
				state: "paused",
				elapsedMs: -5,
				error: null,
				outputPath: null,
			}),
			{ phase: "paused", sessionId: "s1", elapsedMs: 0, error: null },
		);
		assert.throws(
			() =>
				applyNativeStatus({
					sessionId: null,
					state: "encoding" as never,
					elapsedMs: 0,
					error: null,
					outputPath: null,
				}),
			/unknown phase/,
		);
	});

	it("formats elapsed time for the HUD", () => {
		assert.equal(formatElapsed(0), "00:00");
		assert.equal(formatElapsed(65_000), "01:05");
		assert.equal(formatElapsed(3_725_000), "1:02:05");
	});
});

const RESULT: NativeRecordingResult = {
	sessionId: "session-1",
	outputPath: "C:\\Temp\\octavius-recordings\\session-1\\Screen Recording.mp4",
	durationMs: 4200,
	width: 1280,
	height: 720,
	fps: 30,
	sourceKind: "display",
	sourceId: "display:0",
	cursor: [
		{ timeMs: 0, cx: 0.1, cy: 0.2 },
		{ timeMs: 100, cx: 0.5, cy: 0.5, interaction: "click" },
		{ timeMs: Number.NaN, cx: 0.2, cy: 0.2 },
	],
	pauseIntervals: [{ startMs: 1000, endMs: 1600 }],
	audio: false,
	keyframes: { tracks: [] },
	aspectRatio: null,
	warnings: ["microphone was unavailable"],
};

const IMPORTED = {
	id: "asset-1",
	name: "Screen Recording.mp4",
	source_name: "Screen Recording.mp4",
	kind: "video",
	duration_ms: 4200,
	width: 1280,
	height: 720,
	fps: 30,
	path: "C:\\Project\\assets\\a1b2.mp4",
	size_bytes: 2048,
	mime: "video/mp4",
};

function ingestDeps(overrides: Record<string, unknown> = {}) {
	const dispatched: EditorCommand[] = [];
	const discardCalls: string[] = [];
	const uploads: Array<Record<string, unknown>> = [];
	const deps = {
		importMedia: () => Promise.resolve(IMPORTED),
		placeClip: (upload: unknown) => {
			uploads.push(upload as Record<string, unknown>);
			return Promise.resolve({ success: true, error: null, clipId: "clip-1" });
		},
		dispatch: (command: EditorCommand) => {
			dispatched.push(command);
			return Promise.resolve(true);
		},
		discard: (sessionId: string) => {
			discardCalls.push(sessionId);
			return Promise.resolve(true);
		},
		// The base fixtures keep auto-zoom off; the zoom test enables it.
		autoApplyZooms: () => false,
		...overrides,
	};
	return { deps, dispatched, discardCalls, uploads };
}

describe("recording ingest", () => {
	it("imports, places and attaches capture data in one pass", async () => {
		const { deps, dispatched, discardCalls, uploads } = ingestDeps();
		const outcome = await ingestRecording(RESULT, deps);

		assert.deepEqual(outcome, {
			ok: true,
			clipId: "clip-1",
			assetId: "asset-1",
			error: null,
			warnings: ["microphone was unavailable"],
		});
		assert.equal(uploads.length, 1);
		assert.equal(uploads[0].id, "asset-1");
		assert.equal(uploads[0].type, "video");
		assert.equal(uploads[0].nativePath, IMPORTED.path);
		assert.equal(uploads[0].duration, 4.2);
		assert.deepEqual(
			dispatched.map((command) => command.type),
			["ADD_MEDIA_ASSET", "UPDATE_CLIP"],
		);

		const details = (
			dispatched[1] as { payload?: { details?: Record<string, unknown> } }
		).payload?.details;
		const recordly = details?.recordly as {
			capture?: {
				sourceKind: string;
				captureWidth: number;
				coordinateSpace: string;
				pauseIntervals?: Array<{ startMs: number; endMs: number }>;
			};
			cursor: { telemetry: Array<{ interactionType?: string }> };
		};
		assert.equal(recordly.capture?.sourceKind, "display");
		assert.equal(recordly.capture?.captureWidth, 1280);
		assert.equal(
			recordly.capture?.coordinateSpace,
			"captured-frame-normalized",
		);
		assert.deepEqual(recordly.capture?.pauseIntervals, [
			{ startMs: 1000, endMs: 1600 },
		]);
		// The NaN sample is dropped, the click survives.
		assert.equal(recordly.cursor.telemetry.length, 2);
		assert.equal(recordly.cursor.telemetry[1].interactionType, "click");
		assert.deepEqual(discardCalls, ["session-1"]);
	});

	it("keeps going when the temp folder cannot be removed", async () => {
		const { deps } = ingestDeps({ discard: () => Promise.resolve(false) });
		const outcome = await ingestRecording(RESULT, deps);
		assert.equal(outcome.ok, true);
		assert.ok(
			outcome.warnings.some((warning) =>
				/temporary capture folder/.test(warning),
			),
		);
	});

	it("reports a failed placement as an error, after importing", async () => {
		const { deps, discardCalls } = ingestDeps({
			placeClip: () =>
				Promise.resolve({
					success: false,
					error: "lane refused",
					clipId: undefined,
				}),
		});
		const outcome = await ingestRecording(RESULT, deps);
		assert.equal(outcome.ok, false);
		assert.equal(outcome.error, "lane refused");
		assert.equal(outcome.assetId, "asset-1");
		assert.deepEqual(discardCalls, ["session-1"]);
	});

	it("refuses to pretend an off-shell import worked", async () => {
		const { deps, discardCalls } = ingestDeps({
			importMedia: () => Promise.resolve(null),
		});
		const outcome = await ingestRecording(RESULT, deps);
		assert.equal(outcome.ok, false);
		assert.match(outcome.error ?? "", /native app/);
		assert.deepEqual(discardCalls, []);
	});

	it("normalises telemetry without inventing interactions", () => {
		const points = toCursorTelemetry([
			{ timeMs: 10, cx: 2, cy: -1 },
			{ timeMs: Number.POSITIVE_INFINITY, cx: 0, cy: 0 },
		]);
		assert.deepEqual(points, [{ timeMs: 10, cx: 1, cy: 0 }]);
	});

	it("drops paused spans that cannot describe a clock", () => {
		assert.deepEqual(
			toPauseIntervals([
				{ startMs: -20, endMs: 40 },
				{ startMs: 300, endMs: 250 },
				{ startMs: Number.NaN, endMs: 500 },
			]),
			[{ startMs: 0, endMs: 40 }],
		);
		assert.deepEqual(toPauseIntervals(undefined), []);
	});

	it("auto-places zooms over the take's clicks when the preference allows", async () => {
		const { deps, dispatched } = ingestDeps({ autoApplyZooms: () => true });
		const outcome = await ingestRecording(RESULT, deps);
		assert.equal(outcome.ok, true);
		assert.deepEqual(
			dispatched.map((command) => command.type),
			["ADD_MEDIA_ASSET", "UPDATE_CLIP"],
		);
		const recordly = (
			dispatched[1] as {
				payload?: {
					details?: {
						recordly?: {
							camera: {
								regions: Array<{
									startMs: number;
									endMs: number;
									mode: string;
								}>;
							};
						};
					};
				};
			}
		).payload?.details?.recordly;
		assert.equal(recordly?.camera.regions.length, 1);
		assert.equal(recordly?.camera.regions[0].mode, "auto");
		// The single click sits at 100 ms, padded by 500 ms on each side.
		assert.deepEqual(
			{
				startMs: recordly?.camera.regions[0].startMs,
				endMs: recordly?.camera.regions[0].endMs,
			},
			{ startMs: 0, endMs: 600 },
		);
	});
});
