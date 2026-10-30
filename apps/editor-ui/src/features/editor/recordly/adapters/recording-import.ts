/**
 * recordly/adapters/recording-import.ts
 *
 * Adopts a video the user already has as a screen recording: a normal
 * `MediaAsset` + timeline clip, with `details.recordly.capture`
 * (`sourceKind: "imported"` when the sidecar does not say otherwise) and, when
 * a telemetry sidecar is picked too, the same cursor telemetry a live take
 * carries.
 *
 * ── Sidecar format ──
 *
 * The format is ours: `{ "version": 1, "cursor": [...], "capture": {...} }`.
 * `telemetry` is accepted as an alias for `cursor`, and a bare array of
 * samples is accepted too, because the samples are the useful part and a
 * sidecar written by hand often contains only them. Unknown keys are ignored
 * and malformed samples are dropped: the video is still perfectly usable.
 *
 * ── One adopt step ──
 *
 * Placement and `details.recordly` initialisation go through
 * `adoptRecording` in `recording-ingest.ts`, exactly as a finished capture
 * does — a re-imported file and a fresh take must not produce different clips.
 */

import { handleFileUpload } from "@/store/upload-store";
import type { NativeCursorSample } from "../../bridge/native-recording-client";
import type { UploadedFile } from "../../engine/engine-core";
import type {
	CaptureMetadata,
	CursorTelemetryPoint,
	PauseInterval,
} from "../types";
import {
	type RecordingAdoptDeps,
	type RecordingIngestOutcome,
	adoptRecording,
	captureSourceKind,
	defaultAdoptDeps,
	toCursorTelemetry,
	toPauseIntervals,
} from "./recording-ingest";

const VIDEO_EXTENSION = /\.(mp4|mov|mkv|webm|m4v)$/i;

/** The picked file can be treated as footage, whatever the browser typed it. */
export function isRecordingFile(file: File): boolean {
	return file.type.startsWith("video/") || VIDEO_EXTENSION.test(file.name);
}

/** A `.json` file is a telemetry sidecar; anything else is not. */
export function isSidecarFile(file: File): boolean {
	return file.type === "application/json" || /\.json$/i.test(file.name);
}

/** Capture provenance a sidecar may refine; dimensions come from the probe. */
export type SidecarCapture = Partial<
	Pick<
		CaptureMetadata,
		| "sourceKind"
		| "captureWidth"
		| "captureHeight"
		| "captureFps"
		| "displayId"
		| "windowTitle"
		| "pauseIntervals"
	>
>;

export interface RecordingSidecar {
	telemetry: CursorTelemetryPoint[];
	capture: SidecarCapture;
	warnings: string[];
}

const EMPTY_SIDECAR: RecordingSidecar = {
	telemetry: [],
	capture: {},
	warnings: [],
};

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === "object" && value !== null;
}

function positive(value: unknown): number | undefined {
	return typeof value === "number" && Number.isFinite(value) && value > 0
		? value
		: undefined;
}

function text(value: unknown): string | undefined {
	return typeof value === "string" && value.trim() ? value : undefined;
}

/** Repair one sidecar's JSON text into telemetry + capture refinements. */
export function parseRecordingSidecar(source: string): RecordingSidecar {
	let root: unknown;
	try {
		root = JSON.parse(source);
	} catch {
		return {
			...EMPTY_SIDECAR,
			warnings: [
				"The telemetry sidecar is not valid JSON; the recording was imported without it.",
			],
		};
	}

	const samples: NativeCursorSample[] = Array.isArray(root)
		? (root as NativeCursorSample[])
		: isRecord(root)
			? ((root.cursor ?? root.telemetry) as NativeCursorSample[])
			: [];
	const telemetry = toCursorTelemetry(
		Array.isArray(samples) ? samples : [],
	);

	const rawCapture = isRecord(root) && isRecord(root.capture) ? root.capture : {};
	const capture: SidecarCapture = {};
	const sourceKind = text(rawCapture.sourceKind);
	if (sourceKind) capture.sourceKind = captureSourceKind(sourceKind);
	const width = positive(rawCapture.captureWidth);
	if (width !== undefined) capture.captureWidth = width;
	const height = positive(rawCapture.captureHeight);
	if (height !== undefined) capture.captureHeight = height;
	const fps = positive(rawCapture.captureFps);
	if (fps !== undefined) capture.captureFps = fps;
	const displayId = text(rawCapture.displayId);
	if (displayId) capture.displayId = displayId;
	const windowTitle = text(rawCapture.windowTitle);
	if (windowTitle) capture.windowTitle = windowTitle;
	const pauseIntervals = toPauseIntervals(
		Array.isArray(rawCapture.pauseIntervals)
			? (rawCapture.pauseIntervals as PauseInterval[])
			: undefined,
	);
	if (pauseIntervals.length > 0) capture.pauseIntervals = pauseIntervals;

	const warnings: string[] = [];
	if (Array.isArray(samples) && samples.length > 0 && telemetry.length === 0) {
		warnings.push(
			"The telemetry sidecar contained no usable samples; the recording was imported without pointer data.",
		);
	}

	return { telemetry, capture, warnings };
}

/** Injected seams, so the import is testable without Tauri or a real picker. */
export interface RecordingImportDeps extends RecordingAdoptDeps {
	/** Copies a picked file into project storage and registers the library row. */
	importFile: (file: File) => Promise<UploadedFile | null>;
	/** Reads the sidecar as text. */
	readText: (file: File) => Promise<string>;
}

const defaultDeps: RecordingImportDeps = {
	importFile: async (file) => {
		// The shared upload pipeline already registers both rows under the native
		// asset id; placing the clip is left to `adoptRecording` below.
		const report = await handleFileUpload([file]);
		return report.uploaded[0] ?? null;
	},
	readText: (file) => file.text(),
	...defaultAdoptDeps,
};

/** Capture metadata for an imported file: probe values, refined by the sidecar. */
export function importedCaptureMetadata(
	upload: UploadedFile,
	sidecar: RecordingSidecar,
): CaptureMetadata {
	const capture: CaptureMetadata = {
		sourceKind: sidecar.capture.sourceKind ?? "imported",
		captureWidth: sidecar.capture.captureWidth ?? upload.width ?? 0,
		captureHeight: sidecar.capture.captureHeight ?? upload.height ?? 0,
		coordinateSpace: "captured-frame-normalized",
		captureClockOriginMs: 0,
	};
	const fps = sidecar.capture.captureFps ?? upload.fps;
	if (fps !== undefined) capture.captureFps = fps;
	if (sidecar.capture.displayId) capture.displayId = sidecar.capture.displayId;
	if (sidecar.capture.windowTitle) {
		capture.windowTitle = sidecar.capture.windowTitle;
	}
	if (sidecar.capture.pauseIntervals?.length) {
		capture.pauseIntervals = sidecar.capture.pauseIntervals;
	}
	return capture;
}

/**
 * Import a picked video (and, optionally, its telemetry sidecar) as a screen
 * recording. Never throws: every failure is an outcome the dialog can show.
 */
export async function importRecordingFile(
	video: File,
	sidecarFile: File | null,
	deps: RecordingImportDeps = defaultDeps,
): Promise<RecordingIngestOutcome> {
	const warnings: string[] = [];

	let upload: UploadedFile | null;
	try {
		upload = await deps.importFile(video);
	} catch (error) {
		return {
			ok: false,
			clipId: null,
			assetId: null,
			error: `The recording could not be imported: ${
				error instanceof Error ? error.message : String(error)
			}`,
			warnings,
		};
	}
	if (!upload) {
		return {
			ok: false,
			clipId: null,
			assetId: null,
			error: "Screen recordings can only be imported in the native app.",
			warnings,
		};
	}

	let sidecar: RecordingSidecar = EMPTY_SIDECAR;
	if (sidecarFile) {
		try {
			sidecar = parseRecordingSidecar(await deps.readText(sidecarFile));
		} catch (error) {
			warnings.push(
				`The telemetry sidecar could not be read: ${
					error instanceof Error ? error.message : String(error)
				}`,
			);
		}
	}
	warnings.push(...sidecar.warnings);

	return adoptRecording(
		upload,
		importedCaptureMetadata(upload, sidecar),
		sidecar.telemetry,
		deps,
		warnings,
	);
}
