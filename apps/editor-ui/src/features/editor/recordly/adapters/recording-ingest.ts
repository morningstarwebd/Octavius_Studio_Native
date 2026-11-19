/**
 * recordly/adapters/recording-ingest.ts
 *
 * Turns a finished native capture into a normal Octavius project asset and an
 * ordinary video clip with the Screen Recording metadata attached.
 *
 * ── Why an adapter, not logic in the dialog ──
 *
 * The capture session writes a temporary MP4. Everything that follows —
 * copying it into project storage, registering the library rows, placing the
 * clip, attaching capture/cursor data — is ordinary editor work. Keeping it in
 * one testable function means the dialog is only a picker + buttons, and the
 * ingest can be verified without a Tauri shell (deps are injected).
 *
 * ── Identity ──
 *
 * `octavius_import_media` already registers the `MediaAsset` in the native
 * store, so the import id is the single identity used for the upload row, the
 * mirror media row and the clip's `assetId`. Minting a second id here is what
 * made the library show the same file twice in earlier import code.
 *
 * ── One adopt step ──
 *
 * `adoptRecording` places the clip and initialises `details.recordly`; both
 * the finished-capture ingest and the "import a recording" adapter call it, so
 * a fresh take and a re-imported file cannot diverge.
 *
 * ── Cleanup ──
 *
 * The temporary session directory is discarded only after the bytes are in
 * project storage. A failed discard is a warning, never a failed ingest: the
 * native session sweeps abandoned capture dirs on the next start.
 */

import { addFileToTimeline } from "@/store/upload-store";
import {
	dispatchEditorCommand,
	dispatchEditorCommands,
} from "../../bridge/dispatch-facade";
import {
	type NativeImportResult,
	nativeMediaClient,
} from "../../bridge/native-media-client";
import {
	type NativeGeneratedKeyframes,
	type NativeRecordingResult,
	nativeRecordingClient,
} from "../../bridge/native-recording-client";
import { addMediaAsset, addUpload, setCanvas, setKeyframeTracks } from "../../engine/commands";
import { freshRecordingZoomRegions } from "./recording-fallback-zoom";
import { toKeyframeTracks } from "./recording-keyframes";
import { buildRows } from "./recording-rows";
import type {
	EditorCommand,
	MediaAsset,
	UploadedFile,
} from "../../engine/engine-core";
import {
	createDefaultRecordlyData,
	initializeRecordlyCommand,
	setZoomRegionsCommand,
} from "../commands";
import { DEFAULT_APPEARANCE, DEFAULT_CAMERA, DEFAULT_CURSOR } from "../defaults";
import { resolveCanvasSize } from "../layout";
import type {
	AspectRatio,
	CaptureMetadata,
	CursorTelemetryPoint,
	ZoomRegion,
} from "../types";
import { captureMetadataFrom, toCursorTelemetry } from "./recording-metadata";

export {
	captureMetadataFrom,
	captureSourceKind,
	toCursorTelemetry,
	toPauseIntervals,
} from "./recording-metadata";

/** Placement result of the timeline insert (`addFileToTimeline`). */
export interface ClipPlacement {
	success: boolean;
	error: string | null;
	clipId?: string;
}

/** Seams the adopt step needs; ingest adds the import and discard legs. */
export interface RecordingAdoptDeps {
	/** Adds the library row / places the clip; resolves the created clip id. */
	placeClip: (upload: UploadedFile) => Promise<ClipPlacement>;
	dispatch: (command: EditorCommand) => Promise<boolean | null>;
	/** Optional atomic batch for the one ingest intent (native rollback on failure). */
	dispatchBatch?: (commands: readonly EditorCommand[]) => Promise<boolean | null>;
}

/** Injected seams, so ingest is testable without Tauri or the engine store. */
export interface RecordingIngestDeps extends RecordingAdoptDeps {
	/** Copies the temp capture into project storage (registers the asset). */
	importMedia: (path: string) => Promise<NativeImportResult | null>;
	/** Deletes the temporary capture dir; false for unknown/already gone. */
	discard: (sessionId: string) => Promise<boolean | null>;
	/** Whether a fresh take gets auto-zoom regions; defaults to the stored preference. */
	autoApplyZooms?: () => boolean;
	/** Host platform for the portrait-window rule; defaults to the browser's. */
	platform?: () => string | undefined;
	now?: () => number;
}

/** What the caller shows the user. `warnings` are non-fatal and worth logging. */
export interface RecordingIngestOutcome {
	ok: boolean;
	/** Timeline clip that now carries the recording, when placement worked. */
	clipId: string | null;
	/** Project-storage asset id (the library row identity). */
	assetId: string | null;
	error: string | null;
	warnings: string[];
}

/** Default placement/dispatch seams, shared by capture ingest and file import. */
export const defaultAdoptDeps: RecordingAdoptDeps = {
	placeClip: async (upload) => {
		// The library rows go through the facade so the authoritative store gets
		// them too; the local dispatch inside the facade renders them at once.
		await dispatchEditorCommand(addUpload(upload));
		return addFileToTimeline(upload);
	},
	dispatch: (command) => dispatchEditorCommand(command),
	dispatchBatch: (commands) => dispatchEditorCommands(commands),
};

/** Default seams: the real IPC clients, the real facade and the real store. */
const defaultDeps: RecordingIngestDeps = {
	importMedia: (path) => nativeMediaClient.importMedia(path),
	...defaultAdoptDeps,
	discard: (sessionId) => nativeRecordingClient.discard(sessionId),
	now: () => Date.now(),
};

function messageOf(error: unknown): string {
	return error instanceof Error ? error.message : String(error);
}

/**
 * Place an already-registered video and initialise its screen-recording data.
 *
 * Shared by the capture ingest and the "import a recording" entry point, so
 * both produce the identical clip shape (the alternative — a second
 * initialisation path — is how the two copies drifted apart before).
 */
export async function adoptRecording(
	upload: UploadedFile,
	capture: CaptureMetadata,
	telemetry: readonly CursorTelemetryPoint[],
	deps: RecordingAdoptDeps,
	warnings: string[],
	zoomRegions: readonly ZoomRegion[] = [],
	keyframes?: NativeGeneratedKeyframes,
	aspectRatio?: string | null,
): Promise<RecordingIngestOutcome> {
	const placement = await deps.placeClip(upload);
	const clipId = placement.success ? (placement.clipId ?? null) : null;
	if (!placement.success || !clipId) {
		return {
			ok: false,
			clipId,
			assetId: upload.id,
			error:
				placement.error ??
				"The recording was imported but could not be placed on the timeline.",
			warnings,
		};
	}

	const cursor = { ...DEFAULT_CURSOR, telemetry: [...telemetry] };
	const nativeMotion = !!keyframes?.tracks.length;
	const camera = nativeMotion
		? { ...DEFAULT_CAMERA, keyframesDriven: true }
		: DEFAULT_CAMERA;
	const format = aspectRatio && aspectRatio !== "native" ? (aspectRatio as AspectRatio) : null;
	const appearance = format
		? { ...DEFAULT_APPEARANCE, aspectRatio: format }
		: DEFAULT_APPEARANCE;
	const data = createDefaultRecordlyData({ capture, cursor, camera, appearance });
	const commands: EditorCommand[] = [
		zoomRegions.length > 0
			? setZoomRegionsCommand(clipId, data, [...zoomRegions])
			: initializeRecordlyCommand(clipId, { capture, cursor, camera, appearance }),
	];
	if (format) {
		const { width, height } = resolveCanvasSize(
			format,
			capture.captureWidth,
			capture.captureHeight,
		);
		commands.push(setCanvas(width, height));
	}
	if (keyframes?.tracks.length) {
		commands.push(setKeyframeTracks(clipId, toKeyframeTracks(keyframes)));
	}
	const warning = "The recording is on the timeline, but some of its motion data was not saved.";
	if (deps.dispatchBatch) {
		if ((await deps.dispatchBatch(commands)) === false) warnings.push(warning);
	} else {
		for (const command of commands) {
			if ((await deps.dispatch(command)) === false) {
				warnings.push(warning);
				break;
			}
		}
	}

	return { ok: true, clipId, assetId: upload.id, error: null, warnings };
}

/**
 * Ingest one finished capture.
 *
 * Never throws: every failure is an outcome with `ok: false`, because the
 * caller is a dialog that must stay usable after a bad recording.
 */
export async function ingestRecording(
	result: NativeRecordingResult,
	deps: RecordingIngestDeps = defaultDeps,
): Promise<RecordingIngestOutcome> {
	const warnings = [...result.warnings];
	const fail = (
		error: string,
		assetId: string | null = null,
	): RecordingIngestOutcome => ({
		ok: false,
		clipId: null,
		assetId,
		error,
		warnings,
	});

	if (!result.outputPath) {
		return fail("The capture finished without an output file.");
	}

	let imported: NativeImportResult | null;
	try {
		imported = await deps.importMedia(result.outputPath);
	} catch (error) {
		return fail(`The recording could not be imported: ${messageOf(error)}`);
	}
	if (!imported) {
		return fail("Screen recordings can only be imported in the native app.");
	}
	if (!imported.path) {
		return fail(
			"The recording imported but its stored path is missing.",
			imported.id,
		);
	}

	const { upload, asset } = buildRows(
		imported,
		result,
		(deps.now ?? Date.now)(),
	);
	await deps.dispatch(addMediaAsset(asset));

	const capture = captureMetadataFrom(result, imported);
	const telemetry = toCursorTelemetry(result.cursor);
	const keyframes = result.keyframes;
	// Native keyframes are the authority for a fresh take. The TS suggestion
	// path stays as a compatibility fallback for captures that carry none.
	const regions = keyframes?.tracks.length
		? []
		: freshRecordingZoomRegions(result, capture, telemetry, deps);
	const outcome = await adoptRecording(
		upload,
		capture,
		telemetry,
		deps,
		warnings,
		regions,
		keyframes,
		result.aspectRatio,
	);

	// The bytes now live in project storage, so the temp copy has served its
	// purpose whether or not placement worked.
	try {
		const discarded = await deps.discard(result.sessionId);
		if (discarded === false) {
			warnings.push(
				"The temporary capture folder could not be removed; it will be cleaned up on the next recording.",
			);
		}
	} catch (error) {
		warnings.push(
			`The temporary capture folder was not removed: ${messageOf(error)}`,
		);
	}

	return { ...outcome, warnings };
}
