/**
 * bridge/native-ingest.ts
 *
 * Phase 0 default ingest: stream webview-side bytes into project-owned
 * native storage through the `octavius_ingest_blob_*` session.
 *
 * WHY A SESSION
 * -------------
 * A whole video as one IPC payload would balloon the JSON bridge, so the
 * file is sliced into 1 MiB base64 chunks. The shell stages them in a temp
 * file and only on finish moves them into the project's asset directory,
 * probes them, and registers the library row — one transaction, so a dropped
 * connection can never leave a truncated asset behind.
 *
 * FAILURE POLICY (Lock 7): any failure aborts the session (staged bytes are
 * deleted shell-side) and throws. Callers decide whether that is fatal; this
 * module never invents a row.
 */

import {
	type NativeImportResult,
	type NativeMediaClient,
	nativeMediaClient,
} from "./native-media-client";

/** IPC-friendly chunk size: ~1.3 MB of base64 per call. */
export const NATIVE_INGEST_CHUNK_BYTES = 1024 * 1024;

function arrayBufferToBase64(buffer: ArrayBuffer): string {
	const bytes = new Uint8Array(buffer);
	let binary = "";
	const STEP = 0x8000;
	for (let i = 0; i < bytes.length; i += STEP) {
		binary += String.fromCharCode(...bytes.subarray(i, i + STEP));
	}
	return btoa(binary);
}

/**
 * Stream `source` into native project storage and return the import row.
 * `fileName` supplies the extension hint; the stored name is
 * content-addressed, so the original name never reaches disk.
 */
export async function streamFileToNativeStorage(
	source: Blob,
	fileName: string,
	onProgress?: (fraction: number) => void,
	client: NativeMediaClient = nativeMediaClient,
): Promise<NativeImportResult> {
	const uploadId = await client.ingestBlobStart(fileName);
	if (!uploadId) {
		throw new Error(
			"Native blob ingest is unavailable outside the desktop app.",
		);
	}
	try {
		const size = source.size;
		let sent = 0;
		for (let offset = 0; offset < size; offset += NATIVE_INGEST_CHUNK_BYTES) {
			const chunk = await source
				.slice(offset, offset + NATIVE_INGEST_CHUNK_BYTES)
				.arrayBuffer();
			await client.ingestBlobChunk(uploadId, arrayBufferToBase64(chunk));
			sent += chunk.byteLength;
			onProgress?.(size > 0 ? sent / size : 1);
		}
		const imported = await client.ingestBlobFinish(uploadId);
		if (!imported) {
			throw new Error("Native blob ingest finished without an import row.");
		}
		return imported;
	} catch (error) {
		await client.ingestBlobAbort(uploadId).catch(() => null);
		throw error;
	}
}
