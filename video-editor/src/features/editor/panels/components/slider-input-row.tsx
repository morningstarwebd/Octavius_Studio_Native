"use client";

import { Slider } from "@/components/ui/slider";
import { RotateCcw } from "lucide-react";
import React, { useEffect, useRef, useState } from "react";
import { useRafThrottle } from "../../hooks/use-raf-throttle";

/**
 * SliderInputRow
 *
 * Premium, consistent slider row used across all property sections.
 * Layout: [Label] --[ Slider ]-- [Numeric] [unit] [reset on hover]
 *
 * Visual rules:
 *   - Compact height (h-0.5 / 16px) so multiple rows fit in the panel
 *   - Reset button only visible on hover (kept in layout so width is stable)
 *   - Numeric input is 36px wide so the row never reflows
 *   - "Changed" state shows the reset button + slightly tinted value
 */
export interface SliderInputRowProps {
	label: string;
	value: number;
	min: number;
	max: number;
	step?: number;
	unit?: string;
	defaultValue: number;
	onChange: (v: number) => void;
	onReset?: () => void;
	precision?: number;
	/** Optional left icon (kept for future use) */
	icon?: React.ReactNode;
}

export const SliderInputRow: React.FC<SliderInputRowProps> = ({
	label,
	value,
	min,
	max,
	step = 1,
	unit = "",
	defaultValue,
	onChange,
	onReset,
	precision = 2,
}) => {
	const formatted = (
		Math.round(value * 10 ** precision) /
		10 ** precision
	).toString();
	const [inputVal, setInputVal] = useState(formatted);

	useEffect(() => {
		setInputVal(formatted);
	}, [formatted]);

	const hasChanged = Math.abs(value - defaultValue) > 0.001;
	const isDecimal = step < 1;

	// RAF-throttle the parent onChange so engine dispatches happen at
	// most once per animation frame instead of on every slider tick.
	const throttledOnChange = useRafThrottle((v: number) => {
		onChange(v);
	});

	const commit = (raw: string) => {
		const num = Number.parseFloat(raw);
		if (!Number.isNaN(num) && num >= min && num <= max) {
			onChange(num);
		} else {
			setInputVal(formatted);
		}
	};

	return (
		<div className="flex items-center gap-1.5 px-1.5 py-0.5 hover:bg-white/5 rounded group">
			<span className="text-[10px] text-muted-foreground w-14 flex-none truncate">
				{label}
			</span>
			<div className="flex-1 min-w-0">
				<Slider
					value={[value]}
					min={min}
					max={max}
					step={step}
					onValueChange={([v]) => {
						setInputVal(
							(Math.round(v * 10 ** precision) / 10 ** precision).toString(),
						);
						throttledOnChange(v);
					}}
					className="h-0.5"
				/>
			</div>
			<input
				type="number"
				value={inputVal}
				min={min}
				max={max}
				step={step}
				onChange={(e) => setInputVal(e.target.value)}
				onBlur={(e) => commit(e.target.value)}
				onKeyDown={(e) => {
					if (e.key === "Enter") {
						commit((e.target as HTMLInputElement).value);
						(e.target as HTMLInputElement).blur();
					}
				}}
				// w-12 + tabular-nums + hidden spin buttons: values like "-60.0"
				// fit fully instead of being clipped by the native steppers.
				className="w-12 h-5 px-1 text-[10px] text-right tabular-nums bg-zinc-900/60 border border-border/40 rounded-sm shrink-0 focus:outline-none focus:border-amber-400/50 transition-colors [appearance:textfield] [&::-webkit-outer-spin-button]:appearance-none [&::-webkit-inner-spin-button]:appearance-none"
			/>
			{unit && (
				<span className="text-[9px] text-muted-foreground w-3 shrink-0">
					{unit}
				</span>
			)}
			{onReset ? (
				<button
					onClick={() => {
						onReset();
						setInputVal(defaultValue.toString());
					}}
					className={`shrink-0 w-4 h-4 flex items-center justify-center rounded transition-opacity ${
						hasChanged
							? "opacity-60 hover:opacity-100"
							: "opacity-0 group-hover:opacity-40"
					}`}
					title="Reset to default"
					type="button"
				>
					<RotateCcw className="w-2.5 h-2.5" />
				</button>
			) : (
				<span className="shrink-0 w-4" aria-hidden />
			)}
		</div>
	);
};

export default SliderInputRow;
