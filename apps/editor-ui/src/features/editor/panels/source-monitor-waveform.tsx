"use client";

import {
	type JSX,
	type PointerEvent as ReactPointerEvent,
	useCallback,
	useEffect,
	useRef,
} from "react";
import { peakAtFraction, type WaveformPeak } from "./source-monitor-model";

export interface SourceWaveformProps {
	peaks: readonly WaveformPeak[] | null;
	loading?: boolean;
	emptyLabel?: string;
	inFraction: number | null;
	outFraction: number | null;
	playheadFraction: number;
	/** Live getter for the media element clock; repaints the playhead each frame. */
	getPlayheadFraction?: () => number;
	onSeekFraction: (fraction: number) => void;
	className?: string;
}

const BACKGROUND = "#0b0d10";
const CENTER_LINE = "rgba(255,255,255,0.30)";
const PEAK_COLOR = "#4fc37a";
const IN_OUT_BAND = "rgba(255,255,255,0.14)";
const PLAYHEAD_COLOR = "#60a5fa";
const LABEL_COLOR = "rgba(148,163,184,0.85)";
const LABEL_FONT = '12px ui-monospace, SFMono-Regular, Menlo, Consolas, monospace';
const LOADING_LABEL = "Generating waveform…";
const EMPTY_LABEL = "(no audio)";

interface VisualState {
	peaks: readonly WaveformPeak[] | null;
	loading: boolean;
	emptyLabel: string;
	inFraction: number | null;
	outFraction: number | null;
	playheadFraction: number;
}

/** Fractions are 0..1; anything non-finite is treated as "not set". */
function normalizedFraction(value: number | null | undefined): number | null {
	if (value === null || value === undefined || !Number.isFinite(value)) return null;
	return Math.min(1, Math.max(0, value));
}

function clampPeak(value: number): number {
	if (!Number.isFinite(value)) return 0;
	return Math.min(1, Math.max(-1, value));
}

function drawCenteredLabel(
	ctx: CanvasRenderingContext2D,
	width: number,
	height: number,
	label: string,
): void {
	ctx.fillStyle = LABEL_COLOR;
	ctx.font = LABEL_FONT;
	ctx.textAlign = "center";
	ctx.textBaseline = "middle";
	ctx.fillText(label, width / 2, height / 2);
}

/**
 * All painting happens in CSS pixel coordinates; the caller has already
 * applied the devicePixelRatio transform to the context.
 */
function paint(
	ctx: CanvasRenderingContext2D,
	width: number,
	height: number,
	visual: VisualState,
): void {
	ctx.fillStyle = BACKGROUND;
	ctx.fillRect(0, 0, width, height);

	if (visual.loading) {
		drawCenteredLabel(ctx, width, height, LOADING_LABEL);
		return;
	}
	if (visual.peaks === null) {
		drawCenteredLabel(ctx, width, height, visual.emptyLabel || EMPTY_LABEL);
		return;
	}

	const middle = height / 2;
	const centerY = Math.round(middle) + 0.5;

	ctx.strokeStyle = CENTER_LINE;
	ctx.lineWidth = 1;
	ctx.beginPath();
	ctx.moveTo(0, centerY);
	ctx.lineTo(width, centerY);
	ctx.stroke();

	const peaks = visual.peaks;
	ctx.strokeStyle = PEAK_COLOR;
	ctx.lineWidth = 1;
	ctx.beginPath();
	for (let x = 0; x < width; x++) {
		const peak = peakAtFraction(peaks, (x + 0.5) / width);
		if (!peak) continue;
		const top = middle - clampPeak(peak.max) * middle;
		const bottom = middle - clampPeak(peak.min) * middle;
		ctx.moveTo(x + 0.5, top);
		ctx.lineTo(x + 0.5, bottom);
	}
	ctx.stroke();

	const inFraction = normalizedFraction(visual.inFraction);
	const outFraction = normalizedFraction(visual.outFraction);
	if (inFraction !== null && outFraction !== null && outFraction > inFraction) {
		ctx.fillStyle = IN_OUT_BAND;
		ctx.fillRect(inFraction * width, 0, (outFraction - inFraction) * width, height);
	}

	const playhead = normalizedFraction(visual.playheadFraction) ?? 0;
	const playheadX = Math.round(playhead * width) + 0.5;
	ctx.strokeStyle = PLAYHEAD_COLOR;
	ctx.lineWidth = 1;
	ctx.beginPath();
	ctx.moveTo(playheadX, 0);
	ctx.lineTo(playheadX, height);
	ctx.stroke();
}

export default function SourceWaveform(props: SourceWaveformProps): JSX.Element {
	const {
		peaks,
		loading = false,
		emptyLabel = EMPTY_LABEL,
		inFraction,
		outFraction,
		playheadFraction,
		getPlayheadFraction,
		onSeekFraction,
		className = "w-full h-full",
	} = props;

	const canvasRef = useRef<HTMLCanvasElement | null>(null);
	const redrawRef = useRef<() => void>(() => {});
	const draggingRef = useRef(false);
	const lastClientXRef = useRef<number | null>(null);
	const onSeekRef = useRef(onSeekFraction);
	onSeekRef.current = onSeekFraction;

	// Keep the latest visual inputs in a ref so resizing never needs to
	// re-subscribe the observer and pointer drags stay allocation-free.
	const visualRef = useRef<VisualState>({
		peaks,
		loading,
		emptyLabel,
		inFraction,
		outFraction,
		playheadFraction,
	});
	visualRef.current = {
		peaks,
		loading,
		emptyLabel,
		inFraction,
		outFraction,
		playheadFraction,
	};

	useEffect(() => {
		const canvas = canvasRef.current;
		if (!canvas) return;
		const ctx = canvas.getContext("2d");
		if (!ctx) return;

		const redraw = () => {
			const cssW = canvas.clientWidth;
			const cssH = canvas.clientHeight;
			if (
				!Number.isFinite(cssW) ||
				!Number.isFinite(cssH) ||
				cssW <= 0 ||
				cssH <= 0
			) return;

			const dpr = Math.max(1, Math.min(2, window.devicePixelRatio || 1));
			const backingW = Math.max(1, Math.round(cssW * dpr));
			const backingH = Math.max(1, Math.round(cssH * dpr));
			if (canvas.width !== backingW) canvas.width = backingW;
			if (canvas.height !== backingH) canvas.height = backingH;

			ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
			ctx.clearRect(0, 0, cssW, cssH);
			paint(ctx, cssW, cssH, visualRef.current);
		};

		redrawRef.current = redraw;
		redraw();

		let observer: ResizeObserver | null = null;
		if (typeof ResizeObserver !== "undefined") {
			observer = new ResizeObserver(redraw);
			observer.observe(canvas);
		} else {
			window.addEventListener("resize", redraw);
		}

		return () => {
			redrawRef.current = () => {};
			if (observer) observer.disconnect();
			else window.removeEventListener("resize", redraw);
		};
	}, []);

	useEffect(() => {
		redrawRef.current();
	}, [peaks, loading, emptyLabel, inFraction, outFraction, playheadFraction]);

	useEffect(() => {
		if (!getPlayheadFraction || !peaks || loading) return;
		let frameRequest = 0;
		const tick = () => {
			const value = getPlayheadFraction();
			visualRef.current.playheadFraction = Number.isFinite(value) ? value : 0;
			redrawRef.current();
			frameRequest = requestAnimationFrame(tick);
		};
		frameRequest = requestAnimationFrame(tick);
		return () => cancelAnimationFrame(frameRequest);
	}, [getPlayheadFraction, peaks, loading]);

	const seekFromClientX = useCallback((clientX: number) => {
		const canvas = canvasRef.current;
		if (!canvas || !Number.isFinite(clientX)) return;
		const rect = canvas.getBoundingClientRect();
		if (!Number.isFinite(rect.width) || rect.width <= 0) return;
		const raw = (clientX - rect.left) / rect.width;
		const fraction = Number.isFinite(raw) ? Math.min(1, Math.max(0, raw)) : 0;
		onSeekRef.current(fraction);
	}, []);

	const handlePointerDown = useCallback(
		(event: ReactPointerEvent<HTMLCanvasElement>) => {
			draggingRef.current = true;
			lastClientXRef.current = event.clientX;
			try {
				event.currentTarget.setPointerCapture(event.pointerId);
			} catch {
				/* pointer capture is best-effort */
			}
			seekFromClientX(event.clientX);
		},
		[seekFromClientX],
	);

	const handlePointerMove = useCallback(
		(event: ReactPointerEvent<HTMLCanvasElement>) => {
			if (!draggingRef.current || event.clientX === lastClientXRef.current) return;
			lastClientXRef.current = event.clientX;
			seekFromClientX(event.clientX);
		},
		[seekFromClientX],
	);

	const handlePointerUp = useCallback(
		(event: ReactPointerEvent<HTMLCanvasElement>) => {
			if (!draggingRef.current) return;
			draggingRef.current = false;
			try {
				event.currentTarget.releasePointerCapture(event.pointerId);
			} catch {
				/* pointer capture is best-effort */
			}
			if (event.clientX !== lastClientXRef.current) {
				lastClientXRef.current = event.clientX;
				seekFromClientX(event.clientX);
			}
		},
		[seekFromClientX],
	);

	return (
		<div
			data-automation-id="source.waveform"
			aria-label="audio waveform"
			data-testid="source-waveform"
			className={className}
		>
			<canvas
				ref={canvasRef}
				className="block w-full h-full"
				style={{ touchAction: "none" }}
				onPointerDown={handlePointerDown}
				onPointerMove={handlePointerMove}
				onPointerUp={handlePointerUp}
				onPointerCancel={handlePointerUp}
			/>
		</div>
	);
}
