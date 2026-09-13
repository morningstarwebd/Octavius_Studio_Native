import { engineStore, seekPlayer, setPlayhead } from "@/features/editor/engine";
/**
 * Frame capture + vision queue.
 *
 * inspect_frame seeks the playhead, waits for the compositor, then rasterizes
 * the live preview (Remotion player container via html-to-image; falls back to
 * the topmost <video> when DOM serialization hits blob-URL CORS limits —
 * the known html-to-image video limitation this repo documents).
 *
 * Captured frames land in the vision queue; the chat harness (use-agent-chat)
 * drains it as user messages with image parts so the model can SEE the frame.
 */
import { create } from "zustand";
import { hasVisionCapability } from "./model-capabilities";

export interface QueuedVisionFrame {
	id: string;
	dataUrl: string;
	mediaType: "image/jpeg";
	timeMs: number;
	question: string;
	source: "composition" | "video-fallback";
	createdAt: number;
}

interface VisionQueueState {
	frames: QueuedVisionFrame[];
	enqueue: (f: QueuedVisionFrame) => void;
	consume: () => QueuedVisionFrame | null;
}

export const useVisionQueue = create<VisionQueueState>((set) => ({
	frames: [],
	enqueue: (f) => set((s) => ({ frames: [...s.frames, f] })),
	consume: (): QueuedVisionFrame | null => {
		const first: QueuedVisionFrame | null =
			useVisionQueue.getState().frames[0] ?? null;
		if (first) set((s) => ({ frames: s.frames.slice(1) }));
		return first;
	},
}));

const MAX_DIMENSION = 768;

async function nextPaint(): Promise<void> {
	await new Promise<void>((r) =>
		requestAnimationFrame(() => requestAnimationFrame(() => r())),
	);
}

function playerContainer(): HTMLElement | null {
	const ref = (engineStore.getState() as any).playerRef as
		| { getContainerNode?: () => HTMLElement | null }
		| null
		| undefined;
	try {
		const node = ref?.getContainerNode?.() ?? null;
		if (node) return node;
	} catch {
		/* player may be unmounted */
	}
	return null;
}

/** Rasterize the composition. Falls back to the biggest <video> in the container. */
async function rasterize(): Promise<{
	dataUrl: string;
	source: "composition" | "video-fallback";
}> {
	const container = playerContainer();
	if (!container)
		throw new Error("Player is not mounted — cannot capture a frame.");

	const rect = container.getBoundingClientRect();
	const pixelRatio = Math.min(1, MAX_DIMENSION / Math.max(1, rect.width || 1));

	try {
		const { toCanvas } = await import("html-to-image");
		const canvas = await toCanvas(container, {
			pixelRatio,
			cacheBust: false,
			skipFonts: false,
			filter: (node: HTMLElement) =>
				!(node instanceof HTMLElement && node.dataset?.aiExclude === "true"),
		} as never);
		const scaled = scaleCanvas(canvas as HTMLCanvasElement);
		return {
			dataUrl: scaled.toDataURL("image/jpeg", 0.8),
			source: "composition",
		};
	} catch {
		// Known html-to-image limitation: blob: <video> serialization fails.
		// Fallback: draw the topmost video element directly.
		const videos = Array.from(
			container.querySelectorAll("video"),
		) as HTMLVideoElement[];
		const video = videos
			.filter((v) => v.readyState >= 2 && v.videoWidth > 0)
			.sort(
				(a, b) => b.videoWidth * b.videoHeight - a.videoWidth * a.videoHeight,
			)[0];
		if (!video)
			throw new Error(
				"Could not rasterize the composition (no video fallback available).",
			);
		const scale = Math.min(1, MAX_DIMENSION / Math.max(video.videoWidth, 1));
		const c = document.createElement("canvas");
		c.width = Math.round(video.videoWidth * scale);
		c.height = Math.round(video.videoHeight * scale);
		const ctx = c.getContext("2d");
		if (!ctx) throw new Error("Could not get 2d context for frame capture.");
		ctx.drawImage(video, 0, 0, c.width, c.height);
		return {
			dataUrl: c.toDataURL("image/jpeg", 0.8),
			source: "video-fallback",
		};
	}
}

function scaleCanvas(canvas: HTMLCanvasElement): HTMLCanvasElement {
	if (canvas.width <= MAX_DIMENSION) return canvas;
	const scale = MAX_DIMENSION / canvas.width;
	const c = document.createElement("canvas");
	c.width = Math.round(canvas.width * scale);
	c.height = Math.round(canvas.height * scale);
	c.getContext("2d")?.drawImage(canvas, 0, 0, c.width, c.height);
	return c;
}

export interface CaptureResult {
	ok: true;
	frameId: string;
	dataUrl: string;
	timeMs: number;
	source: "composition" | "video-fallback";
}

/**
 * Seek to timeMs (defaults to the current playhead), let the compositor settle,
 * rasterize, and enqueue for the model. Returns the capture for the tool result.
 */
export async function captureFrameAt(
	timeMs: number | undefined,
	question: string,
): Promise<CaptureResult> {
	const t = timeMs ?? (engineStore.getState() as any).ui?.playheadTime ?? 0;
	if ((engineStore.getState() as any).ui?.playheadTime !== t) {
		engineStore.dispatch(setPlayhead(t));
		try {
			const fps =
				(engineStore.getState() as any).sequences?.[
					(engineStore.getState() as any).rootSequenceId
				]?.fps ?? 30;
			seekPlayer(Math.round((t / 1000) * fps));
		} catch {
			/* headless */
		}
	}
	// Two paints + settle: cover video seek + Remotion re-render.
	await nextPaint();
	await new Promise((r) => setTimeout(r, 220));
	await nextPaint();

	const { dataUrl, source } = await rasterize();
	const frameId = `frame-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`;
	const frame: QueuedVisionFrame = {
		id: frameId,
		dataUrl,
		mediaType: "image/jpeg",
		timeMs: t,
		question,
		source,
		createdAt: Date.now(),
	};
	useVisionQueue.getState().enqueue(frame);
	return { ok: true, frameId, dataUrl, timeMs: t, source };
}

/** Whether the CURRENT connection model can see images. */
export function currentModelHasVision(
	modelId: string | null | undefined,
): boolean {
	return hasVisionCapability(modelId);
}
