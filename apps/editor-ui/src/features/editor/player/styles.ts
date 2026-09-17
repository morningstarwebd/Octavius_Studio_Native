import { buildEffectStyle } from "../utils/video-effects-utils";
import type { Transform } from "../engine/engine-core";

// Apply per-layer opacity to a color string. Accepts #rgb, #rrggbb, rgb(...),
// or rgba(...). Multiplies any existing alpha (like the native fold_layer_rgba)
// so `rgba(0,0,0,0.75)` with layer opacity 0.5 → 0.375, not 0.5. hex/rgb have
// no existing alpha so they become exactly `o`.
function applyOpacityToColor(color: string, opacity: number): string {
	if (opacity === undefined || opacity === null) return color;
	const o = Math.max(0, Math.min(1, Number(opacity)));
	if (color.startsWith("#")) {
		const hex = color.slice(1);
		const expanded =
			hex.length === 3
				? hex
						.split("")
						.map((c) => c + c)
						.join("")
				: hex;
		// #rrggbbaa (8-digit) already carries alpha — fold it.
		if (expanded.length === 8) {
			const r = parseInt(expanded.slice(0, 2), 16);
			const g = parseInt(expanded.slice(2, 4), 16);
			const b = parseInt(expanded.slice(4, 6), 16);
			const aHex = parseInt(expanded.slice(6, 8), 16) / 255;
			return `rgba(${r}, ${g}, ${b}, ${aHex * o})`;
		}
		if (expanded.length !== 6) return color;
		const r = parseInt(expanded.slice(0, 2), 16);
		const g = parseInt(expanded.slice(2, 4), 16);
		const b = parseInt(expanded.slice(4, 6), 16);
		return `rgba(${r}, ${g}, ${b}, ${o})`;
	}
	if (color.startsWith("rgb(")) {
		return color.replace("rgb(", "rgba(").replace(")", `, ${o})`);
	}
	if (color.startsWith("rgba(")) {
		const m = color.match(/rgba\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*,\s*([0-9.]+)\s*\)/);
		if (m) {
			const baseA = parseFloat(m[4]);
			return `rgba(${m[1]}, ${m[2]}, ${m[3]}, ${baseA * o})`;
		}
		return color.replace(/,[\s]*[0-9.]+\)$/, `, ${o})`);
	}
	return color;
}


interface MediaCrop {
	x: number;
	y: number;
	width: number;
	height: number;
}

interface MediaBoxShadow {
	x: number;
	y: number;
	blur: number;
	color: string;
}

/** Details bag consumed by the media/text/container style calculators. */
interface MediaDetails {
	[key: string]: unknown;
	width?: number | string;
	height?: number | string;
	borderRadius?: number | string;
	borderWidth?: number;
	borderColor?: string;
	boxShadow?: MediaBoxShadow;
	crop?: MediaCrop;
	cropLeft?: number;
	cropRight?: number;
	cropTop?: number;
	cropBottom?: number;
	fontSize?: number | string;
	transformOrigin?: string;
	backgroundColor?: string;
	left?: number;
	top?: number;
	rotate?: number;
	scale?: number;
	opacity?: number | string;
	blur?: number;
	brightness?: number;
	contrast?: number;
	saturation?: number;
}

interface IImage {
	type: "image";
	details: MediaDetails;
}

interface IText {
	type: "text";
	details: MediaDetails & {
		textDecoration?: string;
		fontFamily?: string;
		fontWeight?: string | number;
		fontStyle?: string;
		lineHeight?: string | number;
		letterSpacing?: string | number;
		wordSpacing?: string | number;
		wordWrap?: string;
		wordBreak?: string;
		textTransform?: string;
		textAlign?: string;
		color?: string;
		direction?: string;
		writingMode?: string;
		maxWidth?: number | string;
	};
}

interface ITrackItem {
	type: string;
	details: MediaDetails;
	transform?: Partial<Transform>;
}

export const calculateMediaStyles = (
	details: ITrackItem["details"],
	crop?: Partial<MediaCrop>,
	canvasSize?: { width: number; height: number },
): React.CSSProperties => {
	const targetWidth = canvasSize?.width || details.width;
	const targetHeight = canvasSize?.height || details.height;

	// Support both old crop object and new individual crop properties
	let cropLeft = 0;
	let cropTop = 0;
	let cropRight = 0;
	let cropBottom = 0;

	if (
		details.cropLeft !== undefined ||
		details.cropRight !== undefined ||
		details.cropTop !== undefined ||
		details.cropBottom !== undefined
	) {
		// New individual crop properties (percentages)
		cropLeft = Number(details.cropLeft ?? 0);
		cropRight = Number(details.cropRight ?? 0);
		cropTop = Number(details.cropTop ?? 0);
		cropBottom = Number(details.cropBottom ?? 0);
	} else if (crop) {
		// Old crop object format
		const cw = Number(crop.width || targetWidth || 1920);
		const ch = Number(crop.height || targetHeight || 1080);
		cropLeft = crop.x ? (Number(crop.x) / cw) * 100 : 0;
		cropTop = crop.y ? (Number(crop.y) / ch) * 100 : 0;
		cropRight = crop.width ? ((cw - Number(crop.width)) / cw) * 100 : 0;
		cropBottom = crop.height ? ((ch - Number(crop.height)) / ch) * 100 : 0;
	}

	const clipPath = `inset(${cropTop}% ${cropRight}% ${cropBottom}% ${cropLeft}%)`;

	return {
		pointerEvents: "none",
		position: "absolute",
		top: 0,
		left: 0,
		width: targetWidth || "100%",
		height: targetHeight || "100%",
		boxShadow: [
			`0 0 0 ${details.borderWidth}px ${details.borderColor}`,
			details.boxShadow
				? `${details.boxShadow.x}px ${details.boxShadow.y}px ${details.boxShadow.blur}px ${details.boxShadow.color}`
				: "",
		]
			.filter(Boolean)
			.join(", "),
		clipPath,
		overflow: "hidden",
	} as React.CSSProperties;
};

export const calculateTextStyles = (
	details: IText["details"],
): React.CSSProperties => {
	const gradient = details.textGradient as
		| {
				enabled?: boolean;
				type?: string;
				colorA?: string;
				colorB?: string;
				angle?: number;
				gradient?: string;
		  }
		| undefined;
	const glow = details.glow as
		| { enabled?: boolean; color?: string; blur?: number; opacity?: number }
		| undefined;
	const boxShadow = details.boxShadow as
		| { x: number; y: number; blur: number; color: string }
		| undefined;
	const effects = (details as any).effects as
		| {
				shadow?: {
					enabled: boolean;
					layers: Array<{
						x: number;
						y: number;
						blur: number;
						color: string;
						opacity?: number;
						enabled?: boolean;
					}>;
				};
				glow?: {
					enabled: boolean;
					layers: Array<{
						color: string;
						blur: number;
						intensity?: number;
						spread?: number;
						opacity?: number;
						enabled?: boolean;
					}>;
				};
				stroke?: {
					enabled: boolean;
					layers: Array<{
						color: string;
						width: number;
						opacity?: number;
						enabled?: boolean;
					}>;
				};
				outline?: {
					enabled: boolean;
					layers: Array<{
						color: string;
						width: number;
						offset?: number;
						opacity?: number;
						enabled?: boolean;
					}>;
				};
		  }
		| undefined;
	// Structured shadow stack (text shadow + glow layers). Used to build the
	// CSS `text-shadow` string for solid fills, or a `drop-shadow` filter for
	// gradient fills (see below).
	const shadowStack: Array<{ x: number; y: number; blur: number; color: string }> = [];
	if (effects?.shadow?.enabled) {
		for (const l of effects.shadow.layers ?? []) {
			if (l.enabled === false) continue;
			shadowStack.push({
				x: l.x ?? 0,
				y: l.y ?? 0,
				blur: l.blur ?? 0,
				color: applyOpacityToColor(l.color ?? "#000000", l.opacity ?? 0.5),
			});
		}
	} else if (boxShadow) {
		shadowStack.push({
			x: boxShadow.x ?? 0,
			y: boxShadow.y ?? 0,
			blur: boxShadow.blur ?? 0,
			color: boxShadow.color,
		});
	}
	if (effects?.glow?.enabled) {
		for (const l of effects.glow.layers ?? []) {
			if (l.enabled === false) continue;
			const intensity = l.intensity ?? 1;
			// Spread widens the shared radius before the ×0.5 second pass —
			// mirrors the native GlowIR emission.
			const r = l.blur * intensity + ((l as { spread?: number }).spread ?? 0);
			const color = applyOpacityToColor(l.color ?? "#FFFFFF", l.opacity ?? 1);
			shadowStack.push({ x: 0, y: 0, blur: r, color });
			shadowStack.push({ x: 0, y: 0, blur: r * 0.5, color });
		}
	} else if (glow?.enabled) {
		shadowStack.push({
			x: 0,
			y: 0,
			blur: glow.blur ?? 18,
			color: applyOpacityToColor(glow.color ?? "#c4b5fd", glow.opacity ?? 1),
		});
	}
	const textShadows = shadowStack.map(
		(s) => `${s.x}px ${s.y}px ${s.blur}px ${s.color}`,
	);
	const width = Number(details.width) || 600;
	const height = Number(details.height) || Number(details.fontSize) || 120;
	const borderRadius = Number(details.borderRadius) || 0;
	const gradientBackground =
		gradient?.gradient ||
		(gradient?.type === "radial"
			? `radial-gradient(circle, ${gradient.colorA || "#ffffff"}, ${gradient.colorB || "#c4b5fd"})`
			: `linear-gradient(${gradient?.angle ?? 90}deg, ${gradient?.colorA || "#ffffff"}, ${gradient?.colorB || "#c4b5fd"})`);

	// Resolve stroke (effects.stroke.layers first, then legacy borderWidth).
	let strokeColor = "transparent";
	let strokeWidth = 0;
	if (effects?.stroke?.enabled) {
		for (const l of effects.stroke.layers ?? []) {
			if (l.enabled === false) continue;
			strokeColor = applyOpacityToColor(l.color ?? "#000000", l.opacity ?? 1);
			strokeWidth = l.width;
			break;
		}
	} else if ((details.borderWidth as number) > 0) {
		strokeColor = (details.borderColor as string) || "transparent";
		strokeWidth = details.borderWidth as number;
	}

	// Resolve outline (effects.outline.layers).
	let outlineColor = "transparent";
	let outlineWidth = 0;
	if (effects?.outline?.enabled) {
		for (const l of effects.outline.layers ?? []) {
			if (l.enabled === false) continue;
			outlineColor = applyOpacityToColor(l.color ?? "#000000", l.opacity ?? 1);
			outlineWidth = l.width;
			break;
		}
	}

	// Box background (when the caption has the new box model enabled).
	const useBoxBackground = Boolean((details as any).boxBackgroundEnabled);
	const boxColor = (details as any).boxColor as string | undefined;
	const boxStyle = ((details as any).boxStyle as string) ?? "solid";
	const boxOpacity =
		(details as any).boxOpacity !== undefined
			? Number((details as any).boxOpacity)
			: 0.8;
	const boxPadX = ((details as any).boxPaddingX as number) ?? 16;
	const boxPadY = ((details as any).boxPaddingY as number) ?? 8;
	const boxRadius = ((details as any).boxRadius as number) ?? 8;
	const boxRadiusTL = ((details as any).boxRadiusTL as number) ?? boxRadius;
	const boxRadiusTR = ((details as any).boxRadiusTR as number) ?? boxRadius;
	const boxRadiusBL = ((details as any).boxRadiusBL as number) ?? boxRadius;
	const boxRadiusBR = ((details as any).boxRadiusBR as number) ?? boxRadius;
	const boxBlur = ((details as any).boxBlur as number) ?? 0;
	const boxBorderWidth = ((details as any).boxBorderWidth as number) ?? 0;
	const boxBorderColor =
		((details as any).boxBorderColor as string) ?? "#ffffff";
	const boxGradientType = (details as any).boxGradientType as string | undefined;
	const boxGradientColorA = (details as any).boxGradientColorA as string | undefined;
	const boxGradientColorB = (details as any).boxGradientColorB as string | undefined;
	const boxGradientAngle = ((details as any).boxGradientAngle as number) ?? 90;
	const isTransparent = !boxColor || boxColor === "transparent" || boxColor.trim() === "";
	// Solid fill only — gradient/glass handled via backgroundImage/backdropFilter
	const boxRgba = useBoxBackground && !isTransparent && boxStyle === "solid"
		? applyOpacityToColor(boxColor!, boxOpacity)
		: useBoxBackground && boxStyle === "glass" && !isTransparent
		? `rgba(255, 255, 255, ${boxOpacity * 0.15})`
		: undefined;
	const boxGradientOn = useBoxBackground && boxStyle === "gradient" && boxGradientColorA && boxGradientColorB;
	const boxBackgroundImage = boxGradientOn
		? boxGradientType === "radial"
			? `radial-gradient(circle, ${boxGradientColorA}, ${boxGradientColorB})`
			: `linear-gradient(${boxGradientAngle}deg, ${boxGradientColorA}, ${boxGradientColorB})`
		: undefined;
	const boxBackdrop = useBoxBackground && (boxBlur > 0 || boxStyle === "glass")
		? `blur(${boxStyle === "glass" ? Math.max(boxBlur, 12) : boxBlur}px)`
		: undefined;

	// Gradient fill: `background-clip: text` + transparent fill means CSS
	// paints `text-shadow` BEHIND the glyph alpha — with a transparent fill
	// the shadow bleeds through the glyph interior ("shadow inside the
	// text"). `drop-shadow()` instead traces the RENDERED alpha (the
	// gradient-clipped glyphs) and paints outside them — visually identical
	// to the native exporter's shadow-behind-fill paint order, and to this
	// preview's own solid-fill path.
	const gradientOn = gradient?.enabled === true;
	const gradientShadowFilter =
		gradientOn && shadowStack.length > 0
			? shadowStack
					.map((s) => `drop-shadow(${s.x}px ${s.y}px ${s.blur}px ${s.color})`)
					.join(" ")
			: undefined;

	return {
		position: "relative",
		textDecoration: details.textDecoration || "none",
		WebkitTextStroke: strokeWidth ? `${strokeWidth}px ${strokeColor}` : undefined,
		paintOrder: "stroke fill",
		textShadow: gradientOn ? undefined : textShadows.join(", ") || undefined,
		filter: gradientShadowFilter,
		padding: useBoxBackground ? `${boxPadY}px ${boxPadX}px` : undefined,
		backgroundColor: useBoxBackground ? boxRgba : undefined,
		borderRadius: useBoxBackground
			? `${boxRadiusTL}px ${boxRadiusTR}px ${boxRadiusBR}px ${boxRadiusBL}px`
			: undefined,
		border: useBoxBackground && boxBorderWidth > 0 ? `${boxBorderWidth}px solid ${boxBorderColor}` : undefined,
		backdropFilter: boxBackdrop,
		WebkitBackdropFilter: boxBackdrop,
		fontFamily: (details.fontFamily as string) || "Inter",
		fontWeight: details.fontWeight || "normal",
		fontStyle: details.fontStyle || "normal",
		lineHeight: details.lineHeight || "normal",
		letterSpacing: details.letterSpacing || "normal",
		wordSpacing: details.wordSpacing || "normal",
		wordWrap: details.wordWrap || "break-word",
		wordBreak: details.wordBreak || "normal",
		textTransform: details.textTransform || "none",
		fontSize: details.fontSize || "16px",
		textAlign: details.textAlign || "left",
		color: details.color || "#000000",
		backgroundImage: boxBackgroundImage || (gradient?.enabled ? gradientBackground : undefined),
		backgroundClip: gradient?.enabled ? "text" : undefined,
		WebkitBackgroundClip: gradient?.enabled ? "text" : undefined,
		WebkitTextFillColor: gradient?.enabled ? "transparent" : undefined,
		direction: details.direction || "ltr",
		writingMode: details.writingMode || "horizontal-tb",
		maxWidth: details.maxWidth || details.width || 600,
		width: useBoxBackground ? "fit-content" as const : undefined,
		display: useBoxBackground ? "block" as const : undefined,
		marginLeft:
			useBoxBackground && (details.textAlign === "center" || details.textAlign === "right")
				? "auto"
				: undefined,
		marginRight:
			useBoxBackground && (details.textAlign === "center" || details.textAlign === "left")
				? "auto"
				: undefined,
	} as React.CSSProperties;
};

export const calculateContainerStyles = (
	details: ITrackItem["details"],
	crop?: Partial<MediaCrop>,
	overrides: React.CSSProperties = {},
	type?: string,
	canvasSize?: { width: number; height: number },
	transform?: ITrackItem["transform"],
): React.CSSProperties => {
	const appliedEffects = (details as any).appliedEffects ?? [];
	const effectStyle = buildEffectStyle(appliedEffects);

	const baseFilter = `blur(${details.blur ?? 0}px) brightness(${details.brightness ?? 100}%) contrast(${details.contrast ?? 100}%) saturate(${details.saturation ?? 100}%)`;
	const combinedFilters = [baseFilter, effectStyle.filter]
		.filter(Boolean)
		.join(" ");

	// Use canvas dimensions for proper fill
	// For text/caption, prefer details.width so selection box matches content width
	const targetWidth = (type === "text" || type === "caption")
		? (details.width || canvasSize?.width || "100%")
		: (canvasSize?.width || crop?.width || details.width || "100%");
	const targetHeight =
		canvasSize?.height || crop?.height || details.height || "100%";

	// Opacity - transform first, then legacy details
	const opacityValue =
		transform?.opacity ??
		(details.opacity !== undefined ? Number(details.opacity) : 1);

	// Transform values - transform first, then legacy details fallback
	const posX = transform?.x ?? details.left ?? 0;
	const posY = transform?.y ?? details.top ?? 0;
	const rotate = transform?.rotate ?? details.rotate ?? 0;

	// Scale - transform first, then legacy details
	const scaleValue =
		transform?.scaleX ??
		(details.scale !== undefined ? Number(details.scale) / 100 : 1);

	// Build transform string to match native composite_block_transform:
	// Native does scale and rotate about the pivot (anchor), then translates
	// to dst (box_x, box_y). In CSS with transformOrigin at the same anchor,
	// that is translate(dst) rotate() scale() where scale is applied first
	// (rightmost), then rotate, then translate last (leftmost). The previous
	// order scale→translate→rotate was rotate first, translate scaled, causing
	// a clear export vs preview placement mismatch for any scaled text/caption
	// (e.g. default caption scale 0.85 or user-scaled text).
	const transformParts: string[] = [];

	if (posX !== 0 || posY !== 0) {
		transformParts.push(`translate(${Math.round(posX * 100) / 100}px, ${Math.round(posY * 100) / 100}px)`);
	}
	if (rotate !== 0) {
		transformParts.push(`rotate(${rotate}deg)`);
	}
	if (scaleValue !== 1) {
		transformParts.push(`scale(${scaleValue})`);
	}

	const finalTransform =
		transformParts.length > 0 ? transformParts.join(" ") : "none";

	// Background and border radius for text/caption containers
	const backgroundColor = (details.backgroundColor as string) || "transparent";
	const borderRadiusValue = Number(details.borderRadius) || 0;
	const textWidth = Number(details.width) || 600;
	const textHeight = Number(details.height) || Number(details.fontSize) || 120;
	const borderRadiusPx = borderRadiusValue > 0
		? `${Math.min(textWidth, textHeight) * (borderRadiusValue / 100)}px`
		: undefined;

	// Strip any `background` shorthand from overrides so we never have a
	// situation where one render emits `background` (shorthand) and another
	// emits `backgroundColor` (longhand). Both keys are normalized to
	// `backgroundColor` here, and the caller's value wins.
	const { background: _bgShorthand, ...cleanOverrides } = overrides as React.CSSProperties & {
		background?: string;
	};
	const mergedBackgroundColor =
		(cleanOverrides as any).backgroundColor ??
		((type === "text" || type === "caption") && backgroundColor !== "transparent"
			? backgroundColor
			: undefined);

	return {
		// Callers can override any of the keys below.
		...cleanOverrides,
		pointerEvents: "auto",
		top: 0,
		left: 0,
		...(type === "text" || type === "caption" ? { right: "auto", bottom: "auto", alignItems: "center" } : {}),
		width: targetWidth,
		height:
			type === "text" || type === "caption" ? "max-content" : targetHeight,
		transform: finalTransform,
		opacity: opacityValue,
		transformOrigin:
			transform?.anchorX !== undefined && transform.anchorY !== undefined
				? `${transform.anchorX * 100}% ${transform.anchorY * 100}%`
				: details.transformOrigin || "center center",
		filter: combinedFilters,
		backgroundColor: mergedBackgroundColor,
		borderRadius: borderRadiusPx,
		...effectStyle.style,
	} as React.CSSProperties;
};
