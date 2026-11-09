// Part 2 of the split module (mechanical; logic unchanged).
import type { ITrackItem, MediaCrop } from "./part_01";
import { buildEffectStyle } from "../../utils/video-effects-utils";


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
