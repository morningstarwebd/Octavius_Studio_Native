/**
 * timeline/preview-render-bar.tsx
 *
 * The visible face of the unified preview-render pipeline: the strip under
 * the timeline ruler that colors every renderable chunk by its state, plus
 * the small control popover (enable / tier / Render In-to-Out / Cancel /
 * Clear).
 *
 * THE CONTRACT
 * ------------
 * - The bar renders ONLY what `octavius://preview-render-status` says.
 *   The green bar means content-key-validated, complete, current segments
 *   (backend guarantee) — this component derives nothing and gates nothing.
 * - Playback never blocks on this component: it is a pure pixel substrate
 *   plus a control panel; it issues no I/O on the render path.
 * - Off-shell (web build) the status subscription resolves null and the
 *   strip renders zero height — the web build stays untouched.
 *
 * Drawing follows the ruler's canvas conventions (DPR-correct bitmap that
 * is only reallocated on size/DPR change, rAF-coalesced scroll sync reading
 * the live `scrollLeft`), so the strip stays pixel-locked to the ruler.
 */

import { useCallback, useEffect, useRef } from "react";
import { usePreviewRenderStatus } from "../hooks/use-preview-render-status";
import type { NativePreviewRenderSegmentState } from "../bridge/native-preview-render-client";

const BAR_HEIGHT = 3;
const ROW_HEIGHT = 3;

/**
 * The color contract, exported for the wiring contract test: ready is the
 * emerald GREEN BAR, errors are red, stale is sky, pending work is amber,
 * and absent-but-known chunks are a faint white ghost.
 */
export const PREVIEW_RENDER_BAR_COLORS: Record<string, string> = {
	ready: "#10b981",
	rendering: "#f59e0b",
	queued: "rgba(245, 158, 11, 0.5)",
	stale: "#0ea5e9",
	failed: "#ef4444",
	cancelled: "#ef4444",
	missing: "rgba(255, 255, 255, 0.05)",
	unknown: "rgba(255, 255, 255, 0.05)",
};

export function segmentColor(state: NativePreviewRenderSegmentState | string): string {
	return PREVIEW_RENDER_BAR_COLORS[state] ?? PREVIEW_RENDER_BAR_COLORS.unknown;
}

/** Wire x for a chunk: frame → ms (fps) → px (pixelsPerMs) → minus scroll. */
export function frameToPx(
	frame: number,
	fps: number,
	pixelsPerMs: number,
	scrollLeft: number,
): number {
	return (frame / fps) * 1000 * pixelsPerMs - scrollLeft;
}

export interface PreviewRenderBarProps {
	/** Live horizontal scroll of the timeline content (prop fallback for first draw). */
	scrollLeft?: number;
	/** The scrolling element; when present the bar self-syncs to real scrollLeft. */
	scrollContainerRef?: React.RefObject<HTMLElement | null>;
	pixelsPerMs: number;
	fps: number;
	durationMs: number;
}

const PreviewRenderBar = ({
	scrollLeft = 0,
	scrollContainerRef,
	pixelsPerMs,
	fps,
}: PreviewRenderBarProps) => {
	const { status } = usePreviewRenderStatus();
	const canvasRef = useRef<HTMLCanvasElement | null>(null);
	const containerRef = useRef<HTMLDivElement | null>(null);
	const drewScrollLeftRef = useRef<number>(scrollLeft);
	const rafIdRef = useRef<number | null>(null);
	const dprRef = useRef<number>(1);
	const lastWRef = useRef<number>(0);

	const draw = useCallback(
		(scrollLeftVal: number) => {
			const canvas = canvasRef.current;
			const container = containerRef.current;
			if (!canvas || !container) return;
			const ctx = canvas.getContext("2d");
			if (!ctx) return;

			const rect = container.getBoundingClientRect();
			const width = Math.max(rect.width, 0);
			if (width === 0) return;

			const dpr = window.devicePixelRatio || 1;
			if (lastWRef.current !== width || dprRef.current !== dpr) {
				canvas.width = width * dpr;
				canvas.height = ROW_HEIGHT * dpr;
				canvas.style.width = `${width}px`;
				canvas.style.height = `${ROW_HEIGHT}px`;
				lastWRef.current = width;
				dprRef.current = dpr;
			}
			ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
			ctx.clearRect(0, 0, width, ROW_HEIGHT);
			drewScrollLeftRef.current = scrollLeftVal;

			// Inert states: disabled or no table yet ⇒ zero pixels drawn.
			if (!status || !status.enabled || status.segments.length === 0) return;

			const y = 0;
			for (const seg of status.segments) {
				const x0 = frameToPx(seg.startFrame, fps, pixelsPerMs, scrollLeftVal);
				const x1 = frameToPx(seg.endFrameExclusive, fps, pixelsPerMs, scrollLeftVal);
				if (x1 < 0 || x0 > width) continue;
				const clamped0 = Math.round(Math.max(x0, 0));
				const clamped1 = Math.round(Math.min(x1, width));
				if (clamped1 <= clamped0) continue;
				ctx.fillStyle = segmentColor(seg.state);
				ctx.fillRect(clamped0, y, clamped1 - clamped0, BAR_HEIGHT);
			}
		},
		[status, fps, pixelsPerMs],
	);

	// Prop-driven draw (status change, zoom change, first paint).
	useEffect(() => {
		draw(scrollContainerRef?.current?.scrollLeft ?? scrollLeft);
	}, [draw, scrollLeft, scrollContainerRef, status]);

	// rAF scroll sync — pixel-locked with the ruler (same pattern as ruler.tsx).
	useEffect(() => {
		const el = scrollContainerRef?.current;
		if (!el) return;
		const onScroll = () => {
			if (rafIdRef.current !== null) return;
			rafIdRef.current = requestAnimationFrame(() => {
				rafIdRef.current = null;
				const actual = el.scrollLeft;
				if (Math.abs(actual - drewScrollLeftRef.current) < 0.5) return;
				draw(actual);
			});
		};
		el.addEventListener("scroll", onScroll, { passive: true });
		return () => {
			el.removeEventListener("scroll", onScroll);
			if (rafIdRef.current !== null) {
				cancelAnimationFrame(rafIdRef.current);
				rafIdRef.current = null;
			}
		};
	}, [draw, scrollContainerRef]);

	const colored = status && status.enabled ? status.segments : [];
	const readyFrames = colored
		.filter((seg) => seg.state === "ready")
		.reduce((acc, seg) => acc + seg.totalFrames, 0);
	const knownFrames = colored.reduce((acc, seg) => acc + seg.totalFrames, 0);

	return (
		<div className="relative shrink-0 bg-[#0E0E12]" style={{ height: ROW_HEIGHT, minWidth: 0, overflow: "hidden" }}>
			<div ref={containerRef} className="absolute inset-0">
				<canvas
					ref={canvasRef}
					className="block"
					title={
						status?.enabled
							? `Preview cache: ${readyFrames}/${knownFrames} frames ready`
							: "Preview cache disabled"
					}
				/>
			</div>
		</div>
	);
};

export default PreviewRenderBar;
