"use client";

/**
 * Shared form primitives for the Screen Recording panel.
 *
 * The editor already ships unstyled Radix wrappers; these compose them into the
 * compact label/control rows the inspector uses so the section files stay
 * declarative.
 */

import {
	Select,
	SelectContent,
	SelectItem,
	SelectTrigger,
	SelectValue,
} from "@/components/ui/select";
import { Slider } from "@/components/ui/slider";
import { Switch } from "@/components/ui/switch";
import { cn } from "@/lib/utils";
import React, { createContext, useContext, useEffect, useState } from "react";

const AdvancedContext = createContext(false);

export const AdvancedProvider = AdvancedContext.Provider;

export const useAdvanced = (): boolean => useContext(AdvancedContext);

/** Renders its children only while the section's Advanced switch is on. */
export const AdvancedGate: React.FC<{ children: React.ReactNode }> = ({
	children,
}) => (useAdvanced() ? <>{children}</> : null);

export const GroupLabel: React.FC<{ children: React.ReactNode }> = ({
	children,
}) => (
	<span className="text-[13px] font-medium text-foreground">{children}</span>
);

export const Section: React.FC<{
	title: string;
	active?: boolean;
	onToggleActive?: (next: boolean) => void;
	/** Kept for call-site compatibility; groups are always expanded. */
	defaultOpen?: boolean;
	children: React.ReactNode;
}> = ({ title, active, onToggleActive, children }) => (
	<section className="flex flex-col gap-3">
		<div className="flex items-center justify-between gap-3">
			<GroupLabel>{title}</GroupLabel>
			{onToggleActive ? (
				<Switch
					checked={Boolean(active)}
					onCheckedChange={onToggleActive}
					aria-label={`${title} enabled`}
					className="scale-90"
				/>
			) : null}
		</div>
		<div className="flex flex-col gap-3">{children}</div>
	</section>
);

function formatSliderValue(value: number, unit: string): string {
	const rounded = Number(value.toFixed(2));
	return unit ? `${rounded}${unit}` : String(rounded);
}

export const SliderRow: React.FC<{
	label: string;
	value: number;
	min: number;
	max: number;
	step?: number;
	unit?: string;
	disabled?: boolean;
	onChange: (next: number) => void;
	onCommit?: () => void;
}> = ({
	label,
	value,
	min,
	max,
	step = 1,
	unit = "",
	disabled,
	onChange,
	onCommit,
}) => {
	const [local, setLocal] = useState(value);
	useEffect(() => setLocal(value), [value]);

	return (
		<div className={cn("flex flex-col gap-2", disabled && "opacity-50")}>
			<div className="flex items-center justify-between gap-2">
				<span className="text-xs text-muted-foreground">{label}</span>
				<span className="text-xs tabular-nums text-foreground/80">
					{formatSliderValue(local, unit)}
				</span>
			</div>
			<Slider
				value={[local]}
				min={min}
				max={max}
				step={step}
				disabled={disabled}
				onValueChange={([next]) => {
					setLocal(next);
					onChange(next);
				}}
				onValueCommit={([next]) => {
					setLocal(next);
					onChange(next);
					onCommit?.();
				}}
			/>
		</div>
	);
};

export const ToggleRow: React.FC<{
	label: string;
	value: boolean;
	disabled?: boolean;
	onChange: (next: boolean) => void;
}> = ({ label, value, disabled, onChange }) => (
	<div
		className={cn(
			"flex items-center justify-between gap-2",
			disabled && "opacity-50",
		)}
	>
		<span className="text-xs text-muted-foreground">{label}</span>
		<Switch
			checked={value}
			disabled={disabled}
			onCheckedChange={onChange}
			aria-label={label}
			className="scale-90"
		/>
	</div>
);

/**
 * Radix Select cannot carry an empty string value, so options are keyed by their
 * index and translated back for the caller.
 */
export const OptionRow: React.FC<{
	label: string;
	value: string;
	options: Array<{ value: string; label: string }>;
	disabled?: boolean;
	onChange: (next: string) => void;
}> = ({ label, value, options, disabled, onChange }) => (
	<div
		className={cn(
			"flex items-center justify-between gap-2",
			disabled && "opacity-50",
		)}
	>
		<span className="shrink-0 text-xs text-muted-foreground">{label}</span>
		<Select value={value} disabled={disabled} onValueChange={onChange}>
			<SelectTrigger
				aria-label={label}
				className="h-7 w-[144px] border-transparent bg-foreground/[0.06] px-2 text-xs"
			>
				<SelectValue />
			</SelectTrigger>
			<SelectContent>
				{options.map((option) => (
					<SelectItem
						key={option.value}
						value={option.value}
						className="text-xs"
					>
						{option.label}
					</SelectItem>
				))}
			</SelectContent>
		</Select>
	</div>
);

export const ColorRow: React.FC<{
	label: string;
	value: string;
	disabled?: boolean;
	onChange: (next: string) => void;
}> = ({ label, value, disabled, onChange }) => (
	<div
		className={cn(
			"flex items-center justify-between gap-2",
			disabled && "opacity-50",
		)}
	>
		<span className="text-xs text-muted-foreground">{label}</span>
		<input
			type="color"
			value={/^#[0-9a-fA-F]{6}$/.test(value) ? value : "#ffffff"}
			disabled={disabled}
			onChange={(event) => onChange(event.target.value.toUpperCase())}
			className="h-6 w-10 cursor-pointer rounded border border-border/60 bg-transparent p-0.5"
			aria-label={label}
		/>
	</div>
);

export const TextRow: React.FC<{
	label: string;
	value: string;
	placeholder?: string;
	disabled?: boolean;
	onChange: (next: string) => void;
}> = ({ label, value, placeholder, disabled, onChange }) => (
	<div
		className={cn(
			"flex items-center justify-between gap-2",
			disabled && "opacity-50",
		)}
	>
		<span className="shrink-0 text-xs text-muted-foreground">{label}</span>
		<input
			type="text"
			value={value}
			disabled={disabled}
			placeholder={placeholder}
			onChange={(event) => onChange(event.target.value)}
			className="min-w-0 flex-1 rounded-md border border-transparent bg-foreground/[0.06] px-2 py-1 text-xs outline-none focus:border-primary/60"
			aria-label={label}
		/>
	</div>
);

export const ActionButton: React.FC<{
	children: React.ReactNode;
	disabled?: boolean;
	onClick: () => void;
	variant?: "default" | "ghost";
}> = ({ children, disabled, onClick, variant = "default" }) => (
	<button
		type="button"
		disabled={disabled}
		onClick={onClick}
		className={cn(
			"h-7 rounded-md px-2.5 text-xs font-medium transition-colors disabled:pointer-events-none disabled:opacity-40",
			variant === "default"
				? "bg-foreground/[0.08] text-foreground hover:bg-foreground/[0.14]"
				: "text-muted-foreground hover:bg-foreground/[0.06] hover:text-foreground",
		)}
	>
		{children}
	</button>
);

export const EmptyHint: React.FC<{ children: React.ReactNode }> = ({
	children,
}) => (
	<p className="rounded-lg bg-foreground/[0.03] px-2.5 py-4 text-center text-xs text-muted-foreground">
		{children}
	</p>
);
