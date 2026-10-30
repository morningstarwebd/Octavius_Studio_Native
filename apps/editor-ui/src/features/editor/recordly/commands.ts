/**
 * Command builders for the screen-recording subsystem.
 *
 * Every edit is expressed as an ordinary Octavius `EditorCommand`, so the
 * dispatcher, undo history and native mirror are exactly the same as for any
 * other clip property. Nothing here owns state or talks to Tauri directly.
 */

import { setCanvas, updateDetails } from "../engine/commands";
import type { EditorCommand } from "../engine/engine-core";
import {
	DEFAULT_APPEARANCE,
	DEFAULT_AUTO_CAPTION_SETTINGS,
	DEFAULT_CAMERA,
	DEFAULT_CURSOR,
	DEFAULT_WEBCAM_OVERLAY,
} from "./defaults";
import {
	type CursorMotionPresetId,
	type RecordlyPresetSnapshot,
	applyCursorMotionPreset,
	applyPresetSnapshot,
} from "./presets";
import { parseRecordlyData, writeRecordlyData } from "./schema";
import type {
	AnnotationRegion,
	AppearanceSettings,
	AudioRegion,
	AutoCaptionSettings,
	CameraSettings,
	CaptionCue,
	CaptureMetadata,
	ClipRegion,
	CursorSettings,
	RecordlyClipData,
	SpeedRegion,
	WebcamOverlaySettings,
	ZoomRegion,
} from "./types";

export function createDefaultRecordlyData(
	patch: Partial<RecordlyClipData> = {},
): RecordlyClipData {
	return parseRecordlyData({
		version: 1,
		enabled: true,
		camera: DEFAULT_CAMERA,
		cursor: DEFAULT_CURSOR,
		appearance: DEFAULT_APPEARANCE,
		annotations: [],
		captions: { cues: [], settings: DEFAULT_AUTO_CAPTION_SETTINGS },
		webcam: DEFAULT_WEBCAM_OVERLAY,
		audioRegions: [],
		speedRegions: [],
		clipRegions: [],
		...patch,
	}).data;
}

function command(clipId: string, data: RecordlyClipData): EditorCommand {
	return updateDetails(clipId, writeRecordlyData(data));
}

export function initializeRecordlyCommand(
	clipId: string,
	patch: Partial<RecordlyClipData> = {},
): EditorCommand {
	return command(clipId, createDefaultRecordlyData(patch));
}

export function setRecordlyEnabledCommand(
	clipId: string,
	data: RecordlyClipData,
	enabled: boolean,
): EditorCommand {
	return command(clipId, { ...data, enabled });
}

export function updateCaptureMetadataCommand(
	clipId: string,
	data: RecordlyClipData,
	capture: CaptureMetadata | undefined,
): EditorCommand {
	return command(clipId, { ...data, capture });
}

export function updateCameraCommand(
	clipId: string,
	data: RecordlyClipData,
	patch: Partial<CameraSettings>,
): EditorCommand {
	return command(clipId, { ...data, camera: { ...data.camera, ...patch } });
}

export function updateCursorCommand(
	clipId: string,
	data: RecordlyClipData,
	patch: Partial<CursorSettings>,
): EditorCommand {
	return command(clipId, { ...data, cursor: { ...data.cursor, ...patch } });
}

export function updateAppearanceCommand(
	clipId: string,
	data: RecordlyClipData,
	patch: Partial<AppearanceSettings>,
): EditorCommand {
	return command(clipId, {
		...data,
		appearance: { ...data.appearance, ...patch },
	});
}

export function updateWebcamCommand(
	clipId: string,
	data: RecordlyClipData,
	patch: Partial<WebcamOverlaySettings>,
): EditorCommand {
	return command(clipId, { ...data, webcam: { ...data.webcam, ...patch } });
}

export function setAnnotationsCommand(
	clipId: string,
	data: RecordlyClipData,
	annotations: AnnotationRegion[],
): EditorCommand {
	return command(clipId, { ...data, annotations });
}

export function addAnnotationCommand(
	clipId: string,
	data: RecordlyClipData,
	annotation: AnnotationRegion,
): EditorCommand {
	return setAnnotationsCommand(clipId, data, [...data.annotations, annotation]);
}

export function updateAnnotationCommand(
	clipId: string,
	data: RecordlyClipData,
	annotationId: string,
	patch: Partial<AnnotationRegion>,
): EditorCommand {
	return setAnnotationsCommand(
		clipId,
		data,
		data.annotations.map((annotation) =>
			annotation.id === annotationId ? { ...annotation, ...patch } : annotation,
		),
	);
}

export function deleteAnnotationCommand(
	clipId: string,
	data: RecordlyClipData,
	annotationId: string,
): EditorCommand {
	return setAnnotationsCommand(
		clipId,
		data,
		data.annotations.filter((annotation) => annotation.id !== annotationId),
	);
}

export function updateCaptionSettingsCommand(
	clipId: string,
	data: RecordlyClipData,
	patch: Partial<AutoCaptionSettings>,
): EditorCommand {
	return command(clipId, {
		...data,
		captions: {
			...data.captions,
			settings: { ...data.captions.settings, ...patch },
		},
	});
}

export function setCaptionCuesCommand(
	clipId: string,
	data: RecordlyClipData,
	cues: CaptionCue[],
): EditorCommand {
	return command(clipId, { ...data, captions: { ...data.captions, cues } });
}

export function setAudioRegionsCommand(
	clipId: string,
	data: RecordlyClipData,
	audioRegions: AudioRegion[],
): EditorCommand {
	return command(clipId, { ...data, audioRegions });
}

export function setSpeedRegionsCommand(
	clipId: string,
	data: RecordlyClipData,
	speedRegions: SpeedRegion[],
): EditorCommand {
	return command(clipId, { ...data, speedRegions });
}

export function setClipRegionsCommand(
	clipId: string,
	data: RecordlyClipData,
	clipRegions: ClipRegion[],
): EditorCommand {
	return command(clipId, { ...data, clipRegions });
}

export function setZoomRegionsCommand(
	clipId: string,
	data: RecordlyClipData,
	regions: ZoomRegion[],
): EditorCommand {
	return updateCameraCommand(clipId, data, { regions });
}

export function addZoomRegionCommand(
	clipId: string,
	data: RecordlyClipData,
	region: ZoomRegion,
): EditorCommand {
	return setZoomRegionsCommand(clipId, data, [...data.camera.regions, region]);
}

export function updateZoomRegionCommand(
	clipId: string,
	data: RecordlyClipData,
	regionId: string,
	patch: Partial<ZoomRegion>,
): EditorCommand {
	return setZoomRegionsCommand(
		clipId,
		data,
		data.camera.regions.map((region) =>
			region.id === regionId ? { ...region, ...patch } : region,
		),
	);
}

export function deleteZoomRegionCommand(
	clipId: string,
	data: RecordlyClipData,
	regionId: string,
): EditorCommand {
	return setZoomRegionsCommand(
		clipId,
		data,
		data.camera.regions.filter((region) => region.id !== regionId),
	);
}

export function applyCursorMotionPresetCommand(
	clipId: string,
	data: RecordlyClipData,
	presetId: CursorMotionPresetId,
): EditorCommand {
	const next = applyCursorMotionPreset(data.camera, data.cursor, presetId);
	return command(clipId, { ...data, camera: next.camera, cursor: next.cursor });
}

export function applyRecordlyPresetCommand(
	clipId: string,
	data: RecordlyClipData,
	snapshot: RecordlyPresetSnapshot,
): EditorCommand {
	return command(clipId, applyPresetSnapshot(data, snapshot));
}

/**
 * Appearance edits that map onto existing Octavius structures. Returns the
 * detail patch (crop) plus an optional canvas command for the aspect preset.
 */
export function appearanceNativeCommands(
	clipId: string,
	data: RecordlyClipData,
	patch: Partial<AppearanceSettings>,
	canvas?: { width: number; height: number },
): EditorCommand[] {
	const commands: EditorCommand[] = [
		updateAppearanceCommand(clipId, data, patch),
	];
	if (patch.cropRegion) {
		commands.push(
			updateDetails(clipId, {
				crop: {
					x: patch.cropRegion.x,
					y: patch.cropRegion.y,
					width: patch.cropRegion.width,
					height: patch.cropRegion.height,
				},
			}),
		);
	}
	if (canvas && canvas.width > 0 && canvas.height > 0) {
		commands.push(setCanvas(canvas.width, canvas.height));
	}
	return commands;
}
