// Part 1 of the split module (mechanical; logic unchanged).
import ColorPicker from "@/components/color-picker";
import { Input } from "@/components/ui/input";
import {
	Popover,
	PopoverContent,
	PopoverTrigger,
} from "@/components/ui/popover";
import PanelSwitch from "../panel-switch";
import {
	ChevronDown,
	ChevronRight,
	X,
} from "lucide-react";
import React, { useState, useEffect, useRef } from "react";

"use client";

export interface EffectsSectionProps {
	details: Record<string, any>;
	onPropertyChange: (property: string, value: any) => void;
}

export const ColorChip: React.FC<{
	value: string;
	onChange: (v: string) => void;
	title: string;
}> = ({ value, onChange, title }) => {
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
							value === "transparent"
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
					value={pendingValue === "transparent" ? "#000000" : pendingValue}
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
	// Sync external value changes (swatch, presets, undo) without clobbering
	// partial typing — see the same component in background-section.tsx.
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

export interface EffectLayerRowProps {
	title: string;
	enabled: boolean;
	onToggle: (v: boolean) => void;
	open: boolean;
	onOpenChange: (v: boolean) => void;
	children: React.ReactNode;
	layers: number;
	onAddLayer?: () => void;
}

/**
 * EffectLayerRow
 *
 * One effect in the Effects list view. The user toggles the effect
 * on/off and clicks the row to expand the layer controls. Layers are
 * added via the "+ Layer" button. Each effect type renders its own
 * layer controls in the children block (called once per layer).
 */
export const EffectLayerRow: React.FC<EffectLayerRowProps> = ({
	title,
	enabled,
	onToggle,
	open,
	onOpenChange,
	children,
	layers,
	onAddLayer,
}) => {
	return (
		<div className="border-b border-border/30 last:border-b-0">
			<div className="flex items-center justify-between px-1.5 py-0.5">
				<button
					type="button"
					onClick={() => onOpenChange(!open)}
					className="flex items-center gap-1 text-[10px] font-medium text-muted-foreground hover:text-white transition-colors flex-1 text-left"
				>
					{open ? (
						<ChevronDown className="w-2 h-2 shrink-0" />
					) : (
						<ChevronRight className="w-2 h-2 shrink-0" />
					)}
					<span>{title}</span>
					{layers > 1 && (
						<span className="text-[9px] text-muted-foreground">
							({layers} layers)
						</span>
					)}
				</button>
				<PanelSwitch
					checked={enabled}
					onCheckedChange={onToggle}
				/>
			</div>
			{open && enabled && (
				<div className="pb-1 px-1.5 flex flex-col gap-0.5">
					{children}
					{onAddLayer && (
						<button
							type="button"
							onClick={onAddLayer}
							className="mt-1 h-6 w-full text-[10px] rounded border border-dashed border-white/20 text-muted-foreground hover:text-white hover:border-white/40 transition-colors"
						>
							+ Add Layer
						</button>
					)}
				</div>
			)}
		</div>
	);
};
