/**
 * source-monitor-actions.ts — Source Monitor IPC surface + wire DTOs.
 *
 * Mirrors the Rust `octavius_source_*` commands (commands/source_monitor.rs,
 * commands/source_stream.rs). Uses the same `__TAURI_INTERNALS__.invoke`
 * bridge as the preview canvas; in a browser shell every call rejects
 * with a clear desktop-only error instead of failing silently.
 */

export interface SourceStreamInfoDto {
	index: number;
	kind: string;
	codec: string;
	channels?: number | null;
	sampleRate?: number | null;
	width?: number | null;
	height?: number | null;
	default?: boolean | null;
}

export interface SourceOpenResultDto {
	sessionId: string | null;
	assetId: string;
	availability: "online" | "offline" | "audio-only";
	durationMs: number;
	fps: number;
	width: number;
	height: number;
	generation: number;
	audioAvailable: boolean;
	streams: SourceStreamInfoDto[];
	positionMs: number;
	error: string | null;
}

export interface SourceClockSnapshotDto {
	sessionId: string;
	positionMs: number;
	rate: number;
	playing: boolean;
	durationMs: number;
}

type Internals = {
	invoke: <T>(cmd: string, payload?: unknown) => Promise<T>;
};

import { engineStore, type MarkerColor, type SourceMarker, type SourceReview } from "../../engine/engine-core";
import { dispatchEditorCommand } from "../../bridge/dispatch-facade";
import {
	addSourceMarker,
	updateMediaAssetSourceReview,
} from "../../engine/commands";

/**
 * Phase 2 checkpoint (plan §2.11): discrete-action-only persisted write
 * of one asset's sourceReview, dispatched non-undoable on the TS leg
 * (Rust leg: is_undoable exclusion in octavius-core).
 */
export function checkpointSourceReview(
	assetId: string,
	patch: Partial<SourceReview>,
	countReview = false,
): void {
	const asset = (engineStore.getState().mediaAssets ?? []).find((a) => a.id === assetId);
	if (!asset) return;
	const next: SourceReview = {
		...(asset.sourceReview ?? {}),
		...patch,
		lastOpenedAtMs: Date.now(),
	};
	if (countReview) {
		next.reviewCount = (asset.sourceReview?.reviewCount ?? 0) + 1;
	}
	// Persisted review metadata must reach the native store, not just the local
	// projection: route through the ONE dispatch boundary with `skipHistory`
	// (Rust owns the non-undoable exclusion for this command).
	void dispatchEditorCommand(updateMediaAssetSourceReview(assetId, next), {
		skipHistory: true,
	});
}

const MARKER_COLORS: MarkerColor[] = [
	"color1", "color2", "color3", "color4", "color5",
	"color6", "color7", "color8", "color9", "color10",
];

export function buildSourceMarker(
	assetId: string,
	positionMs: number,
	existingCount: number,
): SourceMarker {
	return {
		id: crypto.randomUUID(),
		assetId,
		positionMs,
		name: `Marker ${existingCount + 1}`,
		color: MARKER_COLORS[existingCount % MARKER_COLORS.length],
		createdAtMs: Date.now(),
	};
}

export function dispatchAddSourceMarker(marker: SourceMarker): void {
	void dispatchEditorCommand(addSourceMarker(marker), { skipHistory: true });
}

export function invokeSourceMonitor<T>(cmd: string, payload?: unknown): Promise<T> {
	const internals = (
		window as unknown as { __TAURI_INTERNALS__?: Internals }
	).__TAURI_INTERNALS__;
	if (!internals) {
		return Promise.reject(new Error("Source Monitor needs the desktop shell"));
	}
	return internals.invoke<T>(cmd, payload);
}
