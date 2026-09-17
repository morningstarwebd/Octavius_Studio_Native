"use client";

import ColorPicker from "@/components/color-picker";
import { Input } from "@/components/ui/input";
import {
	Popover,
	PopoverContent,
	PopoverTrigger,
} from "@/components/ui/popover";
import PanelSwitch from "./panel-switch";
import {
	ChevronDown,
	ChevronRight,
	Link2,
	Unlink,
	X,
} from "lucide-react";
import React, { useState, useEffect, useRef } from "react";
import { SliderInputRow } from "./slider-input-row";

interface BackgroundSectionProps {
	details: Record<string, any>;
	onPropertyChange: (property: string | Record<string, unknown>, value?: any) => void;
}

interface ColorChipProps {
	value: string;
	onChange: (v: string) => void;
	title: string;
}

const ColorChip: React.FC<ColorChipProps> = ({ value, onChange, title }) => {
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

const HexInput: React.FC<{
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

type FillType = "solid" | "gradient" | "glass";

interface BackgroundShadow {
	enabled?: boolean;
	color?: string;
	x?: number;
	y?: number;
	blur?: number;
	opacity?: number;
}

/**
 * Background section.
 *
 * Renders the box background (when enabled) with the new full
 * controls: Fill Type dropdown, Fill Color, Opacity, Padding X/Y,
 * Width/Height, Corner Radius (link/unlink), Background Blur,
 * Background Shadow (toggle + color / opacity / X / Y / blur).
 *
 * The data shape matches the renderer's expectations:
 *   boxBackgroundEnabled, boxStyle, boxColor, boxOpacity,
 *   boxPaddingX, boxPaddingY, boxRadius, boxRadiusTL/TR/BL/BR,
 *   boxRadiusLinked, boxBlur, boxBorderWidth, boxBorderColor,
 *   boxShadow2.
 */
export const BackgroundSection: React.FC<BackgroundSectionProps> = ({
	details,
	onPropertyChange,
}) => {
	const [isOpen, setIsOpen] = useState(true);
	const [linkRadius, setLinkRadius] = useState<boolean>(
		details.boxRadiusLinked !== false,
	);

	// Sync linkRadius with external changes (e.g., undo/redo)
	useEffect(() => {
		setLinkRadius(details.boxRadiusLinked !== false);
	}, [details.boxRadiusLinked]);

	const bgEnabled = Boolean(details.boxBackgroundEnabled);
	const fillType: FillType = (details.boxStyle as FillType) ?? "solid";
	const bgColor = (details.boxColor as string) ?? "#000000";
	const bgOpacity = (details.boxOpacity as number) ?? 0.8;
	const bgPadX = (details.boxPaddingX as number) ?? 16;
	const bgPadY = (details.boxPaddingY as number) ?? 8;
	const bgRadius = (details.boxRadius as number) ?? 8;
	const bgRadiusTL = (details.boxRadiusTL as number) ?? bgRadius;
	const bgRadiusTR = (details.boxRadiusTR as number) ?? bgRadius;
	const bgRadiusBL = (details.boxRadiusBL as number) ?? bgRadius;
	const bgRadiusBR = (details.boxRadiusBR as number) ?? bgRadius;
	const bgBlur = (details.boxBlur as number) ?? 0;
	const bgBorderWidth = (details.boxBorderWidth as number) ?? 0;
	const bgBorderColor = (details.boxBorderColor as string) ?? "#ffffff";
	const bgShadow: BackgroundShadow =
		(details.boxShadow2 as BackgroundShadow) ?? {
			enabled: false,
			color: "#000000",
			x: 0,
			y: 2,
			blur: 8,
			opacity: 0.5,
		};
	const bgGradientColorA = (details.boxGradientColorA as string) ?? "#ffffff";
	const bgGradientColorB = (details.boxGradientColorB as string) ?? "#c4b5fd";
	const bgGradientAngle = (details.boxGradientAngle as number) ?? 90;
	const bgGradientType = (details.boxGradientType as string) ?? "linear";

	return (
		<div className="border-b border-border/30">
			<div className="flex items-center justify-between px-1.5 py-0.5">
				<button
					type="button"
					onClick={() => setIsOpen(!isOpen)}
					className="flex items-center gap-1 text-[10px] font-medium text-muted-foreground hover:text-white transition-colors"
				>
					{isOpen ? (
						<ChevronDown className="w-2 h-2 shrink-0" />
					) : (
						<ChevronRight className="w-2 h-2 shrink-0" />
					)}
					<span>Background</span>
				</button>
				<PanelSwitch
					checked={bgEnabled}
					onCheckedChange={(v) => {
						if (v) {
							// Establish a valid paintable state when re-enabling:
							// stale `boxColor: "transparent"` is truthy in JS but
							// paints nothing, leaving only the border visible.
							if (!details.boxColor || details.boxColor === "transparent") {
								onPropertyChange("boxColor", "#000000");
							}
							if (details.boxOpacity === undefined || details.boxOpacity === 0) {
								onPropertyChange("boxOpacity", 0.8);
							}
						}
						onPropertyChange("boxBackgroundEnabled", v);
					}}
				/>
			</div>
			{isOpen && bgEnabled && (
				<div className="flex flex-col gap-0.5 pb-1">
					{/* Fill Type dropdown */}
					<div className="flex items-center gap-1 px-1.5 py-0.5 hover:bg-white/5 rounded group">
						<span className="text-[10px] text-muted-foreground w-12 flex-none truncate">
							Fill
						</span>
						<div className="flex-1 min-w-0">
							<select
								value={fillType}
								onChange={(e) => {
									const v = e.target.value as FillType;
									onPropertyChange("boxStyle", v);
									if (v === "gradient") {
										// Stamp the gradient defaults on entry so
										// the export snapshot always carries
										// gradient colors once boxStyle is
										// "gradient". The native gate requires
										// colors to be present; the preview
										// already falls back to these values.
										onPropertyChange("boxGradientType", details.boxGradientType ?? "linear");
										onPropertyChange("boxGradientColorA", details.boxGradientColorA ?? "#ffffff");
										onPropertyChange("boxGradientColorB", details.boxGradientColorB ?? "#c4b5fd");
										onPropertyChange("boxGradientAngle", details.boxGradientAngle ?? 90);
									}
								}}
								className="h-6 w-full text-[10px] bg-zinc-900 border border-border/40 rounded px-1"
							>
								<option value="solid">Solid</option>
								<option value="gradient">Gradient</option>
								<option value="glass">Glass</option>
							</select>
						</div>
					</div>

					{/* Color + Hex — solid mode */}
					{fillType === "solid" && (
						<div className="flex items-center gap-1.5 px-1.5 py-0.5">
							<span className="text-[10px] text-muted-foreground w-12 flex-none">
								Color
							</span>
							<ColorChip
								value={bgColor}
								onChange={(v) => onPropertyChange("boxColor", v)}
								title="Background color"
							/>
							<HexInput
								value={bgColor}
								onChange={(v) => onPropertyChange("boxColor", v)}
							/>
						</div>
					)}

					{/* Gradient controls */}
					{fillType === "gradient" && (
						<>
							<div className="flex items-center gap-1 px-1.5 py-0.5 hover:bg-white/5 rounded group">
								<span className="text-[10px] text-muted-foreground w-12 flex-none truncate">
									Type
								</span>
								<div className="flex-1 min-w-0">
									<select
										value={bgGradientType}
										onChange={(e) =>
											onPropertyChange("boxGradientType", e.target.value)
										}
										className="h-6 w-full text-[10px] bg-zinc-900 border border-border/40 rounded px-1"
									>
										<option value="linear">Linear</option>
										<option value="radial">Radial</option>
									</select>
								</div>
							</div>
							<div className="flex items-center gap-1.5 px-1.5 py-0.5">
								<span className="text-[10px] text-muted-foreground w-12 flex-none">
									Color A
								</span>
								<ColorChip
									value={bgGradientColorA}
									onChange={(v) => onPropertyChange("boxGradientColorA", v)}
									title="Gradient start color"
								/>
								<HexInput
									value={bgGradientColorA}
									onChange={(v) => onPropertyChange("boxGradientColorA", v)}
								/>
							</div>
							<div className="flex items-center gap-1.5 px-1.5 py-0.5">
								<span className="text-[10px] text-muted-foreground w-12 flex-none">
									Color B
								</span>
								<ColorChip
									value={bgGradientColorB}
									onChange={(v) => onPropertyChange("boxGradientColorB", v)}
									title="Gradient end color"
								/>
								<HexInput
									value={bgGradientColorB}
									onChange={(v) => onPropertyChange("boxGradientColorB", v)}
								/>
							</div>
							{bgGradientType === "linear" && (
								<SliderInputRow
									label="Angle"
									value={bgGradientAngle}
									min={0}
									max={360}
									step={1}
									unit="deg"
									defaultValue={90}
									onChange={(v) => onPropertyChange("boxGradientAngle", v)}
									onReset={() => onPropertyChange("boxGradientAngle", 90)}
								/>
							)}
						</>
					)}

					{/* Glass controls */}
					{fillType === "glass" && (
						<SliderInputRow
							label="Blur"
							value={bgBlur}
							min={0}
							max={40}
							step={1}
							unit="px"
							defaultValue={12}
							onChange={(v) => onPropertyChange("boxBlur", v)}
							onReset={() => onPropertyChange("boxBlur", 12)}
						/>
					)}

					<SliderInputRow
						label="Opacity"
						value={Math.round(bgOpacity * 100)}
						min={0}
						max={100}
						step={1}
						unit="%"
						defaultValue={80}
						onChange={(v) => onPropertyChange("boxOpacity", v / 100)}
						onReset={() => onPropertyChange("boxOpacity", 0.8)}
					/>
					<SliderInputRow
						label="Pad X"
						value={bgPadX}
						min={0}
						max={120}
						step={1}
						unit="px"
						defaultValue={16}
						onChange={(v) => onPropertyChange("boxPaddingX", v)}
						onReset={() => onPropertyChange("boxPaddingX", 16)}
					/>
					<SliderInputRow
						label="Pad Y"
						value={bgPadY}
						min={0}
						max={120}
						step={1}
						unit="px"
						defaultValue={8}
						onChange={(v) => onPropertyChange("boxPaddingY", v)}
						onReset={() => onPropertyChange("boxPaddingY", 8)}
					/>

					{/* Curvature with link/unlink */}
					<div className="flex items-center justify-between px-1.5 py-0.5">
						<span className="text-[10px] text-muted-foreground">
							Corner Radius
						</span>
						<button
							type="button"
							onClick={() => {
								const next = !linkRadius;
								setLinkRadius(next);
								if (next) {
									const unified = bgRadiusTL || bgRadius;
									(onPropertyChange as any)({
										boxRadiusLinked: next,
										boxRadius: unified,
										boxRadiusTL: unified,
										boxRadiusTR: unified,
										boxRadiusBL: unified,
										boxRadiusBR: unified,
									});
								} else {
									onPropertyChange("boxRadiusLinked", next);
								}
							}}
							className={
								"h-5 w-5 flex items-center justify-center rounded transition-colors " +
								(linkRadius
									? "bg-emerald-500/20 text-emerald-300"
									: "bg-white/5 text-zinc-400 hover:bg-white/10 hover:text-white")
							}
							title={linkRadius ? "Unlink corners" : "Link corners"}
						>
							{linkRadius ? (
								<Link2 className="w-3 h-3" />
							) : (
								<Unlink className="w-3 h-3" />
							)}
						</button>
					</div>
					{linkRadius ? (
						<SliderInputRow
							label="Curve"
							value={bgRadius}
							min={0}
							max={120}
							step={1}
							unit="px"
							defaultValue={8}
							onChange={(v) => {
								(onPropertyChange as any)({
									boxRadius: v,
									boxRadiusTL: v,
									boxRadiusTR: v,
									boxRadiusBL: v,
									boxRadiusBR: v,
								});
							}}
							onReset={() => {
								(onPropertyChange as any)({
									boxRadius: 8,
									boxRadiusTL: 8,
									boxRadiusTR: 8,
									boxRadiusBL: 8,
									boxRadiusBR: 8,
								});
							}}
						/>
					) : (
						<>
							<SliderInputRow
								label="TL"
								value={bgRadiusTL}
								min={0}
								max={120}
								step={1}
								unit="px"
								defaultValue={bgRadius}
								onChange={(v) => onPropertyChange("boxRadiusTL", v)}
								onReset={() => onPropertyChange("boxRadiusTL", bgRadius)}
							/>
							<SliderInputRow
								label="TR"
								value={bgRadiusTR}
								min={0}
								max={120}
								step={1}
								unit="px"
								defaultValue={bgRadius}
								onChange={(v) => onPropertyChange("boxRadiusTR", v)}
								onReset={() => onPropertyChange("boxRadiusTR", bgRadius)}
							/>
							<SliderInputRow
								label="BL"
								value={bgRadiusBL}
								min={0}
								max={120}
								step={1}
								unit="px"
								defaultValue={bgRadius}
								onChange={(v) => onPropertyChange("boxRadiusBL", v)}
								onReset={() => onPropertyChange("boxRadiusBL", bgRadius)}
							/>
							<SliderInputRow
								label="BR"
								value={bgRadiusBR}
								min={0}
								max={120}
								step={1}
								unit="px"
								defaultValue={bgRadius}
								onChange={(v) => onPropertyChange("boxRadiusBR", v)}
								onReset={() => onPropertyChange("boxRadiusBR", bgRadius)}
							/>
						</>
					)}

					<SliderInputRow
						label="Blur"
						value={bgBlur}
						min={0}
						max={40}
						step={1}
						unit="px"
						defaultValue={0}
						onChange={(v) => onPropertyChange("boxBlur", v)}
						onReset={() => onPropertyChange("boxBlur", 0)}
					/>

					<SliderInputRow
						label="Border"
						value={bgBorderWidth}
						min={0}
						max={10}
						step={1}
						unit="px"
						defaultValue={0}
						onChange={(v) => onPropertyChange("boxBorderWidth", v)}
						onReset={() => onPropertyChange("boxBorderWidth", 0)}
					/>
					{bgBorderWidth > 0 && (
						<div className="flex items-center gap-1.5 px-1.5 py-0.5">
							<span className="text-[10px] text-muted-foreground w-12 flex-none">
								Border
							</span>
							<ColorChip
								value={bgBorderColor}
								onChange={(v) => onPropertyChange("boxBorderColor", v)}
								title="Border color"
							/>
							<HexInput
								value={bgBorderColor}
								onChange={(v) => onPropertyChange("boxBorderColor", v)}
							/>
						</div>
					)}

					{/* NOTE: the Background Shadow (boxShadow2) UI was removed
						(product decision). Native parsing of boxShadow2 is kept for
						backward compatibility with existing projects; new edits can
						no longer enable it from the panel. Reset below still clears
						the flag so stale enabled shadows get turned off. */}

					{/* Reset to defaults */}
					<div className="px-1.5 pt-1 border-t border-border/30">
						<button
							type="button"
							onClick={() => {
								setLinkRadius(true);
								(onPropertyChange as any)({
									boxRadiusLinked: true,
									boxColor: "#000000",
									boxOpacity: 0.8,
									boxPaddingX: 16,
									boxPaddingY: 8,
									boxRadius: 8,
									boxRadiusTL: 8,
									boxRadiusTR: 8,
									boxRadiusBL: 8,
									boxRadiusBR: 8,
									boxBlur: 0,
									boxBorderWidth: 0,
									boxBorderColor: "#ffffff",
									boxShadow2: { enabled: false, color: "#000000", x: 0, y: 2, blur: 8, opacity: 0.5 },
									boxStyle: "solid",
								});
							}}
							className="w-full text-[10px] text-muted-foreground hover:text-white py-1 px-2 rounded hover:bg-white/5 transition-colors"
						>
							Reset to defaults
						</button>
					</div>
				</div>
			)}
		</div>
	);
};

export default BackgroundSection;
