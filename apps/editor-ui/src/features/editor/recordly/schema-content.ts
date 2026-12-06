/**
 * Annotation, caption, webcam and region branches of the
 * `clip.details.recordly` schema, split out of `schema.ts`.
 */

import { z } from "zod";
import {
	DEFAULT_AUTO_CAPTION_SETTINGS,
	DEFAULT_CROP_REGION,
	DEFAULT_PLAYBACK_SPEED,
} from "./defaults";
import {
	bounded,
	color,
	cropSchema,
	finite,
} from "./schema-primitives";

export const annotationSchema = z.object({
	id: z.string().min(1).catch("annotation"),
	startMs: finite(0),
	endMs: finite(0),
	type: z.enum(["text", "image", "figure", "blur"]).catch("text"),
	content: z.string().catch(""),
	textContent: z.string().optional(),
	imageContent: z.string().optional(),
	position: z
		.object({ x: finite(50), y: finite(50) })
		.default({ x: 50, y: 50 }),
	size: z
		.object({ width: finite(30), height: finite(20) })
		.default({ width: 30, height: 20 }),
	style: z
		.object({
			color: color,
			backgroundColor: z.string().catch("transparent"),
			fontSize: bounded(1, 500, 32),
			fontFamily: z.string().catch("inherit"),
			fontWeight: z.enum(["normal", "bold"]).catch("bold"),
			fontStyle: z.enum(["normal", "italic"]).catch("normal"),
			textDecoration: z.enum(["none", "underline"]).catch("none"),
			textAlign: z.enum(["left", "center", "right"]).catch("center"),
			borderRadius: bounded(0, 200, 8),
		})
		.catch({
			color: "#FFFFFF",
			backgroundColor: "transparent",
			fontSize: 32,
			fontFamily: "inherit",
			fontWeight: "bold",
			fontStyle: "normal",
			textDecoration: "none",
			textAlign: "center",
			borderRadius: 8,
		}),
	zIndex: finite(1),
	trackIndex: finite(0).optional(),
	figureData: z
		.object({
			arrowDirection: z
				.enum([
					"up",
					"down",
					"left",
					"right",
					"up-right",
					"up-left",
					"down-right",
					"down-left",
				])
				.catch("right"),
			color: color,
			strokeWidth: bounded(1, 50, 4),
		})
		.optional(),
	blurIntensity: bounded(0, 100, 20).optional(),
	blurColor: z.string().optional(),
});

export const captionCueSchema = z.object({
	id: z.string().min(1).catch("cue"),
	startMs: finite(0),
	endMs: finite(0),
	text: z.string().catch(""),
	words: z
		.array(
			z.object({
				text: z.string(),
				startMs: finite(0),
				endMs: finite(0),
				leadingSpace: z.boolean().optional(),
			}),
		)
		.optional(),
});

export const autoCaptionSchema = z.object({
	enabled: z.boolean().catch(false),
	timelineQuickAdd: z.boolean().catch(true),
	language: z.string().catch("auto"),
	fontFamily: z.string().catch(DEFAULT_AUTO_CAPTION_SETTINGS.fontFamily),
	fontSize: bounded(1, 200, DEFAULT_AUTO_CAPTION_SETTINGS.fontSize),
	bottomOffset: bounded(0, 50, DEFAULT_AUTO_CAPTION_SETTINGS.bottomOffset),
	maxWidth: bounded(1, 100, DEFAULT_AUTO_CAPTION_SETTINGS.maxWidth),
	maxRows: bounded(1, 10, DEFAULT_AUTO_CAPTION_SETTINGS.maxRows),
	animationStyle: z.enum(["none", "fade", "rise", "pop"]).catch("fade"),
	boxRadius: bounded(0, 100, DEFAULT_AUTO_CAPTION_SETTINGS.boxRadius),
	textColor: color,
	inactiveTextColor: color,
	backgroundOpacity: bounded(
		0,
		1,
		DEFAULT_AUTO_CAPTION_SETTINGS.backgroundOpacity,
	),
});

export const webcamSchema = z.object({
	visibleRanges: z
		.array(z.object({ startMs: finite(0), endMs: finite(0) }))
		.optional()
		.catch(undefined),
	enabled: z.boolean().catch(false),
	sourcePath: z.string().nullable().catch(null),
	timeOffsetMs: finite(0),
	mirror: z.boolean().catch(true),
	cropRegion: cropSchema.catch(DEFAULT_CROP_REGION),
	corner: z
		.enum(["top-left", "top-right", "bottom-left", "bottom-right"])
		.catch("bottom-right"),
	positionPreset: z
		.enum([
			"top-left",
			"top-right",
			"bottom-left",
			"bottom-right",
			"top-center",
			"center-left",
			"center",
			"center-right",
			"bottom-center",
			"custom",
		])
		.catch("bottom-right"),
	positionX: bounded(0, 1, 1),
	positionY: bounded(0, 1, 1),
	size: bounded(1, 100, 40),
	width: bounded(1, 100, 40),
	height: bounded(1, 100, 40),
	reactToZoom: z.boolean().catch(true),
	roundness: bounded(0, 100, 100),
	cornerRadius: finite(0).optional(),
	shadow: bounded(0, 1, 0.3),
	margin: bounded(0, 500, 24),
});

export const audioRegionSchema = z.object({
	id: z.string().min(1).catch("audio"),
	startMs: finite(0),
	endMs: finite(0),
	audioPath: z.string().catch(""),
	volume: bounded(0, 2, 1),
	normalize: z.boolean().optional(),
	trackIndex: finite(0).optional(),
});

export const speedRegionSchema = z.object({
	id: z.string().min(1).catch("speed"),
	startMs: finite(0),
	endMs: finite(0),
	speed: z
		.union([
			z.literal(0.25),
			z.literal(0.5),
			z.literal(0.75),
			z.literal(1.25),
			z.literal(1.5),
			z.literal(1.75),
			z.literal(2),
		])
		.catch(DEFAULT_PLAYBACK_SPEED),
});

/**
 * Where the pixels came from. Optional: a clip imported from a plain video
 * file has no capture provenance. Losing it would make the render path fall
 * back to the container size, so every field here is repaired in place rather
 * than dropped.
 */
export const captureSchema = z
	.object({
		sourceKind: z
			.enum(["display", "window", "area", "imported"])
			.catch("display"),
		captureWidth: bounded(0, 65535, 0),
		captureHeight: bounded(0, 65535, 0),
		captureFps: bounded(0, 1000, 0).optional(),
		coordinateSpace: z
			.literal("captured-frame-normalized")
			.catch("captured-frame-normalized"),
		captureClockOriginMs: finite(0).optional(),
		pauseIntervals: z
			.array(
				z.object({
					startMs: finite(0),
					endMs: finite(0),
				}),
			)
			.max(10_000)
			.optional()
			.catch(undefined),
		displayId: z.string().optional().catch(undefined),
		windowTitle: z.string().optional().catch(undefined),
	})
	.optional();

export const clipRegionSchema = z.object({
	id: z.string().min(1).catch("clip"),
	startMs: finite(0),
	endMs: finite(0),
	sourceStartMs: finite(0).optional(),
	sourceMinMs: finite(0).optional(),
	sourceMaxMs: finite(0).optional(),
	speed: bounded(0.0625, 8, 1),
	muted: z.boolean().optional(),
	showSourceAudio: z.boolean().optional(),
});
