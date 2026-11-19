/**
 * player/webgpu-preview-state.ts
 *
 * The frontend's view of the streaming preview pipeline.
 *
 * Rust owns decode/composition/render; this module owns the tiny bit of
 * shared state the surface needs to render its status chrome: whether a
 * WebGPU device is live, whether frames are flowing, and the last failure.
 * It is deliberately dependency-free — no Tauri internals, no engine
 * imports — so both the canvas and the monitor surface can import it.
 */

export type WebGPUPreviewStatus =
	/** No shell / no WebGPU: the canvas cannot exist. */
	| "idle"
	/** Stream attached; no frame decoded yet. */
	| "waiting"
	/** Frames are flowing. */
	| "live"
	/** WebGPU unavailable, or the stream reported a terminal failure. */
	| "failed";

export interface WebGPUPreviewSnapshot {
	status: WebGPUPreviewStatus;
	/** Frames painted since mount. */
	framesPresented: number;
	/** Wall-clock ms of the last presented frame (0 when never). */
	lastFrameAt: number;
	/** Human-readable failure reason, when status is "failed". */
	detail: string | null;
}

/** A monitor that has not presented for this long is not "live". */
import { noteFrozen } from "./playback-diagnostics";

export const PREVIEW_LIVENESS_MS = 1500;

let snapshot: WebGPUPreviewSnapshot = {
	status: "idle",
	framesPresented: 0,
	lastFrameAt: 0,
	detail: null,
};

let livenessTimer: ReturnType<typeof setTimeout> | null = null;

function expireLiveness(): void {
	livenessTimer = null;
	if (snapshot.status !== "live") return;
	const remaining = PREVIEW_LIVENESS_MS - (Date.now() - snapshot.lastFrameAt);
	if (remaining > 0) {
		livenessTimer = setTimeout(expireLiveness, remaining);
		return;
	}
	setWebGPUPreviewStatus("waiting");
	noteFrozen();
}

const listeners = new Set<() => void>();

function emit(): void {
	for (const listener of [...listeners]) {
		try {
			listener();
		} catch {
			/* a broken subscriber must not wedge the painter */
		}
	}
}

export function setWebGPUPreviewStatus(
	status: WebGPUPreviewStatus,
	detail: string | null = null,
): void {
	if (snapshot.status === status && snapshot.detail === detail) return;
	snapshot = { ...snapshot, status, detail };
	emit();
}

export function noteFramePresented(): void {
	const becameLive = snapshot.status !== "live";
	snapshot = {
		status: "live",
		framesPresented: snapshot.framesPresented + 1,
		lastFrameAt: Date.now(),
		detail: null,
	};
	if (becameLive) emit();
	livenessTimer ??= setTimeout(expireLiveness, PREVIEW_LIVENESS_MS);
}

export function getWebGPUPreviewSnapshot(): WebGPUPreviewSnapshot {
	return snapshot;
}

export function subscribeWebGPUPreview(listener: () => void): () => void {
	listeners.add(listener);
	return () => {
		listeners.delete(listener);
	};
}
