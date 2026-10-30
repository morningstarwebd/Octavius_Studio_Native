"use client";

/**
 * Cursor section: replay styling for the captured pointer.
 *
 * Telemetry is authored by the capture layer and edited here only through
 * playback controls (visibility, loop, smoothing, effects) — positions stay the
 * recording's own so preview and export cannot disagree with the source.
 */

import React from "react";
import { setRecordlyEnabledCommand, updateCursorCommand } from "../commands";
import { CURSOR_STYLES } from "../cursor-shapes";
import type { CursorClickEffectStyle } from "../types";
import {
	ActionButton,
	AdvancedGate,
	ColorRow,
	EmptyHint,
	OptionRow,
	Section,
	SliderRow,
	ToggleRow,
} from "./controls";
import type { RecordlyClipBridge } from "./use-recordly-clip";

const CLICK_EFFECTS: Array<{ value: string; label: string }> = [
	{ value: "none", label: "None" },
	{ value: "spotlight", label: "Spotlight" },
	{ value: "ripple", label: "Ripple" },
	{ value: "echo", label: "Echo" },
];

export const CursorSection: React.FC<{ bridge: RecordlyClipBridge }> = ({
	bridge,
}) => {
	const data = bridge.data;
	const clipId = bridge.clipId;
	if (!data || !clipId) return null;

	const cursor = data.cursor;
	const styleOptions = CURSOR_STYLES.map((style) => ({
		value: style.id,
		label: style.label,
	}));
	const telemetryCount = cursor.telemetry.length;

	return (
		<Section
			title="Cursor"
			active={cursor.enabled}
			onToggleActive={(next) =>
				bridge.dispatch(updateCursorCommand(clipId, data, { enabled: next }))
			}
		>
			{!data.enabled ? (
				<ActionButton
					onClick={() =>
						bridge.dispatch(setRecordlyEnabledCommand(clipId, data, true))
					}
				>
					Enable recording overlays
				</ActionButton>
			) : null}

			{telemetryCount === 0 ? (
				<EmptyHint>
					This clip has no pointer telemetry, so the cursor has nothing to
					replay. Re-import a recording with telemetry to populate it.
				</EmptyHint>
			) : (
				<p className="text-[10px] text-muted-foreground">
					{telemetryCount} sample{telemetryCount === 1 ? "" : "s"} ·{" "}
					{Math.round(cursor.telemetry[telemetryCount - 1].timeMs)} ms captured
				</p>
			)}

			<OptionRow
				label="Style"
				value={cursor.style}
				options={
					styleOptions.some((option) => option.value === cursor.style)
						? styleOptions
						: [...styleOptions, { value: cursor.style, label: cursor.style }]
				}
				onChange={(next) =>
					bridge.dispatch(updateCursorCommand(clipId, data, { style: next }))
				}
			/>
			<ToggleRow
				label="Loop to fit clip"
				value={cursor.loop}
				onChange={(next) =>
					bridge.dispatch(updateCursorCommand(clipId, data, { loop: next }))
				}
			/>
			<SliderRow
				label="Size"
				value={cursor.size}
				min={0.25}
				max={20}
				step={0.05}
				onChange={(next) =>
					bridge.coalesce("cursor.size", () =>
						bridge.dispatch(updateCursorCommand(clipId, data, { size: next })),
					)
				}
			/>
			<AdvancedGate>
				<SliderRow
					label="Smoothing"
					value={cursor.smoothing}
					min={0}
					max={2}
					step={0.01}
					onChange={(next) =>
						bridge.coalesce("cursor.smoothing", () =>
							bridge.dispatch(
								updateCursorCommand(clipId, data, { smoothing: next }),
							),
						)
					}
				/>
				<SliderRow
					label="Motion blur"
					value={cursor.motionBlur}
					min={0}
					max={1}
					step={0.01}
					onChange={(next) =>
						bridge.coalesce("cursor.motionBlur", () =>
							bridge.dispatch(
								updateCursorCommand(clipId, data, { motionBlur: next }),
							),
						)
					}
				/>
				<SliderRow
					label="Sway"
					value={cursor.sway}
					min={0}
					max={2}
					step={0.01}
					onChange={(next) =>
						bridge.coalesce("cursor.sway", () =>
							bridge.dispatch(
								updateCursorCommand(clipId, data, { sway: next }),
							),
						)
					}
				/>
				<SliderRow
					label="Click bounce"
					value={cursor.clickBounce}
					min={0}
					max={10}
					step={0.1}
					onChange={(next) =>
						bridge.coalesce("cursor.clickBounce", () =>
							bridge.dispatch(
								updateCursorCommand(clipId, data, { clickBounce: next }),
							),
						)
					}
				/>
				<SliderRow
					label="Bounce duration"
					value={cursor.clickBounceDuration}
					min={60}
					max={500}
					step={5}
					unit="ms"
					onChange={(next) =>
						bridge.coalesce("cursor.clickBounceDuration", () =>
							bridge.dispatch(
								updateCursorCommand(clipId, data, {
									clickBounceDuration: next,
								}),
							),
						)
					}
				/>
			</AdvancedGate>

			<OptionRow
				label="Click effect"
				value={cursor.clickEffect}
				options={CLICK_EFFECTS}
				onChange={(next) =>
					bridge.dispatch(
						updateCursorCommand(clipId, data, {
							clickEffect: next as CursorClickEffectStyle,
						}),
					)
				}
			/>
			{cursor.clickEffect !== "none" ? (
				<>
					<ColorRow
						label="Effect colour"
						value={cursor.clickEffectColor}
						onChange={(next) =>
							bridge.dispatch(
								updateCursorCommand(clipId, data, { clickEffectColor: next }),
							)
						}
					/>
					<SliderRow
						label="Effect scale"
						value={cursor.clickEffectScale}
						min={0.1}
						max={5}
						step={0.05}
						onChange={(next) =>
							bridge.coalesce("cursor.clickEffectScale", () =>
								bridge.dispatch(
									updateCursorCommand(clipId, data, { clickEffectScale: next }),
								),
							)
						}
					/>
					<SliderRow
						label="Effect opacity"
						value={cursor.clickEffectOpacity}
						min={0}
						max={1}
						step={0.01}
						onChange={(next) =>
							bridge.coalesce("cursor.clickEffectOpacity", () =>
								bridge.dispatch(
									updateCursorCommand(clipId, data, {
										clickEffectOpacity: next,
									}),
								),
							)
						}
					/>
					<SliderRow
						label="Effect duration"
						value={cursor.clickEffectDurationMs}
						min={120}
						max={1200}
						step={10}
						unit="ms"
						onChange={(next) =>
							bridge.coalesce("cursor.clickEffectDurationMs", () =>
								bridge.dispatch(
									updateCursorCommand(clipId, data, {
										clickEffectDurationMs: next,
									}),
								),
							)
						}
					/>
				</>
			) : null}

			<AdvancedGate>
				<SliderRow
					label="Spring stiffness"
					value={cursor.spring.stiffnessMultiplier}
					min={0.25}
					max={3}
					step={0.01}
					onChange={(next) =>
						bridge.coalesce("cursor.spring", () =>
							bridge.dispatch(
								updateCursorCommand(clipId, data, {
									spring: { ...cursor.spring, stiffnessMultiplier: next },
								}),
							),
						)
					}
				/>
				<SliderRow
					label="Spring damping"
					value={cursor.spring.dampingMultiplier}
					min={0.25}
					max={3}
					step={0.01}
					onChange={(next) =>
						bridge.coalesce("cursor.spring", () =>
							bridge.dispatch(
								updateCursorCommand(clipId, data, {
									spring: { ...cursor.spring, dampingMultiplier: next },
								}),
							),
						)
					}
				/>
				<SliderRow
					label="Spring mass"
					value={cursor.spring.massMultiplier}
					min={0.25}
					max={3}
					step={0.01}
					onChange={(next) =>
						bridge.coalesce("cursor.spring", () =>
							bridge.dispatch(
								updateCursorCommand(clipId, data, {
									spring: { ...cursor.spring, massMultiplier: next },
								}),
							),
						)
					}
				/>
			</AdvancedGate>
		</Section>
	);
};
