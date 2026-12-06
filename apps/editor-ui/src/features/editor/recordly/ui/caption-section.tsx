"use client";

/**
 * Captions section: styling plus cue list for the recording's subtitles.
 *
 * Cue timing edits reuse the caption operations module so the list stays sorted
 * and gap-aware exactly the way the layout engine expects.
 */

import React, { useCallback, useMemo } from "react";
import { type EditorCommand } from "../../engine/engine-core";
import { useEngineSelector } from "../../engine/engine-provider";
import { selectPlayheadTime } from "../../engine/selectors";
import {
	addCue,
	createCaptionCue,
	deleteCue,
	mergeCues,
	retimeCue,
	sortCaptionCues,
	splitCue,
} from "../caption-ops";
import { type CaptionSidecarFormat, captionSidecar } from "../caption-sidecar";
import { cueAtPlayhead } from "../caption-to-clip";
import {
	setCaptionCuesCommand,
	updateCaptionSettingsCommand,
} from "../commands";
import { normalizeCaptionCues } from "../normalize";
import type { AutoCaptionAnimation, CaptionCue } from "../types";
import {
	ActionButton,
	ColorRow,
	EmptyHint,
	OptionRow,
	Section,
	SliderRow,
	ToggleRow,
} from "./controls";
import { useCaptionCarriers } from "./use-caption-carriers";
import type { RecordlyClipBridge } from "./use-recordly-clip";

const ANIMATION_OPTIONS: Array<{ value: string; label: string }> = [
	{ value: "none", label: "None" },
	{ value: "fade", label: "Fade" },
	{ value: "rise", label: "Rise" },
	{ value: "pop", label: "Pop" },
];

export const CaptionSection: React.FC<{ bridge: RecordlyClipBridge }> = ({
	bridge,
}) => {
	const data = bridge.data;
	const playheadMs = useEngineSelector(selectPlayheadTime);
	const carriers = useCaptionCarriers(bridge);
	const cues = useMemo(
		() =>
			data ? normalizeCaptionCues(data.captions.cues, bridge.durationMs) : [],
		[data, bridge.durationMs],
	);

	const setSettings = useCallback(
		(patch: Partial<import("../types").AutoCaptionSettings>) => {
			if (!data || !bridge.clipId) return;
			bridge.dispatch(updateCaptionSettingsCommand(bridge.clipId, data, patch));
		},
		[bridge, data],
	);

	const setCues = useCallback(
		(cues: CaptionCue[]) => {
			if (!data || !bridge.clipId) return;
			bridge.dispatch(setCaptionCuesCommand(bridge.clipId, data, cues));
		},
		[bridge, data],
	);

	if (!data) return null;
	const settings = data.captions.settings;
	const clipStart = bridge.clip?.display.from ?? 0;

	/**
	 * The playhead is absolute while cues are clip-local, so the span is derived
	 * relative to the owning clip and clamped into its duration. With
	 * `timelineQuickAdd` the carrier clip is created in the same undo entry, so
	 * "Add cue" immediately yields a row on the timeline.
	 */
	const addCueAtPlayhead = () => {
		if (!bridge.clipId) return;
		const span = cueAtPlayhead(playheadMs, clipStart, bridge.durationMs);
		const created = createCaptionCue({ ...span, text: "New caption" });
		const nextCues = addCue(cues, created);
		const commands: EditorCommand[] = [
			setCaptionCuesCommand(bridge.clipId, data, nextCues),
		];
		if (settings.timelineQuickAdd) {
			commands.push(...carriers.quickAdd(created));
		}
		bridge.dispatchAll(commands, "screen recording.add caption cue");
	};

	/** Sidecars are derived from the canonical cues at the moment of the click. */
	const downloadSidecar = (format: CaptionSidecarFormat) => {
		if (typeof document === "undefined") return;
		const { filename, content, mime } = captionSidecar(cues, format);
		const url = URL.createObjectURL(new Blob([content], { type: mime }));
		const anchor = document.createElement("a");
		anchor.href = url;
		anchor.download = filename;
		anchor.click();
		URL.revokeObjectURL(url);
	};

	return (
		<Section
			title="Captions"
			active={settings.enabled}
			onToggleActive={(next) => setSettings({ enabled: next })}
		>
			{/* CP-5: honest unsupported state — cues/settings are saved
			    project data and exportable as sidecars, but no preview or
			    export renderer paints them yet. The controls below edit
			    that saved data; they must not be read as visible output. */}
			<div
				role="status"
				className="rounded-lg border border-amber-500/40 bg-amber-500/10 px-3 py-2 text-[11px] leading-relaxed text-amber-200"
			>
				Caption overlays aren’t rendered in preview or export yet. Cues
				are saved with the project and can be downloaded below as
				.srt/.vtt; styling changes won’t appear on screen for now.
			</div>
			<div className="flex items-center justify-between gap-2">
				<span className="text-[10px] text-muted-foreground">
					{cues.length} cue{cues.length === 1 ? "" : "s"} ·{" "}
					{cues.length > 0
						? `${Math.round(cues[0].startMs + clipStart)} ms onward`
						: "empty"}
				</span>
				<div className="flex gap-1.5">
					{cues.length > 0 ? (
						<>
							<ActionButton
								variant="ghost"
								onClick={() => downloadSidecar("srt")}
							>
								.srt
							</ActionButton>
							<ActionButton
								variant="ghost"
								onClick={() => downloadSidecar("vtt")}
							>
								.vtt
							</ActionButton>
						</>
					) : null}
					<ActionButton onClick={addCueAtPlayhead}>Add cue</ActionButton>
				</div>
			</div>

			<OptionRow
				label="Animation"
				value={settings.animationStyle}
				options={ANIMATION_OPTIONS}
				onChange={(next) =>
					setSettings({ animationStyle: next as AutoCaptionAnimation })
				}
			/>
			<SliderRow
				label="Font size"
				value={settings.fontSize}
				min={8}
				max={120}
				step={1}
				unit="px"
				onChange={(next) =>
					bridge.coalesce("captions.fontSize", () =>
						setSettings({ fontSize: next }),
					)
				}
			/>
			<SliderRow
				label="Max width"
				value={settings.maxWidth}
				min={10}
				max={100}
				step={1}
				unit="%"
				onChange={(next) =>
					bridge.coalesce("captions.maxWidth", () =>
						setSettings({ maxWidth: next }),
					)
				}
			/>
			<SliderRow
				label="Max rows"
				value={settings.maxRows}
				min={1}
				max={4}
				step={1}
				onChange={(next) => setSettings({ maxRows: Math.round(next) })}
			/>
			<SliderRow
				label="Bottom offset"
				value={settings.bottomOffset}
				min={0}
				max={50}
				step={0.5}
				unit="%"
				onChange={(next) =>
					bridge.coalesce("captions.bottomOffset", () =>
						setSettings({ bottomOffset: next }),
					)
				}
			/>
			<SliderRow
				label="Box radius"
				value={settings.boxRadius}
				min={0}
				max={100}
				step={1}
				unit="%"
				onChange={(next) =>
					bridge.coalesce("captions.boxRadius", () =>
						setSettings({ boxRadius: next }),
					)
				}
			/>
			<SliderRow
				label="Backdrop opacity"
				value={settings.backgroundOpacity}
				min={0}
				max={1}
				step={0.01}
				onChange={(next) =>
					bridge.coalesce("captions.backgroundOpacity", () =>
						setSettings({ backgroundOpacity: next }),
					)
				}
			/>
			<ColorRow
				label="Active colour"
				value={settings.textColor}
				onChange={(next) => setSettings({ textColor: next })}
			/>
			<ColorRow
				label="Inactive colour"
				value={settings.inactiveTextColor}
				onChange={(next) => setSettings({ inactiveTextColor: next })}
			/>
			<ToggleRow
				label="Quick add on timeline"
				value={settings.timelineQuickAdd}
				onChange={(next) => setSettings({ timelineQuickAdd: next })}
			/>

			{cues.length > 0 ? (
				<ActionButton variant="ghost" onClick={() => carriers.sync(cues)}>
					Add timeline carriers
				</ActionButton>
			) : null}

			{cues.length === 0 ? (
				<EmptyHint>No cues. Add one, or import a transcript.</EmptyHint>
			) : (
				<ul className="space-y-2">
					{sortCaptionCues(cues).map((cue, index) => (
						<li key={cue.id} className="rounded-md border border-border/50 p-2">
							<textarea
								value={cue.text}
								rows={2}
								onChange={(event) =>
									setCues(
										cues.map((candidate) =>
											candidate.id === cue.id
												? { ...candidate, text: event.target.value }
												: candidate,
										),
									)
								}
								className="w-full resize-none rounded border border-border/50 bg-transparent p-1.5 text-[11px] outline-none focus:border-primary/60"
								aria-label={`Caption ${index + 1} text`}
							/>
							<SliderRow
								label="Start"
								value={cue.startMs}
								min={0}
								max={Math.max(1, bridge.durationMs)}
								step={10}
								unit="ms"
								onChange={(next) =>
									bridge.coalesce(`cue.${cue.id}.start`, () =>
										setCues(
											retimeCue(cues, cue.id, {
												startMs: next,
												endMs: cue.endMs,
											}),
										),
									)
								}
							/>
							<SliderRow
								label="End"
								value={cue.endMs}
								min={0}
								max={Math.max(1, bridge.durationMs)}
								step={10}
								unit="ms"
								onChange={(next) =>
									bridge.coalesce(`cue.${cue.id}.end`, () =>
										setCues(
											retimeCue(cues, cue.id, {
												startMs: cue.startMs,
												endMs: next,
											}),
										),
									)
								}
							/>
							<div className="mt-1.5 flex gap-1.5">
								<ActionButton
									variant="ghost"
									onClick={() =>
										setCues(
											splitCue(cues, cue.id, (cue.startMs + cue.endMs) / 2),
										)
									}
								>
									Split
								</ActionButton>
								<ActionButton
									variant="ghost"
									disabled={index === 0}
									onClick={() =>
										setCues(mergeCues(cues, cues[index - 1].id, cue.id))
									}
								>
									Merge up
								</ActionButton>
								<ActionButton
									variant="ghost"
									onClick={() => setCues(deleteCue(cues, cue.id))}
								>
									Delete
								</ActionButton>
							</div>
						</li>
					))}
				</ul>
			)}
		</Section>
	);
};
