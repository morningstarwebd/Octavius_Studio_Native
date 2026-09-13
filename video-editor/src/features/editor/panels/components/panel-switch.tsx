"use client";

import React from "react";
import { Switch } from "@/components/ui/switch";

/**
 * PanelSwitch
 *
 * A wrapper around the UI `Switch` that enlarges the clickable hit area
 * without changing the visual size of the switch or the layout. The inner
 * padding adds clickable space and the negative margin cancels out that
 * padding so surrounding rows do not expand.
 */
const PanelSwitch: React.FC<{
	checked: boolean;
	onCheckedChange: (v: boolean) => void;
}> = ({ checked, onCheckedChange }) => (
	<span className="inline-flex items-center p-1 -m-1">
		<Switch checked={checked} onCheckedChange={onCheckedChange} />
	</span>
);

export default PanelSwitch;
