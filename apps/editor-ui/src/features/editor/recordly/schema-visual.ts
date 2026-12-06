/**
 * Camera, cursor and appearance branches of the `clip.details.recordly`
 * schema, split out of `schema.ts`.
 */

import { z } from "zod";
import {
	DEFAULT_APPEARANCE,
	DEFAULT_CAMERA,
	DEFAULT_CROP_REGION,
	DEFAULT_CURSOR,
	DEFAULT_PADDING,
} from "./defaults";
import {
	bounded,
	color,
	cropSchema,
	finite,
	paddingSchema,
	springSchema,
	zoomDepth,
} from "./schema-primitives";

const zoomFocusSchema = z.object({
	cx: bounded(0, 1, 0.5),
	cy: bounded(0, 1, 0.5),
});

export const zoomRegionSchema = z.object({
	id: z.string().min(1).catch("zoom"),
	startMs: finite(0),
	endMs: finite(0),
	depth: zoomDepth,
	focus: zoomFocusSchema.catch({ cx: 0.5, cy: 0.5 }),
	mode: z.enum(["auto", "manual"]).optional(),
});

const cursorTelemetrySchema = z.object({
	timeMs: finite(0),
	cx: bounded(0, 1, 0.5),
	cy: bounded(0, 1, 0.5),
	pressure: finite(0).optional(),
	interactionType: z
		.enum([
			"move",
			"click",
			"double-click",
			"right-click",
			"middle-click",
			"mouseup",
		])
		.optional(),
	cursorType: z
		.enum([
			"arrow",
			"text",
			"pointer",
			"crosshair",
			"open-hand",
			"closed-hand",
			"resize-ew",
			"resize-ns",
			"not-allowed",
		])
		.optional(),
});

export const cameraSchema = z.object({
	connectZooms: z.boolean().catch(DEFAULT_CAMERA.connectZooms),
	zoomInDurationMs: bounded(1, 10000, DEFAULT_CAMERA.zoomInDurationMs),
	zoomInOverlapMs: bounded(0, 10000, DEFAULT_CAMERA.zoomInOverlapMs),
	zoomOutDurationMs: bounded(1, 10000, DEFAULT_CAMERA.zoomOutDurationMs),
	connectedZoomGapMs: bounded(0, 10000, DEFAULT_CAMERA.connectedZoomGapMs),
	connectedZoomDurationMs: bounded(
		1,
		10000,
		DEFAULT_CAMERA.connectedZoomDurationMs,
	),
	zoomInEasing: z
		.enum(["recordly", "glide", "smooth", "snappy", "linear"])
		.catch("recordly"),
	zoomOutEasing: z
		.enum(["recordly", "glide", "smooth", "snappy", "linear"])
		.catch("recordly"),
	connectedZoomEasing: z
		.enum(["recordly", "glide", "smooth", "snappy", "linear"])
		.catch("glide"),
	zoomSmoothness: bounded(0, 1, DEFAULT_CAMERA.zoomSmoothness),
	zoomMotionBlur: bounded(0, 1, DEFAULT_CAMERA.zoomMotionBlur),
	zoomMotionBlurTuning: z
		.object({
			panVelocityThreshold: bounded(
				0,
				1000,
				DEFAULT_CAMERA.zoomMotionBlurTuning.panVelocityThreshold,
			),
			zoomVelocityThreshold: bounded(
				0,
				1000,
				DEFAULT_CAMERA.zoomMotionBlurTuning.zoomVelocityThreshold,
			),
			maxDirectionalBlurPx: bounded(
				0,
				200,
				DEFAULT_CAMERA.zoomMotionBlurTuning.maxDirectionalBlurPx,
			),
			maxRadialBlurStrength: bounded(
				0,
				2,
				DEFAULT_CAMERA.zoomMotionBlurTuning.maxRadialBlurStrength,
			),
			panResponsePerSecond: bounded(
				0,
				60,
				DEFAULT_CAMERA.zoomMotionBlurTuning.panResponsePerSecond,
			),
			zoomResponsePerSecond: bounded(
				0,
				60,
				DEFAULT_CAMERA.zoomMotionBlurTuning.zoomResponsePerSecond,
			),
			zoomSafeZoneRadiusPx: bounded(
				0,
				200,
				DEFAULT_CAMERA.zoomMotionBlurTuning.zoomSafeZoneRadiusPx,
			),
		})
		.catch(DEFAULT_CAMERA.zoomMotionBlurTuning),
	classicMode: z.boolean().catch(false),
	cursorFollow: z.boolean().catch(true),
	keyframesDriven: z.boolean().catch(false),
	spring: springSchema.catch(DEFAULT_CAMERA.spring),
	regions: z.array(zoomRegionSchema).catch([]),
});

export const cursorSchema = z.object({
	enabled: z.boolean().catch(true),
	loop: z.boolean().catch(false),
	style: z.string().catch("tahoe"),
	size: bounded(0.25, 20, DEFAULT_CURSOR.size),
	smoothing: bounded(0, 2, DEFAULT_CURSOR.smoothing),
	motionBlur: bounded(0, 1, DEFAULT_CURSOR.motionBlur),
	clickBounce: bounded(0, 10, DEFAULT_CURSOR.clickBounce),
	clickBounceDuration: bounded(60, 500, DEFAULT_CURSOR.clickBounceDuration),
	clickEffect: z.enum(["none", "spotlight", "ripple", "echo"]).catch("none"),
	clickEffectColor: color,
	clickEffectScale: bounded(0.1, 5, 1),
	clickEffectOpacity: bounded(0, 1, 1),
	clickEffectDurationMs: bounded(120, 1200, 600),
	sway: bounded(0, 2, DEFAULT_CURSOR.sway),
	spring: springSchema.catch(DEFAULT_CURSOR.spring),
	customAssetRef: z.string().nullable().optional().catch(undefined),
	telemetry: z.array(cursorTelemetrySchema).catch([]),
});

export const appearanceSchema = z.object({
	wallpaper: z.string().catch(DEFAULT_APPEARANCE.wallpaper),
	shadowIntensity: bounded(0, 1, DEFAULT_APPEARANCE.shadowIntensity),
	backgroundBlur: bounded(0, 100, 0),
	borderRadius: bounded(0, 100, DEFAULT_APPEARANCE.borderRadius),
	padding: paddingSchema.catch(DEFAULT_PADDING),
	cropRegion: cropSchema.catch(DEFAULT_CROP_REGION),
	aspectRatio: z
		.string()
		.regex(/^(native|16:9|9:16|1:1|4:3|4:5|16:10|10:16|\d+:\d+)$/)
		.catch("native"),
	removeBackground: z.boolean().catch(false),
});
