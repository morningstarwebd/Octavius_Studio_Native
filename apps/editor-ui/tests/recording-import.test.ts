/**
 * recording-import.test.ts
 *
 * A picked video (plus an optional `.json` telemetry sidecar) becomes an
 * ordinary clip with `details.recordly` — the same adopt step a live take
 * uses. These cover the sidecar repair rules and the import outcome, without
 * Tauri or a real file picker.
 *
 * Run with: node --import tsx --test tests/recording-import.test.ts
 */

import assert from "node:assert/strict";
import { describe, it } from "node:test";
import type { UploadedFile } from "../src/features/editor/engine/engine-core";
import {
	importedCaptureMetadata,
	importRecordingFile,
	isRecordingFile,
	isSidecarFile,
	parseRecordingSidecar,
} from "../src/features/editor/recordly/adapters/recording-import";

const UPLOAD: UploadedFile = {
	id: "asset-9",
	fileName: "Old Capture.mp4",
	filePath: "C:\\Project\\assets\\abc.mp4",
	fileSize: 4096,
	contentType: "video/mp4",
	type: "video",
	objectUrl: "http://asset.localhost/abc.mp4",
	nativePath: "C:\\Project\\assets\\abc.mp4",
	status: "completed",
	progress: 100,
	createdAt: 0,
	duration: 12.5,
	width: 2560,
	height: 1440,
	fps: 60,
};

function fakeFile(name: string, type = ""): File {
	return new File(["x"], name, { type });
}

describe("recording file classification", () => {
	it("treats video files as footage and json files as sidecars", () => {
		assert.equal(isRecordingFile(fakeFile("take.mp4", "video/mp4")), true);
		assert.equal(isRecordingFile(fakeFile("take.MKV")), true);
		assert.equal(isRecordingFile(fakeFile("notes.json", "application/json")), false);
		assert.equal(isSidecarFile(fakeFile("notes.json", "application/json")), true);
		assert.equal(isSidecarFile(fakeFile("take.mp4", "video/mp4")), false);
	});
});

describe("telemetry sidecar", () => {
	it("reads cursor samples from each accepted shape", () => {
		const fromCursor = parseRecordingSidecar(
			JSON.stringify({ cursor: [{ timeMs: 5, cx: 0.5, cy: 0.5, interaction: "click" }] }),
		);
		assert.deepEqual(fromCursor.telemetry, [
			{ timeMs: 5, cx: 0.5, cy: 0.5, interactionType: "click" },
		]);

		const bare = parseRecordingSidecar(
			JSON.stringify([{ timeMs: 1, cx: 2, cy: -1 }]),
		);
		assert.deepEqual(bare.telemetry, [{ timeMs: 1, cx: 1, cy: 0 }]);

		const alias = parseRecordingSidecar(
			JSON.stringify({ telemetry: [{ timeMs: 2, cx: 0.25, cy: 0.75 }] }),
		);
		assert.equal(alias.telemetry.length, 1);
	});

	it("refines capture provenance but ignores impossible numbers", () => {
		const sidecar = parseRecordingSidecar(
			JSON.stringify({
				capture: {
					sourceKind: "window",
					captureWidth: 1920,
					captureHeight: -5,
					captureFps: "fast",
					windowTitle: "Editor",
					pauseIntervals: [
						{ startMs: 100, endMs: 200 },
						{ startMs: 400, endMs: 300 },
					],
				},
			}),
		);
		assert.deepEqual(sidecar.capture, {
			sourceKind: "window",
			captureWidth: 1920,
			windowTitle: "Editor",
			pauseIntervals: [{ startMs: 100, endMs: 200 }],
		});
	});

	it("reports an unreadable sidecar instead of failing the import", () => {
		const sidecar = parseRecordingSidecar("{oops");
		assert.deepEqual(sidecar.telemetry, []);
		assert.deepEqual(sidecar.capture, {});
		assert.match(sidecar.warnings[0] ?? "", /not valid JSON/);

		const empty = parseRecordingSidecar(JSON.stringify({ cursor: [] }));
		assert.deepEqual(empty.warnings, []);
	});
});

describe("imported capture metadata", () => {
	it("defaults to imported provenance and probe dimensions", () => {
		assert.deepEqual(importedCaptureMetadata(UPLOAD, parseRecordingSidecar("{}")), {
			sourceKind: "imported",
			captureWidth: 2560,
			captureHeight: 1440,
			captureFps: 60,
			coordinateSpace: "captured-frame-normalized",
			captureClockOriginMs: 0,
		});
	});
});

describe("importRecordingFile", () => {
	function deps(sidecarText: string | null, dispatched: unknown[]) {
		return {
			importFile: () => Promise.resolve(UPLOAD),
			readText: () =>
				sidecarText === null
					? Promise.reject(new Error("unreadable"))
					: Promise.resolve(sidecarText),
			placeClip: () =>
				Promise.resolve({ success: true, error: null, clipId: "clip-9" }),
			dispatch: (command: unknown) => {
				dispatched.push(command);
				return Promise.resolve(true);
			},
		};
	}

	it("adopts the video with the sidecar's telemetry", async () => {
		const dispatched: Array<{ type: string; payload?: Record<string, unknown> }> =
			[];
		const outcome = await importRecordingFile(
			fakeFile("take.mp4", "video/mp4"),
			fakeFile("take.json", "application/json"),
			deps(
				JSON.stringify({
					cursor: [{ timeMs: 10, cx: 0.5, cy: 0.5 }],
					capture: { captureWidth: 1280 },
				}),
				dispatched,
			),
		);

		assert.deepEqual(outcome, {
			ok: true,
			clipId: "clip-9",
			assetId: "asset-9",
			error: null,
			warnings: [],
		});
		assert.deepEqual(
			dispatched.map((command) => command.type),
			["UPDATE_CLIP"],
		);
		const recordly = (
			dispatched[0]?.payload as {
				details?: {
					recordly?: {
						capture?: { sourceKind: string; captureWidth: number };
						cursor: { telemetry: unknown[] };
					};
				};
			}
		)?.details?.recordly;
		assert.equal(recordly?.capture?.sourceKind, "imported");
		assert.equal(recordly?.capture?.captureWidth, 1280);
		assert.equal(recordly?.cursor.telemetry.length, 1);
	});

	it("imports without a sidecar and warns when it cannot be read", async () => {
		const dispatched: unknown[] = [];
		const outcome = await importRecordingFile(
			fakeFile("take.mp4", "video/mp4"),
			fakeFile("take.json", "application/json"),
			deps(null, dispatched),
		);
		assert.equal(outcome.ok, true);
		assert.ok(outcome.warnings.some((warning) => /could not be read/.test(warning)));

		const plain = await importRecordingFile(
			fakeFile("take.mp4", "video/mp4"),
			null,
			deps(null, dispatched),
		);
		assert.equal(plain.ok, true);
		assert.deepEqual(plain.warnings, []);
	});

	it("refuses off-shell instead of pretending the file was imported", async () => {
		const outcome = await importRecordingFile(
			fakeFile("take.mp4", "video/mp4"),
			null,
			{
				importFile: () => Promise.resolve(null),
				readText: () => Promise.resolve(""),
				placeClip: () => Promise.reject(new Error("must not be called")),
				dispatch: () => Promise.resolve(true),
			},
		);
		assert.equal(outcome.ok, false);
		assert.match(outcome.error ?? "", /native app/);
	});
});
