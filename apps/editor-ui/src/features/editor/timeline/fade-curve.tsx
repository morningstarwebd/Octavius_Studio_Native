"use client";

/**
 * fade-curve.tsx — SVG visualization of fade in/out curves
 *
 * Shows a small graph of the fade shape so users instantly
 * understand what the fade will sound like. The shape itself is shared with
 * the waveform overlay so both render the same curve.
 */
import {
	fadeInShape,
	fadeOutShape,
	fadeShapeFillPath,
	fadeShapePath,
} from "@/lib/animation/fade-shape";

interface FadeCurveProps {
	fadeInMs: number;
	fadeOutMs: number;
	maxMs?: number;
}

export default function FadeCurve({
	fadeInMs,
	fadeOutMs,
	maxMs = 500,
}: FadeCurveProps) {
	const w = 80;
	const h = 28;
	const pad = 2;

	const hasFadeIn = fadeInMs > 0;
	const hasFadeOut = fadeOutMs > 0;

	const fadeIn = hasFadeIn
		? fadeInShape(
				pad,
				h - pad,
				pad + (Math.min(fadeInMs, maxMs) / maxMs) * (w / 2 - pad * 2),
				pad,
			)
		: null;
	const fadeOut = hasFadeOut
		? fadeOutShape(
				w - pad - (Math.min(fadeOutMs, maxMs) / maxMs) * (w / 2 - pad * 2),
				pad,
				w - pad,
				h - pad,
			)
		: null;

	const fadeInPath = fadeIn ? fadeShapePath(fadeIn) : "";
	const fadeOutPath = fadeOut ? fadeShapePath(fadeOut) : "";
	const fadeInFill = fadeIn ? fadeShapeFillPath(fadeIn, h - pad) : "";
	const fadeOutFill = fadeOut ? fadeShapeFillPath(fadeOut, h - pad) : "";

	return (
		<svg width={w} height={h} viewBox={`0 0 ${w} ${h}`} className="shrink-0">
			{/* Fade-in */}
			{fadeInFill && <path d={fadeInFill} fill="rgba(197, 174, 255, 0.15)" />}
			{fadeInPath && (
				<path
					d={fadeInPath}
					fill="none"
					stroke="#C4B5FD"
					strokeWidth="1.5"
					strokeLinecap="round"
				/>
			)}

			{/* Fade-out */}
			{fadeOutFill && <path d={fadeOutFill} fill="rgba(197, 174, 255, 0.15)" />}
			{fadeOutPath && (
				<path
					d={fadeOutPath}
					fill="none"
					stroke="#C4B5FD"
					strokeWidth="1.5"
					strokeLinecap="round"
				/>
			)}

			{/* Baseline */}
			<line
				x1={pad}
				y1={h - pad}
				x2={w - pad}
				y2={h - pad}
				stroke="rgba(255,255,255,0.1)"
				strokeWidth="0.5"
			/>
		</svg>
	);
}
