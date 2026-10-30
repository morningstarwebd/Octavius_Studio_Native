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
import { nanoid } from "../../engine/engine-core";
import { dispatchEditorCommand } from "../../bridge/dispatch-facade";
import { nativeFileUrl } from "../../bridge/native-asset-url";
import {
	type NativeImportResult,
	nativeMediaClient,
} from "../../bridge/native-media-client";
import {
	type NativeRecordingResult,
	nativeRecordingClient,
} from "../../bridge/native-recording-client";
import { addMediaAsset, addUpload } from "../../engine/commands";
import type {
	EditorCommand,
	MediaAsset,
	UploadedFile,
} from "../../engine/engine-core";
import { buildInteractionZoomSuggestions } from "../auto-zoom";
import {
	SUGGESTED_REGION_LENGTH_MS,
	suggestedZoomRegions,
} from "../auto-zoom-apply";
import { shouldAutoApplyFreshRecordingZoomsForSource } from "../auto-zoom-detection";
import {
	createDefaultRecordlyData,
	initializeRecordlyCommand,
	setZoomRegionsCommand,
} from "../commands";
import { DEFAULT_CURSOR } from "../defaults";
import { readRecordingPreferences } from "../model/recording-preferences";
import type {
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
	const committed = await deps.dispatch(
		zoomRegions.length > 0
			? setZoomRegionsCommand(
					clipId,
					createDefaultRecordlyData({ capture, cursor }),
					[...zoomRegions],
				)
			: initializeRecordlyCommand(clipId, { capture, cursor }),
	);
	if (committed === false) {
		warnings.push(
			"The recording is on the timeline, but its cursor and capture data were not saved.",
		);
	}

	return { ok: true, clipId, assetId: upload.id, error: null, warnings };
}

function buildRows(
	imported: NativeImportResult,
	result: NativeRecordingResult,
	createdAt: number,
): { upload: UploadedFile; asset: MediaAsset } {
	const storedPath = imported.path ?? "";
	const name = imported.source_name || imported.name || "Screen Recording.mp4";
	const durationSec =
		typeof imported.duration_ms === "number"
			? imported.duration_ms / 1000
			: result.durationMs / 1000;
	const width = imported.width ?? result.width;
	const height = imported.height ?? result.height;
	const fps = imported.fps ?? result.fps;

	const upload: UploadedFile = {
		id: imported.id,
		fileName: name,
		filePath: storedPath,
		fileSize: imported.size_bytes ?? 0,
		contentType: imported.mime || "video/mp4",
		type: "video",
		objectUrl: nativeFileUrl(storedPath),
		nativePath: storedPath,
		status: "completed",
		progress: 100,
		createdAt,
		duration: durationSec,
		width,
		height,
		fps,
	};
	const asset: MediaAsset = {
		id: imported.id,
		name,
		kind: "video",
		duration: durationSec,
		width,
		height,
		fps,
		nativePath: storedPath,
	};
	return { upload, asset };
}

function hostPlatform(): string | undefined {
	return typeof navigator === "undefined" ? undefined : navigator.platform;
}

/** The stored preference decides unless the caller injects a different answer. */
function autoZoomEnabled(deps: RecordingIngestDeps): boolean {
	return deps.autoApplyZooms
		? deps.autoApplyZooms()
		: readRecordingPreferences().autoApplyZooms;
}

/**
 * Zooms a fresh take deserves from its own clicks.
 *
 * Empty on every non-answer (preference off, portrait source on a
 * non-Windows host, no clicks, every click already covered) rather than a
 * warning: auto-zoom is an assist, and a quiet miss is not an ingest failure.
 */
function freshRecordingZoomRegions(
	result: NativeRecordingResult,
	capture: CaptureMetadata,
	telemetry: readonly CursorTelemetryPoint[],
	deps: RecordingIngestDeps,
): ZoomRegion[] {
	if (!autoZoomEnabled(deps)) return [];
	const platform = deps.platform ? deps.platform() : hostPlatform();
	if (
		!shouldAutoApplyFreshRecordingZoomsForSource(
			capture.captureWidth,
			capture.captureHeight,
			platform,
		)
	) {
		return [];
	}
	const suggestion = buildInteractionZoomSuggestions({
		cursorTelemetry: [...telemetry],
		totalMs: result.durationMs,
		defaultDurationMs: SUGGESTED_REGION_LENGTH_MS,
	});
	if (suggestion.status !== "ok") return [];
	return suggestedZoomRegions(
		suggestion.suggestions,
		result.durationMs,
		() => `zoom-${nanoid()}`,
	);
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
	const outcome = await adoptRecording(
		upload,
		capture,
		telemetry,
		deps,
		warnings,
		freshRecordingZoomRegions(result, capture, telemetry, deps),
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
