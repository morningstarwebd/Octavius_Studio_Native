"use client";

/**
 * Webcam section: the face-cam overlay that rides on top of the recording.
 *
 * The source is chosen from media already imported into the project — the panel
 * never introduces a second media authority.
 */

import React, { useCallback, useMemo, useState } from "react";
import { useEngineSelector } from "../../engine/engine-provider";
import { selectUploads } from "../../engine/selectors";
import { updateWebcamCommand } from "../commands";
import type { WebcamOverlaySettings, WebcamPositionPreset } from "../types";
import {
	getWebcamPositionForPreset,
	isWebcamCropRegionDefault,
	normalizeWebcamCropRegion,
	resolveWebcamCorner,
} from "../webcam";
import { fromDisplayCrop, toDisplayCrop } from "../webcam-crop";
import {
	ActionButton,
	EmptyHint,
	OptionRow,
	Section,
	SliderRow,
	ToggleRow,
} from "./controls";
import { CropDialog } from "./crop-dialog";
import type { RecordlyClipBridge } from "./use-recordly-clip";

/** Radix Select forbids an empty item value, so "custom" is keyed by a sentinel. */
const WEBCAM_POSITION_PRESETS: Array<{ value: string; label: string }> = [
	{ value: "top-left", label: "Top left" },
	{ value: "top-center", label: "Top centre" },
	{ value: "top-right", label: "Top right" },
	{ value: "center-left", label: "Middle left" },
	{ value: "center", label: "Centre" },
	{ value: "center-right", label: "Middle right" },
	{ value: "bottom-left", label: "Bottom left" },
	{ value: "bottom-center", label: "Bottom centre" },
	{ value: "bottom-right", label: "Bottom right" },
	{ value: "custom", label: "Custom" },
];

export const WebcamSection: React.FC<{ bridge: RecordlyClipBridge }> = ({
	bridge,
}) => {
	const data = bridge.data;
	const uploads = useEngineSelector(selectUploads);
	const [cropOpen, setCropOpen] = useState(false);
	const webcamSourcePath = data?.webcam.sourcePath ?? null;

	const videoSources = useMemo(
		() =>
			(uploads ?? [])
				.filter((item) => item.type === "video" && item.status === "completed")
				.map((item) => ({
					value: item.filePath || item.objectUrl,
					label: item.fileName,
				})),
		[uploads],
	);

	/** Dimensions of the chosen source drive the crop dialog's aspect ratio. */
	const webcamSource = useMemo(
		() =>
			(uploads ?? []).find(
				(item) => (item.filePath || item.objectUrl) === webcamSourcePath,
			) ?? null,
		[uploads, webcamSourcePath],
	);

	const patch = useCallback(
		(next: Partial<WebcamOverlaySettings>) => {
			if (!data || !bridge.clipId) return;
			bridge.dispatch(updateWebcamCommand(bridge.clipId, data, next));
		},
		[bridge, data],
	);

	if (!data) return null;
	const webcam = data.webcam;
	const webcamCrop = normalizeWebcamCropRegion(webcam.cropRegion);
	const cropIsDefault = isWebcamCropRegionDefault(webcamCrop);
	const sourceKnown =
		webcam.sourcePath != null &&
		videoSources.some((source) => source.value === webcam.sourcePath);

	const applyPreset = (preset: WebcamPositionPreset) => {
		const position = getWebcamPositionForPreset(preset);
		patch({
			positionPreset: preset,
			positionX: position.x,
			positionY: position.y,
			corner: resolveWebcamCorner(preset, webcam.corner),
		});
	};

	return (
		<Section
			title="Webcam"
			active={webcam.enabled}
			onToggleActive={(next) => patch({ enabled: next })}
		>
			{videoSources.length === 0 ? (
				<EmptyHint>
					Import a video into the project to use it as the webcam source.
				</EmptyHint>
			) : (
				<OptionRow
					label="Source"
					value={
						sourceKnown ? (webcam.sourcePath as string) : videoSources[0].value
					}
					options={videoSources}
					onChange={(next) => patch({ sourcePath: next })}
				/>
			)}
			{webcam.sourcePath ? (
				<ActionButton
					variant="ghost"
					onClick={() => patch({ sourcePath: null })}
				>
					Clear source
				</ActionButton>
			) : null}

			<OptionRow
				label="Position"
				value={webcam.positionPreset}
				options={WEBCAM_POSITION_PRESETS}
				onChange={(next) => applyPreset(next as WebcamPositionPreset)}
			/>
			{webcam.positionPreset === "custom" ? (
				<>
					<SliderRow
						label="Position X"
						value={webcam.positionX}
						min={0}
						max={1}
						step={0.01}
						onChange={(next) =>
							bridge.coalesce("webcam.positionX", () =>
								patch({ positionX: next }),
							)
						}
					/>
					<SliderRow
						label="Position Y"
						value={webcam.positionY}
						min={0}
						max={1}
						step={0.01}
						onChange={(next) =>
							bridge.coalesce("webcam.positionY", () =>
								patch({ positionY: next }),
							)
						}
					/>
				</>
			) : null}
			<SliderRow
				label="Size"
				value={webcam.size}
				min={1}
				max={100}
				step={0.5}
				unit="%"
				onChange={(next) =>
					bridge.coalesce("webcam.size", () => patch({ size: next }))
				}
			/>
			<SliderRow
				label="Roundness"
				value={webcam.roundness}
				min={0}
				max={100}
				step={1}
				unit="%"
				onChange={(next) =>
					bridge.coalesce("webcam.roundness", () => patch({ roundness: next }))
				}
			/>
			<SliderRow
				label="Shadow"
				value={webcam.shadow}
				min={0}
				max={1}
				step={0.01}
				onChange={(next) =>
					bridge.coalesce("webcam.shadow", () => patch({ shadow: next }))
				}
			/>
			<SliderRow
				label="Margin"
				value={webcam.margin}
				min={0}
				max={500}
				step={1}
				unit="px"
				onChange={(next) =>
					bridge.coalesce("webcam.margin", () => patch({ margin: next }))
				}
			/>
			<SliderRow
				label="Time offset"
				value={webcam.timeOffsetMs}
				min={-5000}
				max={5000}
				step={10}
				unit="ms"
				onChange={(next) =>
					bridge.coalesce("webcam.timeOffsetMs", () =>
						patch({ timeOffsetMs: next }),
					)
				}
			/>
			<ToggleRow
				label="Mirror"
				value={webcam.mirror}
				onChange={(next) => patch({ mirror: next })}
			/>
			<ToggleRow
				label="React to zoom"
				value={webcam.reactToZoom}
				onChange={(next) => patch({ reactToZoom: next })}
			/>

			<div className="flex items-center justify-between gap-2">
				<span className="text-[10px] text-muted-foreground">
					{cropIsDefault
						? "Crop: full source"
						: `Crop: ${Math.round(webcamCrop.width * 100)}% × ${Math.round(
								webcamCrop.height * 100,
							)}%`}
				</span>
				<div className="flex gap-1.5">
					<ActionButton
						variant="ghost"
						disabled={!webcam.sourcePath}
						onClick={() => setCropOpen(true)}
					>
						Crop source…
					</ActionButton>
					{cropIsDefault ? null : (
						<ActionButton
							variant="ghost"
							onClick={() =>
								patch({ cropRegion: { x: 0, y: 0, width: 1, height: 1 } })
							}
						>
							Reset crop
						</ActionButton>
					)}
				</div>
			</div>
			{!cropIsDefault && webcam.mirror ? (
				<p className="text-[10px] text-muted-foreground">
					The crop editor shows the source mirrored, matching the overlay.
				</p>
			) : null}

			<CropDialog
				open={cropOpen}
				crop={toDisplayCrop(webcamCrop, webcam.mirror)}
				aspectWidth={webcamSource?.width ?? 16}
				aspectHeight={webcamSource?.height ?? 9}
				title="Crop webcam"
				ariaLabel="Crop webcam"
				background={
					webcam.sourcePath ? (
						<video
							src={webcam.sourcePath}
							muted
							playsInline
							disablePictureInPicture
							preload="auto"
							style={{
								width: "100%",
								height: "100%",
								objectFit: "fill",
								transform: webcam.mirror ? "scaleX(-1)" : undefined,
								background: "#000",
							}}
						/>
					) : undefined
				}
				onChange={(next) =>
					bridge.coalesce("webcam.cropRegion", () =>
						patch({ cropRegion: fromDisplayCrop(next, webcam.mirror) }),
					)
				}
				onClose={() => setCropOpen(false)}
			/>
		</Section>
	);
};
