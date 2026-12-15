"use client";
// Part 1 of the split module (mechanical; logic unchanged).
import ColorPicker from "@/components/color-picker";
import { Input } from "@/components/ui/input";
import {
	Popover,
	PopoverContent,
	PopoverTrigger,
} from "@/components/ui/popover";
import {
	ChevronDown,
	ChevronRight,
	Link2,
	Unlink,
	X,
} from "lucide-react";
import React, { useState, useEffect, useRef } from "react";
export interface BackgroundSectionProps {
	details: Record<string, any>;
	onPropertyChange: (property: string | Record<string, unknown>, value?: any) => void;
	/** TXT-016 (D4): word-selected mode — edits route to per-word pill
	 *  padding (C, defaults 8/4) instead of clip-container padding (A, 16/8). */
	wordMode?: boolean;
}

export interface ColorChipProps {
	value: string;
	onChange: (v: string) => void;
	title: string;
}

export const ColorChip: React.FC<ColorChipProps> = ({ value, onChange, title }) => {
	const [open, setOpen] = useState(false);
	const [pendingValue, setPendingValue] = useState(value);

	const handleOpen = (isOpen: boolean) => {
		if (isOpen) setPendingValue(value);
		setOpen(isOpen);
	};

	return (
		<Popover open={open} onOpenChange={handleOpen}>
			<PopoverTrigger asChild>
				<button
					type="button"
					className="w-5 h-5 rounded-sm border border-white/20 flex-none transition-transform hover:scale-110"
					style={{
						background:
							value === "transparent" || !value
								? "repeating-conic-gradient(#808080 0% 25%, transparent 0% 50%) 50% / 6px 6px"
								: value,
					}}
					title={title}
				/>
			</PopoverTrigger>
			<PopoverContent className="w-[260px] p-3" side="left" align="start">
				<div className="flex items-center justify-between mb-2">
					<span className="text-xs font-medium">{title}</span>
					<X
						className="w-3 h-3 cursor-pointer text-muted-foreground"
						onClick={() => setOpen(false)}
					/>
				</div>
				<ColorPicker
					value={pendingValue && pendingValue !== "transparent" ? pendingValue : "#000000"}
					format="hex"
					solid
					onChange={(v: string) => setPendingValue(v)}
					debounce={false}
				/>
				<div className="flex justify-end gap-2 mt-3 pt-2 border-t border-border/30">
					<button
						type="button"
						onClick={() => { setPendingValue(value); setOpen(false); }}
						className="px-3 py-1 text-[10px] rounded bg-zinc-800 text-zinc-300 hover:bg-zinc-700 transition-colors"
					>
						Cancel
					</button>
					<button
						type="button"
						onClick={() => { onChange(pendingValue); setOpen(false); }}
						className="px-3 py-1 text-[10px] rounded bg-blue-600 text-white hover:bg-blue-500 transition-colors"
					>
						OK
					</button>
				</div>
			</PopoverContent>
		</Popover>
	);
};

export const HexInput: React.FC<{
	value: string;
	onChange: (v: string) => void;
}> = ({ value, onChange }) => {
	const [local, setLocal] = useState(value);
	// The field is a controlled hybrid: the user types into `local`, but the
	// authoritative value lives in the store and can change externally
	// (color swatch, presets, undo). Sync external changes in without
	// clobbering partial typing: only refresh when the incoming prop differs
	// from the last value we propagated OUTWARD.
	const external = useRef(value);
	useEffect(() => {
		if (value !== external.current) {
			external.current = value;
			setLocal(value);
		}
	}, [value]);
	return (
		<Input
			value={local}
			onChange={(e) => {
				setLocal(e.target.value);
				if (/^#[0-9A-Fa-f]{6}$/.test(e.target.value)) {
					external.current = e.target.value;
					onChange(e.target.value);
				}
			}}
			onBlur={() => {
				if (!/^#[0-9A-Fa-f]{6}$/.test(local)) setLocal(value);
			}}
			className="h-5 px-1 text-[10px] font-mono w-20 bg-zinc-900/40 border-border/40"
		/>
	);
};

export type FillType = "solid" | "gradient" | "glass";

export interface BackgroundShadow {
	enabled?: boolean;
	color?: string;
	x?: number;
	y?: number;
	blur?: number;
	opacity?: number;
}
