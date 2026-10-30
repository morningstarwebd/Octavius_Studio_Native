/**
 * Screen-recording cursor overlay.
 *
 * Draws the replayed cursor and its click effect. All geometry, artwork and
 * metrics come from the recordly module (`getCursorShape`, `polygonToSvgPath`,
 * `clickEffectMetrics`); this file only positions them in stage pixels and
 * paints SVG. It never reimplements the cursor math.
 */

import { memo } from "react";
import {
	clickEffectMetrics,
	getCursorShape,
	polygonToSvgPath,
	type CameraGeometry,
	type RecordlyCursorFrame,
} from "../../recordly";

interface CursorOverlayProps {
	cursor: RecordlyCursorFrame;
	geometry: CameraGeometry;
	style: string;
}

function ClickEffect({
	cursor,
	size,
}: {
	cursor: RecordlyCursorFrame;
	size: number;
}) {
	const effect = cursor.clickEffect;
	if (!effect || effect.kind === "none") return null;
	const metrics = clickEffectMetrics(
		effect.kind,
		size,
		effect.progress,
		effect.scale,
		effect.opacity,
	);
	const half = size;
	const common = { fill: "none", stroke: effect.color, strokeLinejoin: "round" as const };

	if (metrics.kind === "ripple") {
		return (
			<circle
				cx={half}
				cy={half}
				r={metrics.rippleRadius}
				{...common}
				strokeWidth={metrics.rippleStrokeWidth}
				opacity={metrics.rippleAlpha}
			/>
		);
	}
	if (metrics.kind === "spotlight") {
		return (
			<g>
				<circle
					cx={half}
					cy={half}
					r={metrics.outerRadius}
					fill={effect.color}
					opacity={metrics.alpha * 0.35}
				/>
				<circle
					cx={half}
					cy={half}
					r={metrics.innerRadius}
					{...common}
					strokeWidth={metrics.strokeWidth}
					opacity={metrics.alpha}
				/>
			</g>
		);
	}
	// echo: expanding ring with a solid centre dot.
	return (
		<g>
			<circle
				cx={half}
				cy={half}
				r={metrics.outerRadius}
				{...common}
				strokeWidth={metrics.strokeWidth}
				opacity={metrics.alpha}
			/>
			<circle cx={half} cy={half} r={metrics.dotRadius} fill={effect.color} opacity={metrics.alpha} />
		</g>
	);
}

export const ScreenRecordingCursorOverlay = memo(function ScreenRecordingCursorOverlay({
	cursor,
	geometry,
	style,
}: CursorOverlayProps) {
	const shape = getCursorShape(style, cursor.cursorType);
	const size = Math.max(1, cursor.scale);
	const px = geometry.maskX + cursor.cx * geometry.maskWidth;
	const py = geometry.maskY + cursor.cy * geometry.maskHeight;
	// Anchor the cursor box so its hotspot lands on the sampled point.
	const translateX = px - shape.hotspot.x * size;
	const translateY = py - shape.hotspot.y * size;
	// The SVG box is square (0..100) and centres the effect on (size/2, size/2).
	const boxSize = size * 2;

	return (
		<div
			style={{
				position: "absolute",
				left: 0,
				top: 0,
				width: boxSize,
				height: boxSize,
				transform: `translate(${translateX - size / 2}px, ${translateY - size / 2}px) rotate(${cursor.rotation}rad)`,
				pointerEvents: "none",
				willChange: "transform",
			}}
		>
			<svg
				width={boxSize}
				height={boxSize}
				viewBox={`0 0 ${boxSize} ${boxSize}`}
				style={{ overflow: "visible", display: "block" }}
			>
				<g transform={`translate(${size / 2}, ${size / 2}) scale(${size / 100})`}>
					<ClickEffect cursor={cursor} size={100} />
					{shape.circles.map((circle, index) => (
						<circle
							key={`c${index}`}
							cx={circle.cx}
							cy={circle.cy}
							r={circle.r}
							fill={shape.fill}
							stroke={shape.stroke}
							strokeWidth={shape.strokeWidth}
							vectorEffect="non-scaling-stroke"
						/>
					))}
					{shape.polygons.map((polygon, index) => (
						<path
							key={`p${index}`}
							d={polygonToSvgPath(polygon)}
							fill={shape.fill}
							stroke={shape.stroke}
							strokeWidth={shape.strokeWidth}
							strokeLinejoin="round"
							vectorEffect="non-scaling-stroke"
						/>
					))}
				</g>
			</svg>
		</div>
	);
});
