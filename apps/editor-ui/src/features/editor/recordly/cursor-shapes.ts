/**
 * Procedural cursor artwork.
 *
 * The migration deliberately does not ship any upstream cursor SVG. These
 * shapes are original geometry drawn in a 0..100 box, so preview (SVG/canvas)
 * and the native renderer (polygon fill/stroke) can draw identical cursors.
 * Hotspot coordinates are normalised to the same box and follow the platform
 * pointer conventions recorded in the feature parity matrix.
 */

import type { CursorType } from "./types";

export type ShapePoint = [number, number];

export interface CursorPolygon {
	points: ShapePoint[];
}

export interface CursorCircle {
	cx: number;
	cy: number;
	r: number;
}

export interface CursorShape {
	polygons: CursorPolygon[];
	circles: CursorCircle[];
	/** Hotspot normalised to the 0..1 cursor box. */
	hotspot: { x: number; y: number };
	fill: string;
	stroke: string;
	strokeWidth: number;
}

const ARROW: CursorPolygon[] = [
	{
		points: [
			[12, 4],
			[12, 86],
			[34, 64],
			[48, 94],
			[62, 87],
			[49, 58],
			[76, 58],
		],
	},
];

const TEXT: CursorPolygon[] = [
	{
		points: [
			[34, 10],
			[66, 10],
			[66, 20],
			[56, 20],
			[56, 80],
			[66, 80],
			[66, 90],
			[34, 90],
			[34, 80],
			[44, 80],
			[44, 20],
			[34, 20],
		],
	},
];

const POINTER: CursorPolygon[] = [
	{
		points: [
			[36, 6],
			[50, 6],
			[50, 46],
			[60, 42],
			[76, 56],
			[72, 68],
			[54, 58],
			[54, 92],
			[38, 92],
		],
	},
];

const CROSSHAIR: CursorPolygon[] = [
	{
		points: [
			[46, 6],
			[54, 6],
			[54, 42],
			[90, 42],
			[90, 50],
			[54, 50],
			[54, 94],
			[46, 94],
			[46, 50],
			[10, 50],
			[10, 42],
			[46, 42],
		],
	},
];

const OPEN_HAND: CursorPolygon[] = [
	{
		points: [
			[30, 52],
			[70, 52],
			[74, 88],
			[26, 88],
		],
	},
	{
		points: [
			[30, 24],
			[38, 24],
			[38, 56],
			[30, 56],
		],
	},
	{
		points: [
			[42, 14],
			[50, 14],
			[50, 56],
			[42, 56],
		],
	},
	{
		points: [
			[54, 18],
			[62, 18],
			[62, 56],
			[54, 56],
		],
	},
	{
		points: [
			[66, 28],
			[73, 28],
			[73, 56],
			[66, 56],
		],
	},
	{
		points: [
			[20, 60],
			[30, 56],
			[32, 72],
			[22, 76],
		],
	},
];

const CLOSED_HAND: CursorPolygon[] = [
	{
		points: [
			[28, 44],
			[74, 44],
			[76, 86],
			[26, 86],
		],
	},
	{
		points: [
			[30, 34],
			[42, 30],
			[44, 46],
			[30, 48],
		],
	},
	{
		points: [
			[46, 30],
			[58, 30],
			[58, 46],
			[46, 46],
		],
	},
	{
		points: [
			[60, 34],
			[72, 38],
			[70, 48],
			[60, 46],
		],
	},
];

const RESIZE_EW: CursorPolygon[] = [
	{
		points: [
			[8, 50],
			[30, 32],
			[30, 44],
			[70, 44],
			[70, 32],
			[92, 50],
			[70, 68],
			[70, 56],
			[30, 56],
			[30, 68],
		],
	},
];

const RESIZE_NS: CursorPolygon[] = [
	{
		points: [
			[50, 8],
			[68, 30],
			[56, 30],
			[56, 70],
			[68, 70],
			[50, 92],
			[32, 70],
			[44, 70],
			[44, 30],
			[32, 30],
		],
	},
];

const NOT_ALLOWED: CursorPolygon[] = [
	{
		points: [
			[24, 68],
			[68, 24],
			[76, 32],
			[32, 76],
		],
	},
];

const GEOMETRY: Record<CursorType, CursorPolygon[]> = {
	arrow: ARROW,
	text: TEXT,
	pointer: POINTER,
	crosshair: CROSSHAIR,
	"open-hand": OPEN_HAND,
	"closed-hand": CLOSED_HAND,
	"resize-ew": RESIZE_EW,
	"resize-ns": RESIZE_NS,
	"not-allowed": NOT_ALLOWED,
};

type HotspotTable = Record<CursorType, ShapePoint>;

const TAHOE_HOTSPOTS: HotspotTable = {
	arrow: [14, 6],
	text: [50, 44],
	pointer: [37.5, 25],
	crosshair: [50, 50],
	"open-hand": [46.875, 50],
	"closed-hand": [46.875, 50],
	"resize-ew": [50, 50],
	"resize-ns": [50, 49],
	"not-allowed": [23, 0],
};

const MACOS_HOTSPOTS: HotspotTable = {
	arrow: [34, 24],
	text: [50, 50],
	pointer: [39, 26],
	crosshair: [50, 50],
	"open-hand": [50, 50],
	"closed-hand": [50, 50],
	"resize-ew": [50, 50],
	"resize-ns": [50, 50],
	"not-allowed": [23, 0],
};

const WINDOWS_HOTSPOTS: HotspotTable = {
	arrow: [0, 0],
	text: [50, 50],
	pointer: [18.75, 0],
	crosshair: [50, 50],
	"open-hand": [50, 50],
	"closed-hand": [50, 50],
	"resize-ew": [34.375, 12.5],
	"resize-ns": [12.5, 34.375],
	"not-allowed": [25, 25],
};

const CENTER_HOTSPOTS: HotspotTable = {
	arrow: [12, 4],
	text: [50, 50],
	pointer: [36, 6],
	crosshair: [50, 50],
	"open-hand": [50, 50],
	"closed-hand": [50, 50],
	"resize-ew": [50, 50],
	"resize-ns": [50, 50],
	"not-allowed": [50, 50],
};

interface StylePaint {
	hotspots: HotspotTable;
	fill: string;
	stroke: string;
	strokeWidth: number;
	dotOnly?: boolean;
}

const STYLE_PAINT: Record<string, StylePaint> = {
	tahoe: {
		hotspots: TAHOE_HOTSPOTS,
		fill: "#111111",
		stroke: "#FFFFFF",
		strokeWidth: 6,
	},
	"tahoe-inverted": {
		hotspots: TAHOE_HOTSPOTS,
		fill: "#FFFFFF",
		stroke: "#111111",
		strokeWidth: 6,
	},
	macos: {
		hotspots: MACOS_HOTSPOTS,
		fill: "#000000",
		stroke: "#FFFFFF",
		strokeWidth: 5,
	},
	windows11: {
		hotspots: WINDOWS_HOTSPOTS,
		fill: "#FFFFFF",
		stroke: "#111111",
		strokeWidth: 5,
	},
	figma: {
		hotspots: CENTER_HOTSPOTS,
		fill: "#0D99FF",
		stroke: "#FFFFFF",
		strokeWidth: 5,
	},
	dot: {
		hotspots: CENTER_HOTSPOTS,
		fill: "#FFFFFF",
		stroke: "#111111",
		strokeWidth: 4,
		dotOnly: true,
	},
};

export const CURSOR_STYLES: Array<{ id: string; label: string }> = [
	{ id: "tahoe", label: "Tahoe" },
	{ id: "tahoe-inverted", label: "Tahoe Inverted" },
	{ id: "macos", label: "macOS" },
	{ id: "windows11", label: "Windows 11" },
	{ id: "figma", label: "Figma" },
	{ id: "dot", label: "Dot" },
];

export function getCursorShape(style: string, type: CursorType): CursorShape {
	const paint = STYLE_PAINT[style] ?? STYLE_PAINT.tahoe;
	const [hx, hy] = paint.hotspots[type] ?? paint.hotspots.arrow;
	const hotspot = { x: hx / 100, y: hy / 100 };

	if (paint.dotOnly) {
		return {
			polygons: [],
			circles: [{ cx: 50, cy: 50, r: 42 }],
			hotspot,
			fill: paint.fill,
			stroke: paint.stroke,
			strokeWidth: paint.strokeWidth,
		};
	}

	const polygons = GEOMETRY[type] ?? GEOMETRY.arrow;
	const circles = type === "not-allowed" ? [{ cx: 50, cy: 50, r: 38 }] : [];

	return {
		polygons,
		circles,
		hotspot,
		fill: paint.fill,
		stroke: paint.stroke,
		strokeWidth: paint.strokeWidth,
	};
}

/** SVG path for one polygon, used by the browser preview. */
export function polygonToSvgPath(polygon: CursorPolygon): string {
	return `${polygon.points
		.map(([x, y], index) => `${index === 0 ? "M" : "L"}${x} ${y}`)
		.join(" ")} Z`;
}
