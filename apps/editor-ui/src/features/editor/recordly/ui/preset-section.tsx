"use client";

/**
 * Look presets: save the current treatment and re-apply it to another
 * recording.
 *
 * The list lives in app-level storage (see `model/preset-library.ts`); applying
 * a preset dispatches the same `applyRecordlyPresetCommand` a manual apply
 * would, so it is one undo entry and never touches the clip's content (regions,
 * telemetry, assets stay put).
 */

import React, { useState } from "react";
import { applyRecordlyPresetCommand } from "../commands";
import {
	readPresetLibrary,
	upsertPreset,
	writePresetLibrary,
} from "../model/preset-library";
import {
	type RecordlyPreset,
	capturePresetSnapshot,
	createPreset,
} from "../presets";
import { ActionButton, Section } from "./controls";
import type { RecordlyClipBridge } from "./use-recordly-clip";

export const PresetSection: React.FC<{ bridge: RecordlyClipBridge }> = ({
	bridge,
}) => {
	const [presets, setPresets] = useState<RecordlyPreset[]>(() =>
		readPresetLibrary(),
	);
	const [name, setName] = useState("");
	const data = bridge.data;
	const clipId = bridge.clipId;

	if (!data || !clipId) return null;

	const save = () => {
		const preset = createPreset(name, capturePresetSnapshot(data));
		const next = upsertPreset(presets, preset);
		writePresetLibrary(next);
		setPresets(next);
		setName("");
	};

	const remove = (id: string) => {
		const next = presets.filter((preset) => preset.id !== id);
		writePresetLibrary(next);
		setPresets(next);
	};

	return (
		<Section title="Look presets">
			<div className="flex items-center gap-1.5">
				<input
					type="text"
					value={name}
					placeholder="Preset name"
					onChange={(event) => setName(event.target.value)}
					aria-label="Preset name"
					className="min-w-0 flex-1 rounded border border-border/60 bg-transparent px-1.5 py-1 text-[11px] outline-none focus:border-primary/60"
				/>
				<ActionButton onClick={save}>Save</ActionButton>
			</div>
			{presets.length === 0 ? (
				<p className="text-[10px] text-muted-foreground">
					Save the current look to reuse it on another recording. Content
					(zoom regions, annotations, telemetry) is never part of a preset.
				</p>
			) : (
				<ul className="space-y-1">
					{presets.map((preset) => (
						<li
							key={preset.id}
							className="flex items-center gap-1.5"
						>
							<span className="min-w-0 flex-1 truncate text-[11px]">
								{preset.name}
							</span>
							<ActionButton
								onClick={() =>
									bridge.dispatch(
										applyRecordlyPresetCommand(
											clipId,
											data,
											preset.snapshot,
										),
									)
								}
							>
								Apply
							</ActionButton>
							<ActionButton variant="ghost" onClick={() => remove(preset.id)}>
								Remove
							</ActionButton>
						</li>
					))}
				</ul>
			)}
		</Section>
	);
};

export default PresetSection;
