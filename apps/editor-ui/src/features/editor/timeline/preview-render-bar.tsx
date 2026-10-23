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

import { useCallback, useEffect, useRef, useState } from "react";
import { useEngineSelector } from "../engine/engine-provider";
import { usePreviewRenderStatus, PREVIEW_RENDER_IN_TO_OUT_EVENT } from "../hooks/use-preview-render-status";
import type {
	NativePreviewRenderSegmentState,
	NativePreviewRenderTier,
} from "../bridge/native-preview-render-client";

const BAR_HEIGHT = 6;
const ROW_HEIGHT = 16;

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

const TIER_LABELS: Array<{ value: NativePreviewRenderTier; label: string }> = [
	{ value: "full", label: "Full profile" },
	{ value: "half", label: "Half profile" },
	{ value: "quarter", label: "Quarter profile" },
];

const PreviewRenderBar = ({
	scrollLeft = 0,
	scrollContainerRef,
	pixelsPerMs,
	fps,
}: PreviewRenderBarProps) => {
	const { status, lastError, setEnabled, requestInToOut, cancelAll, clear } =
		usePreviewRenderStatus();
	const canvasRef = useRef<HTMLCanvasElement | null>(null);
	const containerRef = useRef<HTMLDivElement | null>(null);
	const [panelOpen, setPanelOpen] = useState(false);
	const [tier, setTier] = useState<NativePreviewRenderTier>("full");
	const drewScrollLeftRef = useRef<number>(scrollLeft);
	const rafIdRef = useRef<number | null>(null);
	const dprRef = useRef<number>(1);
	const lastWRef = useRef<number>(0);

	const markIn = useEngineSelector((s) => s.ui?.markIn ?? null);
	const markOut = useEngineSelector((s) => s.ui?.markOut ?? null);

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

			const y = (ROW_HEIGHT - BAR_HEIGHT) / 2;
			for (const seg of status.segments) {
				const x0 = frameToPx(seg.startFrame, fps, pixelsPerMs, scrollLeftVal);
				const x1 = frameToPx(seg.endFrameExclusive, fps, pixelsPerMs, scrollLeftVal);
				if (x1 < 0 || x0 > width) continue;
				const clamped0 = Math.max(x0, 0);
				const clamped1 = Math.min(x1, width);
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

	// Menu bar entry point (Sequence ▸ Render Previews In-to-Out) and the
	// panel's own buttons land here — fire the event, open the panel, and let
	// the hook perform the generate (single action surface).
	useEffect(() => {
		const opener = () => setPanelOpen(true);
		window.addEventListener(PREVIEW_RENDER_IN_TO_OUT_EVENT, opener);
		return () =>
			window.removeEventListener(PREVIEW_RENDER_IN_TO_OUT_EVENT, opener);
	}, []);

	const colored = status && status.enabled ? status.segments : [];
	const readyFrames = colored
		.filter((seg) => seg.state === "ready")
		.reduce((acc, seg) => acc + seg.totalFrames, 0);
	const knownFrames = colored.reduce((acc, seg) => acc + seg.totalFrames, 0);
	const activeJobs = colored.filter(
		(seg) => seg.state === "rendering" || seg.state === "queued",
	).length;

	const fireRender = () => {
		if (markIn != null && markOut != null && markIn !== markOut) {
			const fromMs = Math.min(markIn, markOut);
			const toMs = Math.max(markIn, markOut);
			// Window events keep the bar/panel decoupled from menu + shortcut.
			window.dispatchEvent(
				new CustomEvent(PREVIEW_RENDER_IN_TO_OUT_EVENT, {
					detail: { fromMs, toMs, tier },
				}),
			);
			return;
		}
		// No marks ⇒ full-sequence render (backend default), current tier.
		window.dispatchEvent(
			new CustomEvent(PREVIEW_RENDER_IN_TO_OUT_EVENT, { detail: { tier } }),
		);
	};

	return (
		<div className="relative shrink-0 border-b border-[rgba(255,255,255,0.05)] bg-[#0E0E12]" style={{ height: ROW_HEIGHT, minWidth: 0, overflow: "visible" }}>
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
			<button
				onClick={() => setPanelOpen((prev) => !prev)}
				className="absolute right-1 top-0 z-40 h-4 px-2 rounded text-[10px] leading-none text-white/80 hover:text-white bg-white/5 hover:bg-white/10 border border-white/10 transition-colors flex items-center gap-1"
				title="Preview render controls (enable, quality, Render In-to-Out)"
			>
				<span className="w-1.5 h-1.5 rounded-full bg-emerald-500/60" />
				renders
			</button>
			{panelOpen && (
				<div
					className="absolute right-1 top-3 z-50 w-[272px] rounded-md border border-white/10 bg-[#131418] p-3 text-xs text-white shadow-xl shadow-black/40"
					data-testid="preview-render-panel"
				>
					<div className="mb-2 flex items-center justify-between">
						<span className="font-medium text-white/90">Preview Renders</span>
						<button
							onClick={() => setPanelOpen(false)}
							className="text-white/40 hover:text-white"
							title="Close"
						>
							×
						</button>
					</div>

					<label className="mb-2 flex items-center justify-between gap-2">
						<span className="text-white/70">Enable preview cache</span>
						<input
							type="checkbox"
							checked={status?.enabled ?? false}
							onChange={(e) => setEnabled(e.target.checked)}
						/>
					</label>

					<label className="mb-2 flex items-center justify-between gap-2">
						<span className="text-white/70">Quality</span>
						<select
							value={tier}
							onChange={(e) => setTier(e.target.value as NativePreviewRenderTier)}
							className="rounded border border-white/10 bg-[#0E0E12] px-1 py-0.5 text-xs"
						>
							{TIER_LABELS.map((t) => (
								<option key={t.value} value={t.value}>{t.label}</option>
							))}
						</select>
					</label>

					{/* tier is component state that rides the NEXT render call —
					    a select is never a render trigger. */}
					<div className="mb-2 flex gap-1">
						<button
							onClick={fireRender}
							className="flex-1 rounded bg-emerald-600/80 px-2 py-1 text-[11px] text-white hover:bg-emerald-600"
							title={markIn != null && markOut != null ? "Render the mark range" : "Render the full sequence"}
						>
							Render In-to-Out
						</button>
						<button
							onClick={() => void cancelAll()}
							disabled={activeJobs === 0}
							className="rounded border border-white/10 px-2 py-1 text-[11px] text-white/70 hover:bg-white/5 disabled:opacity-30"
						>
							Cancel
						</button>
						<button
							onClick={() => void clear()}
							className="rounded border border-white/10 px-2 py-1 text-[11px] text-white/70 hover:bg-white/5 disabled:opacity-30"
						>
							Clear
						</button>
					</div>

					<div className="text-[10px] text-white/40">
						{readyFrames}/{knownFrames} frames ready
						{activeJobs > 0 ? ` · ${activeJobs} chunks active` : ""}
						{status?.width ? ` · ${status.width}×${status.height}` : ""}
					</div>
					{lastError && (
						<div className="mt-1 text-[10px] text-red-400">{lastError}</div>
					)}
				</div>
			)}
		</div>
	);
};

export default PreviewRenderBar;
