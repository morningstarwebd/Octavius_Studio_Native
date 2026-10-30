"use client";

/**
 * Annotation overlay for the screen-recording preview.
 *
 * Annotation regions are canonical in `details.recordly.annotations`; the
 * timeline carrier clips stay fully transparent so this is the only renderer of
 * annotation visuals — one authority, shared by preview and export.
 *
 * Placement contract: `position`/`size` are percentages of the canvas
 * (top-left anchored) and `style.fontSize` is authored against the
 * `BASE_PREVIEW_WIDTH` reference canvas, so it is scaled with the stage. The
 * overlay sits in stage space and deliberately does **not** ride the camera
 * zoom, because a carrier clip is an ordinary timeline layer, not part of the
 * recording's pixel content.
 */

import React from "react";
import { BASE_PREVIEW_WIDTH } from "../../recordly/defaults";
import type {
	AnnotationRegion,
	AnnotationTextStyle,
	ArrowDirection,
} from "../../recordly/types";

/** Clockwise rotation, in degrees, from the authored "right" reference pose. */
const ARROW_ROTATION: Record<ArrowDirection, number> = {
	right: 0,
	"down-right": 45,
	down: 90,
	"down-left": 135,
	left: 180,
	"up-left": 225,
	up: 270,
	"up-right": 315,
};

export function isAnnotationVisibleAt(
	annotation: AnnotationRegion,
	clipLocalMs: number,
): boolean {
	return clipLocalMs >= annotation.startMs && clipLocalMs <= annotation.endMs;
}

function textStyle(
	style: AnnotationTextStyle,
	fontScale: number,
): React.CSSProperties {
	return {
		color: style.color,
		backgroundColor: style.backgroundColor,
		fontSize: style.fontSize * fontScale,
		fontFamily: style.fontFamily,
		fontWeight: style.fontWeight,
		fontStyle: style.fontStyle,
		textDecoration: style.textDecoration,
		textAlign: style.textAlign,
		borderRadius: style.borderRadius * fontScale,
	};
}

const ArrowFigure: React.FC<{
	direction: ArrowDirection;
	color: string;
	strokeWidth: number;
}> = ({ direction, color, strokeWidth }) => (
	<svg
		viewBox="0 0 100 100"
		preserveAspectRatio="none"
		className="h-full w-full overflow-visible"
		aria-hidden
	>
		<g transform={`rotate(${ARROW_ROTATION[direction]} 50 50)`}>
			<line
				x1="8"
				y1="50"
				x2="78"
				y2="50"
				stroke={color}
				strokeWidth={strokeWidth}
				strokeLinecap="round"
			/>
			<polygon points="70,34 96,50 70,66" fill={color} />
		</g>
	</svg>
);

export interface ScreenRecordingAnnotationOverlayProps {
	annotations: AnnotationRegion[];
	stageWidth: number;
	stageHeight: number;
	clipLocalMs: number;
}

export const ScreenRecordingAnnotationOverlay: React.FC<
	ScreenRecordingAnnotationOverlayProps
> = ({ annotations, stageWidth, stageHeight, clipLocalMs }) => {
	const visible = annotations
		.filter((annotation) => isAnnotationVisibleAt(annotation, clipLocalMs))
		.sort((left, right) => left.zIndex - right.zIndex);
	if (visible.length === 0) return null;

	const fontScale = stageWidth / BASE_PREVIEW_WIDTH;

	return (
		<AbsoluteStageLayer>
			{visible.map((annotation) => {
				const box: React.CSSProperties = {
					position: "absolute",
					left: `${annotation.position.x}%`,
					top: `${annotation.position.y}%`,
					width: `${annotation.size.width}%`,
					height: `${annotation.size.height}%`,
					zIndex: annotation.zIndex,
				};
				if (annotation.type === "figure") {
					return (
						<div key={annotation.id} style={box}>
							<ArrowFigure
								direction={annotation.figureData?.arrowDirection ?? "right"}
								color={annotation.figureData?.color ?? "#2563EB"}
								strokeWidth={annotation.figureData?.strokeWidth ?? 4}
							/>
						</div>
					);
				}
				if (annotation.type === "blur") {
					return (
						<div
							key={annotation.id}
							style={{
								...box,
								backdropFilter: `blur(${annotation.blurIntensity ?? 20}px)`,
								borderRadius: annotation.style.borderRadius * fontScale,
							}}
						/>
					);
				}
				if (annotation.type === "image") {
					return (
						<div key={annotation.id} style={{ ...box, overflow: "hidden" }}>
							{annotation.imageContent ? (
								<img
									src={annotation.imageContent}
									alt=""
									className="h-full w-full object-contain"
									draggable={false}
								/>
							) : null}
						</div>
					);
				}
				return (
					<div
						key={annotation.id}
						style={{
							...box,
							...textStyle(annotation.style, fontScale),
							display: "flex",
							alignItems: "center",
							justifyContent:
								annotation.style.textAlign === "left"
									? "flex-start"
									: annotation.style.textAlign === "right"
										? "flex-end"
										: "center",
							padding: 4 * fontScale,
							lineHeight: 1.25,
							overflowWrap: "break-word",
						}}
					>
						{annotation.textContent ?? annotation.content}
					</div>
				);
			})}
		</AbsoluteStageLayer>
	);
};

/** Full-stage, non-interactive container for the annotation boxes. */
const AbsoluteStageLayer: React.FC<{ children: React.ReactNode }> = ({
	children,
}) => (
	<div
		style={{
			position: "absolute",
			inset: 0,
			pointerEvents: "none",
			overflow: "hidden",
		}}
	>
		{children}
	</div>
);

export default ScreenRecordingAnnotationOverlay;
