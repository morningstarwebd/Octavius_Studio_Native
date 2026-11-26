import type { CaptionTemplate } from "./caption-template-types";
import { motionCaptionTemplates } from "./caption-templates-motion";

export const baseTemplates: CaptionTemplate[] = [
	// ────────────────────────────────────────────────────────────────────
	// NEON
	// ────────────────────────────────────────────────────────────────────
	{
		id: "kalakar-glow",
		name: "Kalakar Glow",
		category: "neon",
		typography: {
			fontFamily: "Bebas Neue",
			fontWeight: 400,
			fontSize: 96,
			textTransform: "uppercase",
			lineHeight: 1,
		},
		colors: { text: "#FFFFFF", highlight: "#C8FF00", glow: "#C8FF00" },
		effects: { glow: { radius: 28, color: "#C8FF00", intensity: 1.4 } },
		wordBehavior: { mode: "keywordHighlight", activeWordColor: "#C8FF00", layoutMode: "break", breakMode: "centre", breakRowScale: 0.6 },
		animation: { entry: "slideUpImpact", durationMs: 260 },
	},
	{
		id: "kalakar",
		name: "Kalakar",
		category: "neon",
		typography: {
			fontFamily: "Bebas Neue",
			fontWeight: 400,
			fontSize: 96,
			textTransform: "uppercase",
			lineHeight: 1,
		},
		colors: { text: "#FFFFFF", highlight: "#C8FF00" },
		effects: { glow: { radius: 12, color: "#C8FF00", intensity: 0.6 } },
		wordBehavior: { mode: "keywordHighlight", activeWordColor: "#C8FF00", layoutMode: "break", breakMode: "centre", breakRowScale: 0.6 },
		animation: { entry: "fadeIn", durationMs: 160 },
	},
	{
		id: "deep-glow",
		name: "Deep Glow",
		category: "neon",
		typography: {
			fontFamily: "Bebas Neue",
			fontWeight: 400,
			fontSize: 110,
			textTransform: "uppercase",
			lineHeight: 1,
		},
		colors: { text: "#FFFFFF", glow: "#FF00FF" },
		effects: { glow: { radius: 32, color: "#FF00FF", intensity: 1.4 } },
		wordBehavior: { mode: "plain" },
		animation: { entry: "pulseGlow", durationMs: 240 },
	},
	{
		id: "kalakar-word",
		name: "Kalakar Word",
		category: "neon",
		typography: { fontFamily: "Bebas Neue", fontWeight: 400, fontSize: 88, lineHeight: 1, textTransform: "uppercase" },
		colors: { text: "#FFFFFF" },
		wordBehavior: { mode: "blurInactive", inactiveWordOpacity: 0.3, layoutMode: "break", breakMode: "centre", breakRowScale: 0.55 },
		effects: { blur: { amount: 4 } },
		animation: { entry: "wordReveal", durationMs: 360, perWordStaggerMs: 90 },
	},

	// ────────────────────────────────────────────────────────────────────
	// BOLD
	// ────────────────────────────────────────────────────────────────────
	{
		id: "kalakar-shadow",
		name: "Kalakar Shadow",
		category: "bold",
		typography: {
			fontFamily: "Bebas Neue",
			fontWeight: 400,
			fontSize: 96,
			textTransform: "uppercase",
			lineHeight: 1,
		},
		colors: { text: "#FFFFFF", highlight: "#FE9C03" },
		effects: { shadow: { x: 5, y: 5, blur: 0, color: "#000000" } },
		wordBehavior: { mode: "keywordHighlight", activeWordColor: "#FE9C03", layoutMode: "break", breakMode: "centre", breakRowScale: 0.6 },
		animation: { entry: "slideUp", durationMs: 180 },
	},
	{
		id: "hormozi-style",
		name: "Hormozi Style",
		category: "bold",
		typography: {
			fontFamily: "Bebas Neue",
			fontWeight: 400,
			fontSize: 120,
			textTransform: "uppercase",
			lineHeight: 1,
		},
		colors: { text: "#97DE25" },
		effects: {
			shadow: { x: 12, y: 12, blur: 4, color: "rgba(0,0,0,0.95)" },
			stroke: { width: 0.025, color: "#000000" },
		},
		wordBehavior: { mode: "plain" },
		animation: { entry: "bounce", durationMs: 220 },
	},
	{
		id: "double-trouble",
		name: "Double Trouble",
		category: "bold",
		typography: { fontFamily: "Bebas Neue", fontWeight: 400, fontSize: 84, lineHeight: 1, textTransform: "uppercase" },
		layout: { align: "center", lineGap: 0.3, borderRadius: 12, containerPaddingX: 22, containerPaddingY: 12 },
		colors: { text: "#FFFFFF", background: "#000000" },
		wordBehavior: { mode: "doubleLine" },
		animation: {
			entry: "staggeredLineReveal",
			durationMs: 320,
			perWordStaggerMs: 60,
		},
	},
	{
		id: "devin-jatho",
		name: "Devin Jatho",
		category: "bold",
		typography: {
			fontFamily: "Bebas Neue",
			fontWeight: 400,
			fontSize: 120,
			textTransform: "uppercase",
			lineHeight: 1,
		},
		colors: { text: "#A34EFF" },
		effects: { shadow: { x: 6, y: 6, blur: 22, color: "rgba(0,0,0,0.75)" } },
		wordBehavior: { mode: "plain" },
		animation: { entry: "scalePop", durationMs: 200 },
	},
	{
		id: "black-punch",
		name: "Black Punch",
		category: "bold",
		typography: {
			fontFamily: "Luckiest Guy",
			fontWeight: 400,
			fontSize: 120,
			textTransform: "uppercase",
			lineHeight: 1,
		},
		colors: { text: "#000000" },
		effects: {
			stroke: { width: 0.05, color: "rgba(220,220,220,1)" },
			shadow: { x: 3, y: 3, blur: 14, color: "rgba(0,0,0,0.7)" },
		},
		wordBehavior: { mode: "plain" },
		animation: { entry: "scalePop", durationMs: 200 },
	},
	{
		id: "tabahi",
		name: "Tabahi",
		category: "bold",
		typography: {
			fontFamily: "Luckiest Guy",
			fontWeight: 400,
			fontSize: 120,
			textTransform: "uppercase",
			fontStyle: "italic",
			lineHeight: 1,
		},
		colors: { text: "#FFFFFF" },
		effects: {
			stroke: { width: 0.04, color: "#000000" },
			shadow: { x: 2, y: 2, blur: 0, color: "#000000" },
		},
		wordBehavior: { mode: "plain" },
		animation: { entry: "bounce", durationMs: 200 },
	},
	{
		id: "seedha-saadha",
		name: "Seedha Saadha",
		category: "bold",
		typography: {
			fontFamily: "Luckiest Guy",
			fontWeight: 400,
			fontSize: 110,
			textTransform: "uppercase",
			lineHeight: 1,
		},
		colors: { text: "#FFFFFF" },
		effects: {
			stroke: { width: 0.04, color: "#000000" },
			shadow: { x: 5, y: 5, blur: 0, color: "#000000" },
		},
		wordBehavior: { mode: "plain" },
		animation: { entry: "scalePop", durationMs: 200 },
	},
	{
		id: "ziada",
		name: "Ziada",
		category: "bold",
		typography: { fontFamily: "Bebas Neue", fontWeight: 400, fontSize: 76, lineHeight: 1, textTransform: "uppercase" },
		layout: { borderRadius: 14, align: "center", lineGap: 0.25, containerPaddingX: 22, containerPaddingY: 14 },
		colors: { text: "#FFFFFF", background: "#111111" },
		wordBehavior: { mode: "stackedLines" },
		animation: { entry: "scalePop", durationMs: 200, perWordStaggerMs: 80 },
	},
	{
		id: "mota",
		name: "Mota",
		category: "bold",
		typography: {
			fontFamily: "Bebas Neue",
			fontWeight: 400,
			fontSize: 96,
			textTransform: "uppercase",
			lineHeight: 1,
		},
		colors: { text: "#FFFFFF", highlight: "#7CFF00" },
		wordBehavior: { mode: "keywordHighlight", activeWordColor: "#7CFF00" },
		animation: { entry: "karaoke", durationMs: 120 },
	},

	// ────────────────────────────────────────────────────────────────────
	// MINIMAL
	// ────────────────────────────────────────────────────────────────────
	{
		id: "ali-abdaal",
		name: "Ali Abdaal",
		category: "minimal",
		typography: { fontFamily: "Poppins", fontWeight: 700, fontSize: 72, lineHeight: 1.2 },
		layout: {
			borderRadius: 8,
			containerPaddingX: 20,
			containerPaddingY: 12,
			align: "center",
		},
		colors: {
			text: "#000000",
			background: "#FFFFFF",
		},
		wordBehavior: { mode: "splitBlocks" },
		animation: { entry: "fadeIn", durationMs: 180 },
	},
	{
		id: "clean-motion",
		name: "Clean Motion",
		category: "minimal",
		typography: { fontFamily: "Inter", fontWeight: 400, fontSize: 64, lineHeight: 1.2 },
		colors: { text: "#FFFFFF" },
		wordBehavior: { mode: "plain" },
		animation: { entry: "fadeIn", durationMs: 150 },
	},
	{
		id: "clean-glow-style",
		name: "Clean Glow Style",
		category: "minimal",
		typography: { fontFamily: "Inter", fontWeight: 400, fontSize: 64, lineHeight: 1.2 },
		colors: { text: "#FFFFFF", glow: "#FFFFFF" },
		effects: { glow: { radius: 14, color: "#FFFFFF", intensity: 0.9 } },
		wordBehavior: { mode: "plain" },
		animation: { entry: "fadeIn", durationMs: 150 },
	},
	{
		id: "kalakar-clean",
		name: "Kalakar Clean",
		category: "minimal",
		typography: { fontFamily: "Inter", fontWeight: 400, fontSize: 64, lineHeight: 1.2 },
		colors: { text: "#FFFFFF" },
		effects: { shadow: { x: 1, y: 1, blur: 2, color: "rgba(0,0,0,0.3)" } },
		wordBehavior: { mode: "plain" },
		animation: { entry: "fadeIn", durationMs: 140 },
	},
	{
		id: "search-bar",
		name: "Search Bar",
		category: "minimal",
		typography: {
			fontFamily: "Bebas Neue",
			fontWeight: 400,
			fontSize: 76,
			textTransform: "uppercase",
			lineHeight: 1,
		},
		layout: { borderRadius: 16, align: "center" },
		colors: { text: "#FFFFFF", background: "#000000" },
		wordBehavior: { mode: "plain" },
		animation: { entry: "fadeIn", durationMs: 140 },
	},
	{
		id: "dull",
		name: "Dull",
		category: "minimal",
		typography: {
			fontFamily: "Lobster",
			fontWeight: 400,
			fontSize: 80,
			lineHeight: 1.2,
		},
		colors: { text: "#FFFFFF" },
		wordBehavior: { mode: "plain" },
		effects: {
			stroke: { width: 0.04, color: "#000000" },
			shadow: { x: 3, y: 3, blur: 0, color: "rgba(0,0,0,0.6)" },
		},
		animation: { entry: "wordReveal", durationMs: 220, perWordStaggerMs: 60 },
	},

	// ────────────────────────────────────────────────────────────────────
	// VIRAL
	// ────────────────────────────────────────────────────────────────────
	{
		id: "bubble-style",
		name: "Bubble Style",
		category: "viral",
		typography: {
			fontFamily: "Bebas Neue",
			fontWeight: 400,
			fontSize: 96,
			lineHeight: 1,
		},
		colors: { text: "#FFFFFF", highlight: "#48A680" },
		wordBehavior: {
			mode: "bubbleHighlight",
			activeWordColor: "#FFFFFF",
			highlightBackground: "#48A680",
		},
		animation: { entry: "scalePop", durationMs: 170 },
	},
	{
		id: "editing-skool",
		name: "Editing Skool",
		category: "viral",
		typography: { fontFamily: "Bebas Neue", fontWeight: 400, fontSize: 96, lineHeight: 1, textTransform: "uppercase" },
		colors: { text: "#FFFFFF", highlight: "#F48601", background: "#F48601" },
		wordBehavior: {
			mode: "singleWordPunch",
			activeWordColor: "#FFFFFF",
			highlightBackground: "#F48601",
		},
		animation: { entry: "scalePop", durationMs: 160 },
	},
	{
		id: "mr-beast-style-1",
		name: "Mr Beast Style 1",
		category: "viral",
		typography: {
			fontFamily: "Luckiest Guy",
			fontWeight: 400,
			fontSize: 120,
			textTransform: "uppercase",
			lineHeight: 1,
		},
		colors: { text: "#FFFFFF" },
		effects: {
			stroke: { width: 0.05, color: "#000000" },
			shadow: { x: 2, y: 2, blur: 0, color: "#000000" },
		},
		wordBehavior: { mode: "plain" },
		animation: { entry: "scalePop", durationMs: 220 },
	},
	{
		id: "mr-beast-style-2",
		name: "Mr Beast Style 2",
		category: "viral",
		typography: { fontFamily: "Bebas Neue", fontWeight: 400, fontSize: 108, lineHeight: 1, textTransform: "uppercase" },
		colors: { text: "#FFD700" },
		effects: { stroke: { width: 0.025, color: "rgba(0,0,0,1)" }, shadow: { x: 2, y: 4, blur: 0, color: "rgba(0,0,0,0.95)" } },
		wordBehavior: { mode: "plain" },
		animation: { entry: "bounce", durationMs: 200 },
	},
	{
		id: "highlighted-word",
		name: "Highlighted Word",
		category: "viral",
		typography: { fontFamily: "Bebas Neue", fontWeight: 400, fontSize: 88, lineHeight: 1 },
		colors: { text: "#FFFFFF", highlight: "#F5A623" },
		wordBehavior: { mode: "keywordHighlight", activeWordColor: "#F5A623" },
		animation: { entry: "karaoke", durationMs: 120 },
	},
	{
		id: "top-up",
		name: "Top Up",
		category: "viral",
		typography: { fontFamily: "Bebas Neue", fontWeight: 400, fontSize: 88, lineHeight: 1 },
		colors: { text: "#FFFFFF", highlight: "#FFD54A" },
		wordBehavior: { mode: "keywordHighlight", activeWordColor: "#FFD54A" },
		animation: { entry: "karaoke", durationMs: 120 },
	},
	{
		id: "zero-gravity",
		name: "Zero Gravity",
		category: "viral",
		typography: { fontFamily: "Bebas Neue", fontWeight: 400, fontSize: 88, lineHeight: 1.2 },
		layout: { align: "center", borderRadius: 999, containerPaddingX: 28, containerPaddingY: 18 },
		colors: { text: "#FFFFFF", background: "#E53268" },
		wordBehavior: { mode: "stackedLines" },
		animation: { entry: "staggeredLineReveal", durationMs: 240, perWordStaggerMs: 70 },
	},
	{
		id: "delhi",
		name: "Delhi",
		category: "cinematic",
		typography: {
			fontFamily: "Inter",
			fontWeight: 400,
			fontSize: 64,
			lineHeight: 1.2,
		},
		colors: { text: "#AAAAAA", highlight: "#FFFFFF" },
		effects: { glow: { radius: 20, color: "#FFFFFF", intensity: 0.7 } },
		wordBehavior: { mode: "keywordHighlight", activeWordColor: "#FFFFFF" },
		animation: { entry: "fadeIn", durationMs: 200 },
	},

	// ────────────────────────────────────────────────────────────────────
	// CREATOR
	// ────────────────────────────────────────────────────────────────────
	{
		id: "iman-gadzhi",
		name: "Iman Gadzhi",
		category: "creator",
		typography: { fontFamily: "Poppins", fontWeight: 700, fontSize: 84, lineHeight: 1.15 },
		colors: { text: "#FFFFFF" },
		wordBehavior: { mode: "plain" },
		animation: { entry: "fadeIn", durationMs: 180 },
	},

	// ────────────────────────────────────────────────────────────────────
	// RETRO
	// ────────────────────────────────────────────────────────────────────
	{
		id: "pixelated-word",
		name: "Pixelated Word",
		category: "retro",
		typography: {
			fontFamily: "VT323",
			fontWeight: 400,
			fontSize: 88,
			textTransform: "uppercase",
			lineHeight: 1,
		},
		colors: { text: "#FFFFFF" },
		wordBehavior: { mode: "retroPixel" },
		animation: { entry: "typeIn", durationMs: 120 },
	},

	// ────────────────────────────────────────────────────────────────────
	// GLASS
	// ────────────────────────────────────────────────────────────────────
	{
		id: "liquid-glass",
		name: "Liquid Glass",
		category: "glass",
		typography: { fontFamily: "Poppins", fontWeight: 300, fontSize: 64, lineHeight: 1.2 },
		layout: { borderRadius: 72, align: "center" },
		colors: { text: "#FFFFFF", secondary: "#918B7C" },
		effects: { backdropBlur: 10 },
		wordBehavior: { mode: "glass" },
		animation: { entry: "fadeIn", durationMs: 150 },
	},
];

export const DEFAULT_TEMPLATE_ID = "clean-motion";

export const CATEGORY_LABELS: Record<string, string> = {
	neon: "Neon",
	bold: "Bold",
	minimal: "Minimal",
	cinematic: "Cinematic",
	viral: "Viral",
	creator: "Creator",
	retro: "Retro",
	glass: "Glass",
};

export const CATEGORY_ORDER = [
	"viral",
	"bold",
	"neon",
	"minimal",
	"cinematic",
	"creator",
	"retro",
	"glass",
] as const;

// The original 30 curated presets plus the 455 reconstructed motion presets.
export const templates: CaptionTemplate[] = [
	...baseTemplates,
	...motionCaptionTemplates,
];

export const TEMPLATE_MAP: Record<string, CaptionTemplate> = Object.fromEntries(
	templates.map((t) => [t.id, t]),
);

export function getTemplate(id: string): CaptionTemplate {
	return TEMPLATE_MAP[id] ?? TEMPLATE_MAP[DEFAULT_TEMPLATE_ID];
}
