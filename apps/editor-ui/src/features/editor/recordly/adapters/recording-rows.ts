/**
 * Build the library row and media asset for an ingested recording.
 * The import id is the single identity for both.
 */

import { nativeFileUrl } from "../../bridge/native-asset-url";
import type { NativeImportResult } from "../../bridge/native-media-client";
import type { NativeRecordingResult } from "../../bridge/native-recording-client";
import type { MediaAsset, UploadedFile } from "../../engine/engine-core";

export function buildRows(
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
