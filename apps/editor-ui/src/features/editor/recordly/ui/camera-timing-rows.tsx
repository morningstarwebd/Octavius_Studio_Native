"use client";

/**
 * Camera timing controls: how the regions authored above are stitched together.
 */

import React from "react";
import {
	applyCursorMotionPresetCommand,
	updateCameraCommand,
} from "../commands";
import { CURSOR_MOTION_PRESETS, type CursorMotionPresetId } from "../presets";
import type { RecordlyClipData, ZoomTransitionEasing } from "../types";
import {
	ActionButton,
	AdvancedGate,
	OptionRow,
	SliderRow,
	ToggleRow,
} from "./controls";
import type { RecordlyClipBridge } from "./use-recordly-clip";

const EASING_OPTIONS: Array<{ value: ZoomTransitionEasing; label: string }> = [
	{ value: "recordly", label: "Default" },
	{ value: "glide", label: "Glide" },
	{ value: "smooth", label: "Smooth" },
	{ value: "snappy", label: "Snappy" },
	{ value: "linear", label: "Linear" },
];

const PRESET_IDS = Object.keys(
	CURSOR_MOTION_PRESETS,
) as Array<CursorMotionPresetId>;

export const CameraTimingRows: React.FC<{
	bridge: RecordlyClipBridge;
	data: RecordlyClipData;
	clipId: string;
}> = ({ bridge, data, clipId }) => (
	<>
		<ToggleRow
			label="Chain zooms"
			value={data.camera.connectZooms}
			onChange={(next) =>
				bridge.dispatch(
					updateCameraCommand(clipId, data, { connectZooms: next }),
				)
			}
		/>
		<ToggleRow
			label="Follow cursor"
			value={data.camera.cursorFollow}
			onChange={(next) =>
				bridge.dispatch(
					updateCameraCommand(clipId, data, { cursorFollow: next }),
				)
			}
		/>
		<ToggleRow
			label="Classic mode"
			value={data.camera.classicMode}
			onChange={(next) =>
				bridge.dispatch(
					updateCameraCommand(clipId, data, { classicMode: next }),
				)
			}
		/>
		<AdvancedGate>
			<OptionRow
				label="Zoom in easing"
				value={data.camera.zoomInEasing}
				options={EASING_OPTIONS}
				onChange={(next) =>
					bridge.dispatch(
						updateCameraCommand(clipId, data, {
							zoomInEasing: next as ZoomTransitionEasing,
						}),
					)
				}
			/>
			<OptionRow
				label="Zoom out easing"
				value={data.camera.zoomOutEasing}
				options={EASING_OPTIONS}
				onChange={(next) =>
					bridge.dispatch(
						updateCameraCommand(clipId, data, {
							zoomOutEasing: next as ZoomTransitionEasing,
						}),
					)
				}
			/>
			<OptionRow
				label="Chained easing"
				value={data.camera.connectedZoomEasing}
				options={EASING_OPTIONS}
				onChange={(next) =>
					bridge.dispatch(
						updateCameraCommand(clipId, data, {
							connectedZoomEasing: next as ZoomTransitionEasing,
						}),
					)
				}
			/>
			<SliderRow
				label="Zoom in duration"
				value={data.camera.zoomInDurationMs}
				min={1}
				max={5000}
				step={10}
				unit="ms"
				onChange={(next) =>
					bridge.coalesce("camera.zoomInDurationMs", () =>
						bridge.dispatch(
							updateCameraCommand(clipId, data, { zoomInDurationMs: next }),
						),
					)
				}
			/>
			<SliderRow
				label="Zoom out duration"
				value={data.camera.zoomOutDurationMs}
				min={1}
				max={5000}
				step={10}
				unit="ms"
				onChange={(next) =>
					bridge.coalesce("camera.zoomOutDurationMs", () =>
						bridge.dispatch(
							updateCameraCommand(clipId, data, { zoomOutDurationMs: next }),
						),
					)
				}
			/>
			<SliderRow
				label="Chained gap"
				value={data.camera.connectedZoomGapMs}
				min={0}
				max={5000}
				step={10}
				unit="ms"
				onChange={(next) =>
					bridge.coalesce("camera.connectedZoomGapMs", () =>
						bridge.dispatch(
							updateCameraCommand(clipId, data, { connectedZoomGapMs: next }),
						),
					)
				}
			/>
			<SliderRow
				label="Smoothness"
				value={data.camera.zoomSmoothness}
				min={0}
				max={1}
				step={0.01}
				onChange={(next) =>
					bridge.coalesce("camera.zoomSmoothness", () =>
						bridge.dispatch(
							updateCameraCommand(clipId, data, { zoomSmoothness: next }),
						),
					)
				}
			/>
			<SliderRow
				label="Motion blur"
				value={data.camera.zoomMotionBlur}
				min={0}
				max={1}
				step={0.01}
				onChange={(next) =>
					bridge.coalesce("camera.zoomMotionBlur", () =>
						bridge.dispatch(
							updateCameraCommand(clipId, data, { zoomMotionBlur: next }),
						),
					)
				}
			/>
		</AdvancedGate>

		<div className="flex flex-wrap gap-1.5 pt-1">
			{PRESET_IDS.map((id) => (
				<ActionButton
					key={id}
					onClick={() =>
						bridge.dispatch(applyCursorMotionPresetCommand(clipId, data, id))
					}
				>
					Motion · {CURSOR_MOTION_PRESETS[id].label}
				</ActionButton>
			))}
		</div>
	</>
);

export default CameraTimingRows;
