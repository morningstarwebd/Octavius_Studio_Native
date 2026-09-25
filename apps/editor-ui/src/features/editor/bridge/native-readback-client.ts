/**
 * bridge/native-readback-client.ts
 *
 * Phase 1 pixel-readback surface: one delivered preview frame, cloned out of
 * the shell's tap for analysis.
 *
 * WHAT THIS IS
 * ------------
 * Injectable client over `octavius_preview_readback` (apps/desktop/src-tauri/
 * src/lib.rs): sequence, timestamp_us, generation, revision, width, height,
 * stride, pixel_format, rgba_base64. The pixels are the newest frame the
 * delivery worker handed to the sink — a READ, never a render — so scopes,
 * AI vision and the eyedropper analyse the exact frame the monitor presents.
 * Consumers record `sequence` alongside their analysis; "scopes frame N ==
 * monitor frame N" is then checkable, not assumed.
 *
 * CONVENTIONS (same as every surface in this directory):
 * - command strings are literals directly inside invoke calls (gate-visible);
 * - off-shell (invoke returns null) the leg resolves null and issues nothing;
 * - `NO_DELIVERED_FRAME` arrives as a rejection (I.3) — preview never
 *   delivered is a product outcome the caller falls back from loudly, never
 *   invented pixels.
 */

import { invokeNative } from "./native-event-bridge";
import type { NativeInvoke } from "./native-media-client";

/** `PreviewReadbackView` wire shape (Rust struct, serde field names verbatim). */
export interface NativePreviewReadback {
	sequence: number;
	timestamp_us: number;
	generation: number;
	revision: number;
	width: number;
	height: number;
	stride: number;
	pixel_format: string;
	rgba_base64: string;
}

/**
 * Read one delivered preview frame out of the shell's tap.
 *
 * Pure with respect to app state — it only issues the command and returns
 * the wire result. Decoding, memoisation and fallback live in
 * `preview-readback/preview-readback.ts`, once, so the five consumers
 * cannot disagree about what a readback frame means.
 */
export interface NativeReadbackClient {
	/** Clone of the newest delivered frame; null off-shell. */
	readPreviewFrame(): Promise<NativePreviewReadback | null>;
	/**
	 * Why the monitor has no pixels. Read-only and cheap; `null` off-shell.
	 *
	 * Added because the "imported video plays silent, monitor stuck on
	 * waiting" chain was invisible from the UI: `transport_play` refuses on an
	 * empty native timeline, the render worker stays parked, and the surface
	 * reported a generic "waiting" — indistinguishable from a hang.
	 */
	readPreviewDiagnostics(): Promise<NativePreviewDiagnostics | null>;
}

/** `PreviewDiagnosticsView` wire shape (camelCase, per the Rust serde rename). */
export interface NativePreviewDiagnostics {
	/** Clips in the NATIVE store — compare with the UI's own count. */
	nativeClipCount: number;
	/** The exact value `transport_play` refuses on when it is zero. */
	nativeDurationMs: number;
	/** Clips whose `src` is a `blob:` — always unresolvable natively. */
	blobSrcClips: string[];
	/** Clips whose `src` native can actually read. */
	nativeSrcClips: number;
	/** Clips with no `src` at all. */
	missingSrcClips: number;
	playing: boolean;
	playheadMs: number;
	previewEnabled: boolean;
}

/**
 * Build the client over an injectable `invoke`.
 *
 * Literals stay directly inside the invoke calls: the bridge-wiring gate
 * scans source text for `invoke("<command>")`.
 */
export function createNativeReadbackClient(
	invoke: NativeInvoke,
): NativeReadbackClient {
	const settle = <T>(pending: Promise<T> | null): Promise<T | null> =>
		pending ?? Promise.resolve(null);

	return {
		readPreviewFrame: () =>
			settle(invoke<NativePreviewReadback>("octavius_preview_readback")),
		readPreviewDiagnostics: () =>
			settle(invoke<NativePreviewDiagnostics>("octavius_preview_diagnostics")),
	};
}

/** The client bound to the real IPC entry point. */
export const nativeReadbackClient: NativeReadbackClient =
	createNativeReadbackClient(invokeNative);
