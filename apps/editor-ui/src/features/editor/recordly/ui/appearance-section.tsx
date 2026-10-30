"use client";

/**
 * Appearance section: framing of the recorded screen inside the canvas.
 *
 * Padding, border radius and aspect are recording-only, but crop and aspect also
 * map onto existing Octavius structures, so they are issued through
 * `appearanceNativeCommands` and stay in sync with the shared crop/canvas state.
 */

import React, { useCallback, useState } from "react";
import { appearanceNativeCommands, updateAppearanceCommand } from "../commands";
import {
	ADVANCED_VERTICAL_PADDING_MAX,
	PADDING_SCALE_FACTOR,
} from "../defaults";
import { normalizeCropRegion, resolveCanvasSize } from "../layout";
import { resolveRecordingVideoSize } from "../../render/shared/screen-recording-evaluation";
import {
	ASPECT_RATIOS,
	type AppearanceSettings,
	type AspectRatio,
} from "../types";
import { ActionButton, OptionRow, Section, SliderRow, ToggleRow } from "./controls";
import { CropDialog } from "./crop-dialog";
import type { RecordlyClipBridge } from "./use-recordly-clip";

const ASPECT_OPTIONS = ASPECT_RATIOS.map((value) => ({
	value,
	label: value === "native" ? "Native" : value,
}));

/** Padding percentages travel 1:1 with a fifth of the frame. */
const PADDING_PERCENT_MAX = 100;

export const AppearanceSection: React.FC<{ bridge: RecordlyClipBridge }> = ({
	bridge,
}) => {
	const data = bridge.data;
	const [cropOpen, setCropOpen] = useState(false);

	const patch = useCallback(
		(next: Partial<AppearanceSettings>) => {
			if (!data || !bridge.clipId) return;
			bridge.dispatch(updateAppearanceCommand(bridge.clipId, data, next));
		},
		[bridge, data],
	);

	const patchCrop = useCallback(
		(next: Partial<AppearanceSettings["cropRegion"]>) => {
			if (!data || !bridge.clipId) return;
			const cropRegion = normalizeCropRegion({
				...data.appearance.cropRegion,
				...next,
			});
			bridge.dispatchAll(
				appearanceNativeCommands(bridge.clipId, data, { cropRegion }),
				"appearance.crop",
			);
		},
		[bridge, data],
	);

	const patchAspect = useCallback(
		(value: string) => {
			if (!data || !bridge.clipId) return;
			const aspectRatio = value as AspectRatio;
			const native = bridge.clip?.details ?? {};
			const nativeWidth = Number(native.width) || 1920;
			const nativeHeight = Number(native.height) || 1080;
			const canvas =
				aspectRatio === "native"
					? undefined
					: resolveCanvasSize(aspectRatio, nativeWidth, nativeHeight);
			bridge.dispatchAll(
				appearanceNativeCommands(bridge.clipId, data, { aspectRatio }, canvas),
				"appearance.aspectRatio",
			);
		},
		[bridge, data],
	);

	if (!data) return null;
	const appearance = data.appearance;
	const advanced = appearance.padding.linked === false;
	const verticalMax = advanced
		? ADVANCED_VERTICAL_PADDING_MAX
		: PADDING_PERCENT_MAX;
	const video = resolveRecordingVideoSize(data, bridge.clip?.details);

	return (
		<Section title="Appearance">
			<OptionRow
				label="Aspect ratio"
				value={appearance.aspectRatio}
				options={
					ASPECT_OPTIONS.some(
						(option) => option.value === appearance.aspectRatio,
					)
						? ASPECT_OPTIONS
						: [
								...ASPECT_OPTIONS,
								{
									value: appearance.aspectRatio,
									label: appearance.aspectRatio,
								},
							]
				}
				onChange={patchAspect}
			/>
			<ToggleRow
				label="Link vertical padding"
				value={!advanced}
				onChange={(next) =>
					patch({ padding: { ...appearance.padding, linked: next } })
				}
			/>
			<SliderRow
				label="Padding top"
				value={appearance.padding.top}
				min={0}
				max={verticalMax}
				step={1}
				unit="%"
				onChange={(next) =>
					bridge.coalesce("appearance.padding.top", () =>
						patch({ padding: { ...appearance.padding, top: next } }),
					)
				}
			/>
			<SliderRow
				label="Padding bottom"
				value={appearance.padding.bottom}
				min={0}
				max={verticalMax}
				step={1}
				unit="%"
				onChange={(next) =>
					bridge.coalesce("appearance.padding.bottom", () =>
						patch({ padding: { ...appearance.padding, bottom: next } }),
					)
				}
			/>
			<SliderRow
				label="Padding left"
				value={appearance.padding.left}
				min={0}
				max={PADDING_PERCENT_MAX}
				step={1}
				unit="%"
				onChange={(next) =>
					bridge.coalesce("appearance.padding.left", () =>
						patch({ padding: { ...appearance.padding, left: next } }),
					)
				}
			/>
			<SliderRow
				label="Padding right"
				value={appearance.padding.right}
				min={0}
				max={PADDING_PERCENT_MAX}
				step={1}
				unit="%"
				onChange={(next) =>
					bridge.coalesce("appearance.padding.right", () =>
						patch({ padding: { ...appearance.padding, right: next } }),
					)
				}
			/>
			<p className="text-[10px] text-muted-foreground">
				100% padding is {(PADDING_SCALE_FACTOR * 100).toFixed(0)}% of the frame.
			</p>

			<SliderRow
				label="Border radius"
				value={appearance.borderRadius}
				min={0}
				max={50}
				step={0.5}
				unit="%"
				onChange={(next) =>
					bridge.coalesce("appearance.borderRadius", () =>
						patch({ borderRadius: next }),
					)
				}
			/>
			<SliderRow
				label="Shadow"
				value={appearance.shadowIntensity}
				min={0}
				max={1}
				step={0.01}
				onChange={(next) =>
					bridge.coalesce("appearance.shadow", () =>
						patch({ shadowIntensity: next }),
					)
				}
			/>
			<SliderRow
				label="Background blur"
				value={appearance.backgroundBlur}
				min={0}
				max={100}
				step={1}
				unit="px"
				onChange={(next) =>
					bridge.coalesce("appearance.backgroundBlur", () =>
						patch({ backgroundBlur: next }),
					)
				}
			/>
			<ToggleRow
				label="Remove background"
				value={appearance.removeBackground}
				onChange={(next) => patch({ removeBackground: next })}
			/>

			<p className="pt-1 text-[10px] font-medium uppercase tracking-wide text-muted-foreground">
				Crop
			</p>
			<SliderRow
				label="Crop x"
				value={appearance.cropRegion.x}
				min={0}
				max={0.99}
				step={0.005}
				onChange={(next) =>
					bridge.coalesce("appearance.crop.x", () => patchCrop({ x: next }))
				}
			/>
			<SliderRow
				label="Crop y"
				value={appearance.cropRegion.y}
				min={0}
				max={0.99}
				step={0.005}
				onChange={(next) =>
					bridge.coalesce("appearance.crop.y", () => patchCrop({ y: next }))
				}
			/>
			<SliderRow
				label="Crop width"
				value={appearance.cropRegion.width}
				min={0.01}
				max={1}
				step={0.005}
				onChange={(next) =>
					bridge.coalesce("appearance.crop.width", () =>
						patchCrop({ width: next }),
					)
				}
			/>
			<SliderRow
				label="Crop height"
				value={appearance.cropRegion.height}
				min={0.01}
				max={1}
				step={0.005}
				onChange={(next) =>
					bridge.coalesce("appearance.crop.height", () =>
						patchCrop({ height: next }),
					)
				}
			/>
			<div className="flex items-center justify-between gap-2 pt-0.5">
				<span className="text-[10px] text-muted-foreground">
					Or drag the crop directly on the frame.
				</span>
				<ActionButton variant="ghost" onClick={() => setCropOpen(true)}>
					Edit crop…
				</ActionButton>
			</div>
			<CropDialog
				open={cropOpen}
				crop={appearance.cropRegion}
				aspectWidth={video.width}
				aspectHeight={video.height}
				onChange={patchCrop}
				onClose={() => setCropOpen(false)}
			/>
		</Section>
	);
};
