"use client";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Slider } from "@/components/ui/slider";
import {
	Popover,
	PopoverContent,
	PopoverTrigger,
} from "@/components/ui/popover";
import { Textarea } from "@/components/ui/textarea";
import {
	ChevronDown,
	ChevronRight,
	Minus,
	Plus,
	Search,
} from "lucide-react";
import React, { useMemo, useState } from "react";
import { FONT_CATEGORIES, FONT_DEFINITIONS } from "../../data/font-definitions";
import { retokenizeCaptionText } from "../utils/caption-text";
import { useFontLibrary } from "../../store/use-font-library";
import { loadFonts } from "../../utils/fonts";

interface QuickStyle {
	label: string;
	color: string;
	backgroundColor?: string;
	fontWeight?: string;
	textTransform?: string;
	borderWidth?: number;
	borderColor?: string;
}

const QUICK_STYLES: QuickStyle[] = [
	{
		label: "Title",
		color: "#ffffff",
		fontWeight: "bold",
		textTransform: "uppercase",
	},
	{
		label: "Heading",
		color: "#ffffff",
		fontWeight: "bold",
	},
	{
		label: "Subtitle",
		color: "#aaaaaa",
		fontWeight: "500",
	},
	{
		label: "Body",
		color: "#ffffff",
		fontWeight: "400",
	},
	{
		label: "Impact",
		color: "#ffffff",
		fontWeight: "900",
		textTransform: "uppercase",
	},
	{
		label: "Elegant",
		color: "#d4af37",
		fontWeight: "300",
	},
	{
		label: "Bold White",
		color: "#ffffff",
		fontWeight: "bold",
	},
	{
		label: "Uppercase",
		color: "#ffffff",
		textTransform: "uppercase",
		fontWeight: "bold",
	},
	{
		label: "Glow Border",
		color: "#00ffff",
		borderWidth: 2,
		borderColor: "#00ffff",
	},
	{
		label: "Yellow Highlight",
		color: "#000000",
		backgroundColor: "#ffde00",
		fontWeight: "bold",
	},
	{
		label: "Red Border",
		color: "#ffffff",
		borderWidth: 4,
		borderColor: "#ff3333",
	},
];

interface TextSectionProps {
	clipId: string;
	details: Record<string, any>;
	onPropertyChange: (property: string, value: any) => void;
	showQuickStyles?: boolean;
	beforeContent?: React.ReactNode;
}

export const TextSection: React.FC<TextSectionProps> = ({
	details,
	onPropertyChange,
	showQuickStyles = true,
	beforeContent,
}) => {
	const [isOpen, setIsOpen] = useState(true);
	const {
		favorites,
		recentlyUsed,
		activeCategory,
		searchQuery,
		toggleFavorite,
		addToRecentlyUsed,
		setActiveCategory,
		setSearchQuery,
		isFavorite,
	} = useFontLibrary();
	const [fontPickerOpen, setFontPickerOpen] = useState(false);

	const applyQuickStyle = async (style: QuickStyle) => {
		// Canonical mapping (mirrors floating-controls/text-preset-picker.tsx
		// applyPreset): background goes to the box* model, borders go to
		// effects.stroke layers, and the legacy carriers are neutralized.
		// The old implementation wrote raw backgroundColor / borderWidth /
		// borderColor — no panel control reads those, and export interprets
		// them differently than Preview, so styles never fully mapped the
		// controls they represent.
		const updates: Record<string, any> = {
			color: style.color ?? "#ffffff",
			fontWeight: style.fontWeight ?? "400",
			textTransform: style.textTransform ?? "none",
		};
		const bg = style.backgroundColor;
		const hasBg = !!bg && bg !== "transparent";
		updates.boxBackgroundEnabled = hasBg;
		updates.boxColor = hasBg ? bg : "transparent";
		updates.boxOpacity = 1;
		updates.boxStyle = "solid";
		const radius =
			typeof details.boxRadius === "number" ? details.boxRadius : 8;
		updates.boxRadiusLinked = true;
		updates.boxRadius = radius;
		updates.boxRadiusTL = radius;
		updates.boxRadiusTR = radius;
		updates.boxRadiusBL = radius;
		updates.boxRadiusBR = radius;
		const bw = style.borderWidth ?? 0;
		// Quick styles are mutually exclusive with presets: a preset's
		// shadow/glow must not ghost under a new style (users report
		// "doubled" when preset shadow leaks). Reset to a clean slate
		// that contains ONLY what the style defines (stroke). Shadow,
		// glow and outline are explicitly disabled so the result is
		// exactly the style, not style+preset.
		updates.effects = {
			stroke:
				bw > 0
					? {
							enabled: true,
							layers: [
								{
									color: style.borderColor ?? "#000000",
									width: bw,
									opacity: 1,
								},
							],
						}
					: { enabled: false, layers: [] },
			shadow: { enabled: false, layers: [] },
			glow: { enabled: false, layers: [] },
			outline: { enabled: false, layers: [] },
		};
		// Neutralize legacy carriers so stale values can't double-apply.
		updates.backgroundColor = "transparent";
		updates.borderWidth = 0;
		updates.borderColor = "transparent";
		for (const [key, value] of Object.entries(updates)) {
			onPropertyChange(key, value);
		}
	};

	const fontFamily = details.fontFamily || "Inter Variable";
	const fontSize = details.fontSize || 120;
	const text = details.text ?? "Heading and some body";
	const fontWeight = String(details.fontWeight || "400");
	const fontStyle = details.fontStyle || "normal";

	const filteredFonts = FONT_DEFINITIONS.filter((font) => {
		if (font.source === "unavailable") return false;
		const matchesCategory =
			activeCategory === "all" ||
			(activeCategory === "favorites" && favorites.includes(font.id)) ||
			(activeCategory === "recent" && recentlyUsed.includes(font.id)) ||
			font.category === activeCategory;
		const matchesSearch = font.name
			.toLowerCase()
			.includes(searchQuery.toLowerCase());
		return matchesCategory && matchesSearch;
	});

	const currentFontName = fontFamily || "Inter Variable";

	// Find the active font definition so we can list all of its available
	// faces (e.g. "Thin", "Thin Italic", "Regular", "Black Italic"). The
	// user wants up to 17 entries (9 weights x {regular, italic}).
	const activeFontDef = useMemo(() => {
		const name = currentFontName.toLowerCase();
		return (
			FONT_DEFINITIONS.find(
				(f) => f.name.toLowerCase() === name || f.id === name,
			) || FONT_DEFINITIONS.find((f) => f.id === "inter") || FONT_DEFINITIONS[0]
		);
	}, [currentFontName]);

	// Pretty face label for the dropdown trigger (e.g. "Bold Italic").
	const weightLabel = (w: string) => {
		const wl = w.toLowerCase();
		if (wl === "regular" || wl === "normal") return "Regular";
		if (wl === "medium") return "Medium";
		if (wl === "semibold") return "Semibold";
		if (wl === "extrabold") return "Extrabold";
		if (wl === "black") return "Black";
		if (wl === "thin") return "Thin";
		if (wl === "extralight" || wl === "extra-light") return "Extra Light";
		if (wl === "light") return "Light";
		if (wl === "bold") return "Bold";
		// Numeric weights
		const n = Number.parseInt(wl, 10);
		if (!Number.isNaN(n)) {
			if (n <= 100) return "Thin";
			if (n <= 200) return "Extra Light";
			if (n <= 300) return "Light";
			if (n <= 400) return "Regular";
			if (n <= 500) return "Medium";
			if (n <= 600) return "Semibold";
			if (n <= 700) return "Bold";
			if (n <= 800) return "Extrabold";
			return "Black";
		}
		return w;
	};

	const currentFaceLabel = useMemo(() => {
		const fw = String(fontWeight || "400");
		const fs = String(fontStyle || "normal");
		const base = weightLabel(fw);
		return fs === "italic" ? base + " Italic" : base;
	}, [fontWeight, fontStyle]);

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
				<span className="truncate">Edit</span>
			</button>
		{isOpen && (
			<div className="pb-1 px-1.5">
				{/* Before Content (e.g., Caption Preview) */}
				{beforeContent}

				{/* Text Content */}
				<div className="flex flex-col gap-1.5 py-1 hover:bg-white/5 rounded group">
					<span className="text-[10px] text-muted-foreground truncate">
						Text Box
					</span>
					<Textarea
						value={text}
						onChange={(e) => {
							const newText = e.target.value;

							const prevWords = (details.words as { word: string; start: number; end: number }[] | undefined) ?? [];

							// Use the shared retokenize helper so Enter creates a real
							// line break that the renderer can split on. The helper
							// preserves timestamps from the previous words array.
							// Write text + words + lineBreaks in a single update so
							// the textarea reflects the new content (otherwise it
							// would appear stuck on the old value).
							const { words, lineBreaks } = retokenizeCaptionText(newText, prevWords);
							onPropertyChange("text", newText);
							onPropertyChange("words", words);
							onPropertyChange("lineBreaks", lineBreaks);
						}}
						className="min-h-[92px] text-[11px] px-2 py-1.5 resize-none leading-4"
						placeholder="Enter text"
					/>
					</div>

					{/* Font Family */}
					<div className="flex items-center gap-1 py-0.5 hover:bg-white/5 rounded group">
						<span className="text-[10px] text-muted-foreground w-12 flex-none truncate">
							Font
						</span>
						<div className="flex-1 min-w-0">
							<Popover open={fontPickerOpen} onOpenChange={setFontPickerOpen}>
								<PopoverTrigger asChild>
									<Button
										variant="secondary"
										className="flex h-6 w-full items-center justify-between text-[10px] px-2"
									>
										<span className="truncate">{currentFontName}</span>
										<ChevronDown className="w-2 h-2 text-muted-foreground" />
									</Button>
								</PopoverTrigger>
								<PopoverContent
									className="z-[300] w-64 p-0"
									side="bottom"
									align="start"
								>
									<div className="p-2 border-b border-border/30">
										<div className="relative">
											<Search className="absolute left-2 top-1/2 -translate-y-1/2 w-3 h-3 text-muted-foreground" />
											<Input
												placeholder="Search fonts..."
												value={searchQuery}
												onChange={(e) => setSearchQuery(e.target.value)}
												className="h-6 text-[10px] pl-6"
											/>
										</div>
										<div className="flex gap-1 mt-2 overflow-x-auto no-scrollbar">
											{FONT_CATEGORIES.map((cat) => (
												<Button
													key={cat.id}
													variant={
														activeCategory === cat.id ? "secondary" : "ghost"
													}
													size="sm"
													className="h-5 px-2 text-[9px] flex-none"
													onClick={() => setActiveCategory(cat.id)}
												>
													{cat.name}
												</Button>
											))}
										</div>
									</div>
									<div className="max-h-[320px] overflow-y-auto">
										{filteredFonts.map((font) => (
											<div
												key={font.id}
												className="flex items-center gap-2 px-2 py-1 hover:bg-zinc-800/50 cursor-pointer"
												onClick={async () => {
													if (font.url) {
														await loadFonts([
															{ family: font.name, url: font.url },
														]);
													}
													onPropertyChange("fontFamily", font.name);
													if (font.url) onPropertyChange("fontUrl", font.url);
													addToRecentlyUsed(font.id);
													setFontPickerOpen(false);
												}}
											>
											<div
												className="w-[72px] h-8 rounded flex items-center justify-center text-[10px] font-bold text-white bg-zinc-700 overflow-hidden flex-none"
												title={font.name}
												style={{ fontFamily: font.name }}
											>
												AaBbCcDd
											</div>
												<div className="flex min-w-0 flex-1 flex-col">
													<span
														className="text-[11px] truncate"
														style={{ fontFamily: font.name }}
													>
														{font.name}
													</span>
													<span className="text-[8px] text-muted-foreground truncate">
														{font.category}
													</span>
												</div>
												<button
													type="button"
													onClick={(e) => {
														e.stopPropagation();
														toggleFavorite(font.id);
													}}
													className="text-muted-foreground hover:text-yellow-400 text-[10px]"
												>
													{isFavorite(font.id) ? "★" : "☆"}
												</button>
											</div>
										))}
									</div>
								</PopoverContent>
							</Popover>
						</div>
					</div>

					{/* Font Weight */}
					<div className="flex items-center gap-1 py-0.5 hover:bg-white/5 rounded group">
						<span className="text-[10px] text-muted-foreground w-12 flex-none truncate">
							Weight
						</span>
						<div className="flex-1 min-w-0">
							<Popover>
								<PopoverTrigger asChild>
									<Button
										variant="secondary"
										className="flex h-6 w-full items-center justify-between text-[10px] px-2"
									>
										<span className="truncate">{fontWeight}</span>
										<ChevronDown className="w-2 h-2 text-muted-foreground" />
									</Button>
								</PopoverTrigger>
								<PopoverContent
									className="z-[300] w-28 p-0"
									side="bottom"
									align="start"
								>
									{[
										"100",
										"200",
										"300",
										"400",
										"500",
										"600",
										"700",
										"800",
										"900",
									].map((weight) => (
										<div
											key={weight}
											onClick={() => onPropertyChange("fontWeight", weight)}
											className="flex h-6 cursor-pointer items-center px-2 text-[10px] text-zinc-200 hover:bg-zinc-800/50"
											style={{ fontWeight: weight }}
										>
											{weight}
										</div>
									))}
								</PopoverContent>
							</Popover>
						</div>
					</div>

					{/* Font Face */}
					<div className="flex items-center gap-1 py-0.5 hover:bg-white/5 rounded group">
						<span className="text-[10px] text-muted-foreground w-12 flex-none truncate">
							Face
						</span>
						<div className="flex-1 min-w-0">
							<Popover>
								<PopoverTrigger asChild>
									<Button
										variant="secondary"
										className="flex h-6 w-full items-center justify-between text-[10px] px-2"
									>
										<span className="truncate">{currentFaceLabel}</span>
										<ChevronDown className="w-2 h-2 text-muted-foreground" />
									</Button>
								</PopoverTrigger>
								<PopoverContent
									className="z-[300] w-44 p-0 max-h-72 overflow-y-auto"
									side="bottom"
									align="start"
								>
									{(activeFontDef?.weights ?? ["400"]).flatMap((w) => {
										const base = weightLabel(w);
										const regularEntry = (
											<div
												key={base}
												onClick={() => {
													onPropertyChange("fontWeight", w);
													onPropertyChange("fontStyle", "normal");
												}}
												className={
													"flex h-6 cursor-pointer items-center px-2 text-[10px] text-zinc-200 hover:bg-zinc-800/50 justify-between " +
													(String(fontWeight) === w && fontStyle === "normal"
														? "bg-emerald-500/15 text-emerald-300"
														: "")
												}
												style={{ fontWeight: w }}
											>
													<span>{base}</span>
													{String(fontWeight) === w && fontStyle === "normal" ? (
														<span className="text-emerald-300">✓</span>
													) : null}
											</div>
										);
										if (!activeFontDef?.italic) return [regularEntry];
										const italicEntry = (
											<div
												key={base + " Italic"}
												onClick={() => {
													onPropertyChange("fontWeight", w);
													onPropertyChange("fontStyle", "italic");
												}}
												className={
													"flex h-6 cursor-pointer items-center px-2 text-[10px] text-zinc-200 hover:bg-zinc-800/50 justify-between italic " +
													(String(fontWeight) === w && fontStyle === "italic"
														? "bg-emerald-500/15 text-emerald-300"
														: "")
												}
												style={{ fontWeight: w, fontStyle: "italic" }}
											>
												<span>{base + " Italic"}</span>
													{String(fontWeight) === w && fontStyle === "italic" ? (
														<span className="text-emerald-300">✓</span>
												) : null}
											</div>
										);
										return [regularEntry, italicEntry];
									})}
								</PopoverContent>
							</Popover>
						</div>
					</div>

					{/* Font Size */}
					<div className="flex items-center gap-1 py-0.5 hover:bg-white/5 rounded group">
						<span className="text-[10px] text-muted-foreground w-12 flex-none truncate">
							Size
						</span>
						<div className="flex-1 min-w-0 flex items-center gap-1">
							<Button
								variant="ghost"
								className="h-6 w-7 p-0"
								onClick={() =>
									onPropertyChange(
										"fontSize",
										Math.max(1, Number(fontSize) - 1),
									)
								}
							>
								<Minus className="h-3 w-3" />
							</Button>
							<Input
								type="number"
								value={fontSize}
								onChange={(e) =>
									onPropertyChange("fontSize", Number(e.target.value))
								}
								className="h-6 text-[10px] px-2 text-center"
								min={1}
								max={1000}
							/>
							<Button
								variant="ghost"
								className="h-6 w-7 p-0"
								onClick={() =>
									onPropertyChange("fontSize", Number(fontSize) + 1)
								}
							>
								<Plus className="h-3 w-3" />
							</Button>
						</div>
					</div>
					<div className="flex items-center gap-1 py-0.5">
						<span className="text-[10px] text-muted-foreground w-12 flex-none truncate">
						</span>
						<Slider
							min={8}
							max={200}
							step={1}
							value={[fontSize]}
							onValueChange={([v]) => onPropertyChange("fontSize", v)}
							className="flex-1 h-0.5"
						/>
					</div>

					{/* Quick Styles */}
					{showQuickStyles && (
					<div className="flex items-start gap-1 py-0.5 hover:bg-white/5 rounded group">
						<span className="text-[10px] text-muted-foreground w-12 flex-none truncate pt-1">
							Style
						</span>
						<div className="flex-1 min-w-0 flex flex-wrap gap-1">
							{QUICK_STYLES.map((style) => (
								<button
									type="button"
									key={style.label}
									onClick={() => applyQuickStyle(style)}
									className="h-6 px-2 rounded text-[9px] font-medium border border-border/40 hover:border-white/30 transition-colors"
									style={{
										backgroundColor:
											style.backgroundColor || "rgba(255,255,255,0.08)",
										color: style.color,
										fontWeight: style.fontWeight || "500",
									}}
								>
									{style.label}
								</button>
							))}
						</div>
					</div>
					)}

					</div>
			)}
		</div>
	);
};
