/**
 * bridge/native-media-client.ts
 *
 * Native media-ingest surface (plan V2 Phase 7).
 *
 * WHAT THIS IS
 * ------------
 * Injectable client over the EXISTING media endpoints (`octavius_pick_media`,
 * `octavius_probe_media`, `octavius_import_media`, `octavius_get_media`,
 * `octavius_extract_thumbnail` in apps/desktop/src-tauri/src/lib.rs):
 * ffprobe probing, SHA-256 hashing, transactional ADD_MEDIA_ASSET, and
 * ffmpeg thumbnails — all stateless except import (which owns one undo entry
 * natively).
 *
 * SCOPE NOTE (M1, still OPEN): the blob→native upload-pipeline cutover is a
 * pending product decision, so this module wires NO pipeline rerouting. These
 * legs are API-complete, contract-tested, and allowlisted; the pipeline
 * switch waits for M1. Probe failures arrive as DATA (ProbeResult.error), so
 * callers treat corrupt files as product outcomes, never IPC faults.
 *
 * CONVENTIONS (same as every surface in this directory):
 * - command strings are literals directly inside invoke calls (gate-visible);
 * - off-shell (invoke returns null) every leg resolves null and issues nothing;
 * - rejections propagate (I.3) — reporting is the caller's job.
 */

import { invokeNative } from "./native-event-bridge";

/** The injectable IPC entry point, so the client is testable without Tauri. */
export type NativeInvoke = <T>(
	command: string,
	args?: Record<string, unknown>,
) => Promise<T> | null;

/** `ProbeResult` wire shape (Rust struct, serde field names verbatim). */
export interface NativeProbeResult {
	path: string;
	kind: string;
	duration_ms: number | null;
	width: number | null;
	height: number | null;
	fps: number | null;
	sample_rate: number | null;
	channels: number | null;
	hash: string | null;
	/** Real on-disk size. Absent in older builds — treat as unknown, never 0. */
	size_bytes?: number;
	/** MIME type derived from the extension. */
	mime?: string;
	error: string | null;
}

/** `ImportResult` wire shape. */
export interface NativeImportResult {
	id: string;
	name: string;
	kind: string;
	duration_ms: number | null;
	width: number | null;
	height: number | null;
	/** Absolute native path — the asset's canonical source identity. */
	path?: string;
	/** Real on-disk size in bytes. */
	size_bytes?: number;
	/** MIME type derived from the extension. */
	mime?: string;
}

/** Media-library row view (`MediaRowView`). */
export type NativeMediaRow = Record<string, unknown>;

/**
 * Routes media-ingest intents to the native engine.
 *
 * Pure with respect to app state — it only issues commands and returns the
 * wire results. Applying results (library merge, timeline insert) is the
 * caller's job, once M1 lands.
 */
export interface NativeMediaClient {
	/** Native open-file dialog; null when cancelled or off-shell. */
	pickMedia(): Promise<string | null>;
	/** Stateless ffprobe + hash; failures arrive as `error` data. */
	probeMedia(path: string): Promise<NativeProbeResult | null>;
	/** Transactional library import (one native undo entry). */
	importMedia(path: string): Promise<NativeImportResult | null>;
	/** List native library rows. */
	getMedia(): Promise<NativeMediaRow[] | null>;
	/** Thumbnail PNG path for an imported asset. */
	extractThumbnail(assetId: string, timeMs: number, outDir: string): Promise<string | null>;
}

/**
 * Build the client over an injectable `invoke`.
 *
 * Literals stay directly inside the invoke calls: the bridge-wiring gate
 * scans source text for `invoke("<command>")`.
 */
export function createNativeMediaClient(invoke: NativeInvoke): NativeMediaClient {
	const settle = <T>(pending: Promise<T> | null): Promise<T | null> =>
		pending ?? Promise.resolve(null);

	return {
		pickMedia: () => settle(invoke<string | null>("octavius_pick_media")),

		// `path: String` needs no renaming (single word).
		probeMedia: (path: string) =>
			settle(invoke<NativeProbeResult>("octavius_probe_media", { path })),

		importMedia: (path: string) =>
			settle(invoke<NativeImportResult>("octavius_import_media", { path })),

		getMedia: () => settle(invoke<NativeMediaRow[]>("octavius_get_media")),

		// `asset_id`/`time_ms`/`out_dir` on Rust; camelCase from JS.
		extractThumbnail: (assetId: string, timeMs: number, outDir: string) =>
			settle(
				invoke<string>("octavius_extract_thumbnail", { assetId, timeMs, outDir }),
			),
	};
}

/** The client bound to the real IPC entry point. */
export const nativeMediaClient: NativeMediaClient =
	createNativeMediaClient(invokeNative);
