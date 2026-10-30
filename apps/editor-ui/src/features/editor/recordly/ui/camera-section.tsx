"use client";

/**
 * Camera section: zoom regions plus the transition timing that shapes them.
 *
 * Region authoring lives in `camera-regions-panel.tsx` and the stitching
 * controls in `camera-timing-rows.tsx`; this file composes them so the section
 * header and the enable switch have exactly one home. Regions are authored in
 * clip-local milliseconds, the same domain the camera track and the export
 * renderer consume.
 */

import React from "react";
import { setRecordlyEnabledCommand } from "../commands";
import { CameraRegionsPanel } from "./camera-regions-panel";
import { CameraTimingRows } from "./camera-timing-rows";
import { ActionButton, EmptyHint, Section } from "./controls";
import type { RecordlyClipBridge } from "./use-recordly-clip";

export const CameraSection: React.FC<{ bridge: RecordlyClipBridge }> = ({
	bridge,
}) => {
	const data = bridge.data;
	const clipId = bridge.clipId;

	if (!data || !clipId) {
		return (
			<Section title="Camera" defaultOpen>
				<ActionButton onClick={() => bridge.enable()}>
					Enable recording overlays
				</ActionButton>
			</Section>
		);
	}

	return (
		<Section
			title="Camera"
			active={data.enabled}
			onToggleActive={(next) =>
				bridge.dispatch(setRecordlyEnabledCommand(clipId, data, next))
			}
			defaultOpen
		>
			{bridge.durationMs <= 0 ? (
				<EmptyHint>
					This clip has no length, so no region can be placed on it.
				</EmptyHint>
			) : null}
			<CameraRegionsPanel bridge={bridge} />
			<CameraTimingRows bridge={bridge} clipId={clipId} data={data} />
		</Section>
	);
};

export default CameraSection;
