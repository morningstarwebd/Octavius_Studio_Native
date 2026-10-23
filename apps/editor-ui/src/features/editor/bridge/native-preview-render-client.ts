/**
 * bridge/native-preview-render-client.ts
 *
 * Unified timeline preview-render pipeline surface (the native persistent
 * preview-artifact cache).
 *
 * WHAT THIS IS
 * ------------
 * Injectable client over the FIVE cache commands (octavius_preview_render_*
 * in apps/desktop/src-tauri/src/preview_render/commands.rs) and the
 * coalesced status event `octavius://preview-render-status` (~8 Hz steady
 * state, terminal states ≈30 Hz — the backend coalesces, the UI does not
 * have to).
 *
 * THE CONTRACT THE UI MUST NOT BREAK
 * ----------------------------------
 * - The green bar means content-key-validated segments, not "file exists":
 *   the UI renders exactly what the status DTOs say and derives nothing.
 * - The cache is a SECOND frame source; nothing here gates playback.
 * - `preview_render_not_ready` / unknown failures arrive as rejections —
 *   they are surfaced, never swallowed into a fake success (I.3).
 *
 * CONVENTIONS (same as every client in this directory): gate-visible
 * literals directly inside invoke calls; off-shell (invoke → null) every
 * leg resolves null and issues nothing; injectable invoke for tests.
 */

import { invokeNative } from "./native-event-bridge";

/** The injectable IPC entry point, so the client is testable without Tauri. */
export type NativeInvoke = <T>(
	command: string,
	args?: Record<string, unknown>,
) => Promise<T> | null;

/** The coalesced status stream emitted by `status.rs`. */
export const NATIVE_PREVIEW_RENDER_STATUS_EVENT =
	"octavius://preview-render-status";

/** Wire states the UI colors from. Terminal states bypass the throttle. */
export type NativePreviewRenderSegmentState =
	| "ready"
	| "queued"
	| "rendering"
	| "stale"
	| "missing"
	| "failed"
	| "cancelled";

/** `SegmentStatusWire` (Rust `commands.rs`, camelCase serde — verbatim). */
export interface NativePreviewRenderSegmentStatus {
	startFrame: number;
	endFrameExclusive: number;
	state: NativePreviewRenderSegmentState | (string & {});
	expectedKeyHash: string;
	totalFrames: number;
}

/** `PreviewRenderStatusWire` — one pull of the chunk-status table. */
export interface NativePreviewRenderStatus {
	enabled: boolean;
	snapshotRevision: number;
	profileHash: string;
	width: number;
	height: number;
	segments: NativePreviewRenderSegmentStatus[];
}

/** Render quality tiers (Rust `PreviewQualityTier` labels). */
export type NativePreviewRenderTier = "quarter" | "half" | "full";

/**
 * Route the pipeline intents to the native shell.
 *
 * Pure with respect to app state — color/geometry decisions belong to the
 * bar/panel components, not to this client.
 */
export interface NativePreviewRenderClient {
	/** Toggle the pipeline; OFF also clears the table + skip marker (Rust). */
	setEnabled(enabled: boolean): Promise<null>;
	/**
	 * "Render In-to-Out": enqueue a job over the mark range, or the full
	 * sequence when both marks are absent. Resolves the job id.
	 */
	generate(
		fromMs?: number,
		toMs?: number,
		tier?: NativePreviewRenderTier,
	): Promise<string | null>;
	/** Cancel one job, or every job when `jobId` is undefined. */
	cancel(jobId?: string): Promise<null>;
	/** One pull of the current status table (first paint / tests). */
	status(): Promise<NativePreviewRenderStatus | null>;
	/** Clear the whole cache directory (confirmed in the panel). */
	clear(): Promise<null>;
}

/**
 * Build the client over an injectable `invoke`. Literals stay directly
 * inside the invoke calls: the bridge-wiring gate scans source text for
 * `invoke("<command>")`.
 */
export function createNativePreviewRenderClient(
	invoke: NativeInvoke,
): NativePreviewRenderClient {
	const settle = <T>(pending: Promise<T> | null): Promise<T | null> =>
		pending ?? Promise.resolve(null);

	return {
		setEnabled: (enabled: boolean) =>
			settle(
				invoke<null>("octavius_preview_render_set_enabled", { enabled }),
			),
		generate: (fromMs?: number, toMs?: number, tier?: NativePreviewRenderTier) =>
			settle(
				invoke<string>("octavius_preview_render_generate", {
					fromMs,
					toMs,
					tier,
				}),
			),
		cancel: (jobId?: string) =>
			settle(invoke<null>("octavius_preview_render_cancel", { jobId })),
		status: () =>
			settle(
				invoke<NativePreviewRenderStatus>("octavius_preview_render_status"),
			),
		clear: () => settle(invoke<null>("octavius_preview_render_clear")),
	};
}

/**
 * The default client over the zero-dependency shim. Off-shell, every leg
 * resolves `null` — callers treat that as "this surface does not exist
 * here" (web build untouched).
 */
export function defaultNativePreviewRenderClient(): NativePreviewRenderClient {
	return createNativePreviewRenderClient(invokeNative);
}
