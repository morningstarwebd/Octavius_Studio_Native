"use client";

/**
 * Screen Recording inspector entry point.
 *
 * The panel never owns clip state: `useRecordlyClipBridge` reads the selected
 * clip's namespaced data and turns every interaction into an ordinary editor
 * command, so undo, persistence and export behave like any other clip property.
 */

import React from "react";
import { RecordlyInspector } from "./recordly-inspector";
import { useRecordingShortcuts } from "./use-recording-shortcuts";
import { useRecordlyClipBridge } from "./use-recordly-clip";

export const ScreenRecordingPanel: React.FC = () => {
	const bridge = useRecordlyClipBridge();
	useRecordingShortcuts(bridge);
	return <RecordlyInspector bridge={bridge} />;
};

export default ScreenRecordingPanel;
