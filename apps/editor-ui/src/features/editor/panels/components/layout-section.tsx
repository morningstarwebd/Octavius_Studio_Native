"use client";

import PanelSwitch from "./panel-switch";
import { ChevronDown, ChevronRight } from "lucide-react";
import React, { useState } from "react";
import { SliderInputRow } from "./slider-input-row";

interface LayoutSectionProps {
	details: Record<string, any>;
	onPropertyChange: (property: string, value: any) => void;
	selection?: { type: string; wordIndices: number[] };
}

type LayoutMode = "straight" | "break";
type BreakMode = "splash" | "centre";

/**
 * Layout section.
 *
 * Controls the caption's overall layout:
 *   - Layout Mode  : Straight (default sentence flow) or Break (power
 *                    word centered, regular words split above/below).
 *   - Break Mode   : Splash (offset upper/lower lines) or Centre
 *                    (all three lines center aligned).
 *   - Isolate      : keep the power word on its own line in Break mode.
 *   - Balance      : balance regular words equally above/below the
 *                    power word when possible.
 *
 * Writes to `details.wordBehavior` which the renderer reads.
 */
export const LayoutSection: React.FC<LayoutSectionProps> = ({
	details,
	onPropertyChange,
	selection,
}) => {
	const [isOpen, setIsOpen] = useState(true);

	const wb = (details.wordBehavior as Record<string, any>) ?? {};
	const layoutMode: LayoutMode = (wb.layoutMode as LayoutMode) ??
		(wb.mode === "break" ? "break" : "straight");
	const breakMode: BreakMode = (wb.breakMode as BreakMode) ?? "centre";
	const isolate = wb.isolatePower !== false;
	const balance = wb.balance !== false;
	const breakRowScale = typeof wb.breakRowScale === "number" ? wb.breakRowScale : 0.6;

	const words = (details.words as Array<{ word: string; start: number; end: number; is_power?: boolean; is_keyword?: boolean }>) ?? [];

	const writeBehavior = (patch: Record<string, any>) => {
		const next = { ...wb, ...patch };
		if (patch.layoutMode) {
			next.mode = patch.layoutMode === "break" ? "break" : "straight";
		}
		onPropertyChange("wordBehavior", next);
	};

	const hasWordSelection = selection && selection.type !== "caption" && selection.wordIndices.length > 0;
	const selectedWordIndex = hasWordSelection ? selection!.wordIndices[0] : -1;
	const selectedWord = selectedWordIndex >= 0 ? words[selectedWordIndex] : undefined;
	const isSelectedPower = selectedWord?.is_power === true;

	const togglePowerWord = () => {
		if (selectedWordIndex < 0 || selectedWordIndex >= words.length) return;
		const updated = words.map((w, i) =>
			i === selectedWordIndex ? { ...w, is_power: !w.is_power } : w,
		);
		onPropertyChange("words", updated);
	};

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
				<span className="truncate">Layout</span>
			</button>
			{isOpen && (
				<div className="pb-1 px-1.5">
					<div className="flex items-center gap-1 py-0.5 hover:bg-white/5 rounded group">
						<span className="text-[10px] text-muted-foreground w-12 flex-none truncate">
							Mode
						</span>
						<div className="flex-1 min-w-0">
							<select
								value={layoutMode}
								onChange={(e) =>
									writeBehavior({ layoutMode: e.target.value as LayoutMode })
								}
								className="h-6 w-full text-[10px] bg-zinc-900 border border-border/40 rounded px-1"
							>
								<option value="straight">Straight</option>
								<option value="break">Break</option>
							</select>
						</div>
					</div>

					{hasWordSelection && (
						<div className="flex items-center gap-1 py-0.5 hover:bg-white/5 rounded group">
							<span className="text-[10px] text-muted-foreground w-12 flex-none truncate">
								Power
							</span>
							<div className="flex-1 min-w-0 flex items-center gap-1">
								<span className="text-[10px] text-zinc-300 truncate flex-1 min-w-0">
									{selectedWord?.word ?? ""}
								</span>
								<button
									type="button"
									onClick={togglePowerWord}
									className={
										"h-5 px-2 rounded-sm text-[9px] transition-colors flex-none " +
										(isSelectedPower
											? "bg-amber-500/20 text-amber-400 border border-amber-500/30"
											: "bg-white/5 text-zinc-400 border border-white/10 hover:bg-white/10")
									}
								>
									{isSelectedPower ? "Power ?" : "Set Power"}
								</button>
							</div>
						</div>
					)}

					{layoutMode === "break" && (
						<>
							<div className="flex items-center gap-1 py-0.5 hover:bg-white/5 rounded group">
								<span className="text-[10px] text-muted-foreground w-12 flex-none truncate">
									Break
								</span>
								<div className="flex-1 min-w-0">
									<select
										value={breakMode}
										onChange={(e) =>
											writeBehavior({ breakMode: e.target.value as BreakMode })
										}
										className="h-6 w-full text-[10px] bg-zinc-900 border border-border/40 rounded px-1"
									>
										<option value="centre">Centre</option>
										<option value="splash">Splash</option>
									</select>
								</div>
							</div>

							<div className="flex items-center justify-between px-1.5 py-0.5">
								<span className="text-[10px] text-muted-foreground">
									Isolate Power Word
								</span>
								<PanelSwitch
									checked={isolate}
									onCheckedChange={(v) => writeBehavior({ isolatePower: v })}
								/>
							</div>

							<div className="flex items-center justify-between px-1.5 py-0.5">
								<span className="text-[10px] text-muted-foreground">
									Balance Lines
								</span>
								<PanelSwitch
									checked={balance}
									onCheckedChange={(v) => writeBehavior({ balance: v })}
								/>
							</div>

							<div className="py-0.5">
								<SliderInputRow
									label="Power Size"
									value={Math.round(breakRowScale * 100)}
									min={40}
									max={100}
									step={1}
									unit="%"
									defaultValue={60}
									onChange={(v) => writeBehavior({ breakRowScale: v / 100 })}
									onReset={() => writeBehavior({ breakRowScale: 0.6 })}
								/>
							</div>
						</>
					)}
				</div>
			)}
		</div>
	);
};

export default LayoutSection;
