"use client";

import { SectionRenderer, type SectionSpec } from "@/components/ui/section-renderer";
import React from "react";

interface SpacingSectionProps {
	details: Record<string, any>;
	onPropertyChange: (property: string, value: any) => void;
}

const SPACING_SECTION: SectionSpec = {
	title: "Spacing",
	fields: [
		{ kind: "range", key: "letterSpacing", label: "Letter", min: -5, max: 20, step: 0.1, defaultValue: 0 },
		{ kind: "range", key: "wordSpacing", label: "Word", min: -5, max: 20, step: 0.1, defaultValue: 0 },
		{ kind: "range", key: "lineHeight", label: "Line H", min: 0.5, max: 3, step: 0.1, defaultValue: 1.5 },
	],
};

export const SpacingSection: React.FC<SpacingSectionProps> = ({
	details,
	onPropertyChange,
}) => {
	const read = (key: string): number => {
		if (key === "lineHeight" && details.lineHeight === "normal") return 1.5;
		return Number.parseFloat(String(details[key] ?? SPACING_FALLBACK[key])) || SPACING_FALLBACK[key];
	};
	const write = (key: string, value: number) =>
		onPropertyChange(key, key === "lineHeight" ? String(value) : `${value}px`);
	const reset = (key: string, defaultValue: number) =>
		onPropertyChange(key, key === "lineHeight" ? String(defaultValue) : `${defaultValue}px`);

	return (
		<SectionRenderer
			section={SPACING_SECTION}
			read={read}
			write={write}
			reset={reset}
		/>
	);
};

const SPACING_FALLBACK: Record<string, number> = {
	letterSpacing: 0,
	wordSpacing: 0,
	lineHeight: 1.5,
};

export default SpacingSection;
