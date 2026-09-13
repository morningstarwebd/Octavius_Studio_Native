"use client";

import { ChevronDown, ChevronRight } from "lucide-react";
import React, { useState } from "react";
import { SliderInputRow as SliderInput } from "./slider-input-row";

interface SpacingSectionProps {
	details: Record<string, any>;
	onPropertyChange: (property: string, value: any) => void;
}

export const SpacingSection: React.FC<SpacingSectionProps> = ({
	details,
	onPropertyChange,
}) => {
	const [isOpen, setIsOpen] = useState(false);

	const letterSpacing =
		Number.parseFloat(String(details.letterSpacing ?? 0)) || 0;
	const wordSpacing = Number.parseFloat(String(details.wordSpacing ?? 0)) || 0;
	const lineHeight =
		details.lineHeight === "normal"
			? 1.5
			: Number.parseFloat(String(details.lineHeight ?? 1.5)) || 1.5;

	return (
		<div className="border-b border-border/30">
			<button
				type="button"
				onClick={() => setIsOpen(!isOpen)}
				className="flex items-center gap-1 w-full px-1.5 py-1 text-[10px] font-medium text-muted-foreground hover:text-white transition-colors cursor-pointer"
			>
				{isOpen ? (
					<ChevronDown className="w-2 h-2 shrink-0" />
				) : (
					<ChevronRight className="w-2 h-2 shrink-0" />
				)}
				<span className="truncate">Spacing</span>
			</button>
			{isOpen && (
				<div className="pb-1 px-1.5">
					<SliderInput
						label="Letter"
						value={letterSpacing}
						min={-5}
						max={20}
						step={0.1}
						defaultValue={0}
						onChange={(v) => onPropertyChange("letterSpacing", `${v}px`)}
						onReset={() => onPropertyChange("letterSpacing", "0px")}
					/>
					<SliderInput
						label="Word"
						value={wordSpacing}
						min={-5}
						max={20}
						step={0.1}
						defaultValue={0}
						onChange={(v) => onPropertyChange("wordSpacing", `${v}px`)}
						onReset={() => onPropertyChange("wordSpacing", "0px")}
					/>
					<SliderInput
						label="Line H"
						value={lineHeight}
						min={0.5}
						max={3}
						step={0.1}
						defaultValue={1.5}
						onChange={(v) => onPropertyChange("lineHeight", String(v))}
						onReset={() => onPropertyChange("lineHeight", "1.5")}
					/>
				</div>
			)}
		</div>
	);
};

export default SpacingSection;
