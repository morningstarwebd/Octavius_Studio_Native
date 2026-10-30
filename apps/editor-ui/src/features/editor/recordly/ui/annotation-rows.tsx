"use client";

/**
 * The editing rows for one annotation region.
 *
 * Kept separate from the section container so the section stays about state
 * (which region is selected, how carriers are mirrored) and this file stays
 * about the shape of the region: the shared rows every type carries, plus the
 * per-type rows that only exist while the region has that type.
 *
 * Every change leaves through `onPatch` / `onPatchStyle` as a partial region, so
 * the caller owns the command and the undo granularity stays uniform.
 */

import React from "react";
import type {
	AnnotationRegion,
	AnnotationTextStyle,
	AnnotationType,
	ArrowDirection,
	FigureData,
} from "../types";
import {
	ActionButton,
	ColorRow,
	EmptyHint,
	OptionRow,
	SliderRow,
	TextRow,
} from "./controls";

const TYPE_OPTIONS: Array<{ value: string; label: string }> = [
	{ value: "text", label: "Text" },
	{ value: "figure", label: "Arrow" },
	{ value: "blur", label: "Blur" },
	{ value: "image", label: "Image" },
];

const DIRECTION_OPTIONS: Array<{ value: string; label: string }> = [
	{ value: "up", label: "Up" },
	{ value: "up-right", label: "Up right" },
	{ value: "right", label: "Right" },
	{ value: "down-right", label: "Down right" },
	{ value: "down", label: "Down" },
	{ value: "down-left", label: "Down left" },
	{ value: "left", label: "Left" },
	{ value: "up-left", label: "Up left" },
];

const WEIGHT_OPTIONS: Array<{ value: string; label: string }> = [
	{ value: "normal", label: "Regular" },
	{ value: "bold", label: "Bold" },
];

const STYLE_OPTIONS: Array<{ value: string; label: string }> = [
	{ value: "normal", label: "Regular" },
	{ value: "italic", label: "Italic" },
];

const DECORATION_OPTIONS: Array<{ value: string; label: string }> = [
	{ value: "none", label: "None" },
	{ value: "underline", label: "Underline" },
];

const ALIGN_OPTIONS: Array<{ value: string; label: string }> = [
	{ value: "left", label: "Left" },
	{ value: "center", label: "Centre" },
	{ value: "right", label: "Right" },
];

/** Colour inputs only accept `#rrggbb`, so non-hex stored values show as black. */
function hexOr(value: string | undefined, fallback: string): string {
	return value && /^#[0-9a-fA-F]{6}$/.test(value) ? value : fallback;
}

export interface AnnotationRowsProps {
	annotation: AnnotationRegion;
	imageSources: Array<{ value: string; label: string }>;
	durationMs: number;
	/** Highest row index in use; the selector can also open the next row. */
	maxRow?: number;
	onPatch: (next: Partial<AnnotationRegion>) => void;
	onPatchStyle: (next: Partial<AnnotationTextStyle>) => void;
	onDelete: () => void;
}

const AnnotationRows: React.FC<AnnotationRowsProps> = ({
	annotation,
	imageSources,
	durationMs,
	maxRow = 0,
	onPatch,
	onPatchStyle,
	onDelete,
}) => {
	const spanMax = Math.max(1, Math.round(durationMs));
	const rowOptions = Array.from({ length: maxRow + 2 }, (_, index) => ({
		value: String(index),
		label: `Row ${index + 1}`,
	}));
	return (
		<>
			<OptionRow
				label="Row"
				value={String(annotation.trackIndex ?? 0)}
				options={rowOptions}
				onChange={(next) => onPatch({ trackIndex: Number(next) })}
			/>
			<OptionRow
				label="Type"
				value={annotation.type}
				options={TYPE_OPTIONS}
				onChange={(next) => onPatch({ type: next as AnnotationType })}
			/>
			<SliderRow
				label="Start"
				value={annotation.startMs}
				min={0}
				max={spanMax}
				step={10}
				unit="ms"
				onChange={(next) =>
					onPatch({ startMs: Math.min(next, annotation.endMs - 1) })
				}
			/>
			<SliderRow
				label="End"
				value={annotation.endMs}
				min={1}
				max={spanMax}
				step={10}
				unit="ms"
				onChange={(next) =>
					onPatch({ endMs: Math.max(next, annotation.startMs + 1) })
				}
			/>
			<SliderRow
				label="Position x"
				value={annotation.position.x}
				min={0}
				max={100}
				step={0.5}
				unit="%"
				onChange={(next) =>
					onPatch({ position: { ...annotation.position, x: next } })
				}
			/>
			<SliderRow
				label="Position y"
				value={annotation.position.y}
				min={0}
				max={100}
				step={0.5}
				unit="%"
				onChange={(next) =>
					onPatch({ position: { ...annotation.position, y: next } })
				}
			/>
			<SliderRow
				label="Width"
				value={annotation.size.width}
				min={1}
				max={100}
				step={0.5}
				unit="%"
				onChange={(next) =>
					onPatch({ size: { ...annotation.size, width: next } })
				}
			/>
			<SliderRow
				label="Height"
				value={annotation.size.height}
				min={1}
				max={100}
				step={0.5}
				unit="%"
				onChange={(next) =>
					onPatch({ size: { ...annotation.size, height: next } })
				}
			/>
			<SliderRow
				label="Layer"
				value={annotation.zIndex}
				min={0}
				max={2000}
				step={1}
				onChange={(next) => onPatch({ zIndex: Math.round(next) })}
			/>

			{annotation.type === "text" ? (
				<TextRows
					annotation={annotation}
					onPatch={onPatch}
					onPatchStyle={onPatchStyle}
				/>
			) : null}
			{annotation.type === "figure" ? (
				<FigureRows annotation={annotation} onPatch={onPatch} />
			) : null}
			{annotation.type === "blur" ? (
				<BlurRows annotation={annotation} onPatch={onPatch} />
			) : null}
			{annotation.type === "image" ? (
				<ImageRows
					annotation={annotation}
					imageSources={imageSources}
					onPatch={onPatch}
				/>
			) : null}

			<ActionButton variant="ghost" onClick={onDelete}>
				Remove annotation
			</ActionButton>
		</>
	);
};

const TextRows: React.FC<
	Pick<AnnotationRowsProps, "annotation" | "onPatch" | "onPatchStyle">
> = ({ annotation, onPatch, onPatchStyle }) => (
	<>
		<TextRow
			label="Text"
			value={annotation.textContent ?? annotation.content}
			onChange={(next) => onPatch({ content: next, textContent: next })}
		/>
		<ColorRow
			label="Colour"
			value={annotation.style.color}
			onChange={(next) => onPatchStyle({ color: next })}
		/>
		<ColorRow
			label="Background"
			value={hexOr(annotation.style.backgroundColor, "#000000")}
			onChange={(next) => onPatchStyle({ backgroundColor: next })}
		/>
		<SliderRow
			label="Font size"
			value={annotation.style.fontSize}
			min={8}
			max={200}
			step={1}
			unit="px"
			onChange={(next) => onPatchStyle({ fontSize: Math.round(next) })}
		/>
		<OptionRow
			label="Weight"
			value={annotation.style.fontWeight}
			options={WEIGHT_OPTIONS}
			onChange={(next) =>
				onPatchStyle({ fontWeight: next as "bold" | "normal" })
			}
		/>
		<OptionRow
			label="Style"
			value={annotation.style.fontStyle}
			options={STYLE_OPTIONS}
			onChange={(next) =>
				onPatchStyle({ fontStyle: next as "italic" | "normal" })
			}
		/>
		<OptionRow
			label="Decoration"
			value={annotation.style.textDecoration}
			options={DECORATION_OPTIONS}
			onChange={(next) =>
				onPatchStyle({ textDecoration: next as "none" | "underline" })
			}
		/>
		<OptionRow
			label="Alignment"
			value={annotation.style.textAlign}
			options={ALIGN_OPTIONS}
			onChange={(next) =>
				onPatchStyle({ textAlign: next as "center" | "left" | "right" })
			}
		/>
		<SliderRow
			label="Corner radius"
			value={annotation.style.borderRadius}
			min={0}
			max={100}
			step={1}
			unit="px"
			onChange={(next) => onPatchStyle({ borderRadius: Math.round(next) })}
		/>
	</>
);

const FigureRows: React.FC<
	Pick<AnnotationRowsProps, "annotation" | "onPatch">
> = ({ annotation, onPatch }) => {
	const patchFigure = (next: Partial<FigureData>) => {
		const base: FigureData = annotation.figureData ?? {
			arrowDirection: "right",
			color: "#2563EB",
			strokeWidth: 4,
		};
		onPatch({ figureData: { ...base, ...next } });
	};
	return (
		<>
			<OptionRow
				label="Direction"
				value={annotation.figureData?.arrowDirection ?? "right"}
				options={DIRECTION_OPTIONS}
				onChange={(next) =>
					patchFigure({ arrowDirection: next as ArrowDirection })
				}
			/>
			<ColorRow
				label="Colour"
				value={hexOr(annotation.figureData?.color, "#2563EB")}
				onChange={(next) => patchFigure({ color: next })}
			/>
			<SliderRow
				label="Stroke"
				value={annotation.figureData?.strokeWidth ?? 4}
				min={1}
				max={24}
				step={1}
				unit="px"
				onChange={(next) => patchFigure({ strokeWidth: Math.round(next) })}
			/>
		</>
	);
};

const BlurRows: React.FC<
	Pick<AnnotationRowsProps, "annotation" | "onPatch">
> = ({ annotation, onPatch }) => (
	<>
		<SliderRow
			label="Strength"
			value={annotation.blurIntensity ?? 20}
			min={1}
			max={100}
			step={1}
			unit="px"
			onChange={(next) => onPatch({ blurIntensity: Math.round(next) })}
		/>
		<ColorRow
			label="Mask colour"
			value={hexOr(annotation.blurColor, "#000000")}
			onChange={(next) => onPatch({ blurColor: next })}
		/>
	</>
);

const ImageRows: React.FC<
	Pick<AnnotationRowsProps, "annotation" | "imageSources" | "onPatch">
> = ({ annotation, imageSources, onPatch }) => (
	<>
		{imageSources.length > 0 ? (
			<OptionRow
				label="Source"
				value={annotation.imageContent ?? imageSources[0].value}
				options={imageSources}
				onChange={(next) => onPatch({ imageContent: next })}
			/>
		) : (
			<EmptyHint>Import an image to use it as an annotation.</EmptyHint>
		)}
		<TextRow
			label="Path"
			value={annotation.imageContent ?? ""}
			placeholder="File path or URL"
			onChange={(next) => onPatch({ imageContent: next })}
		/>
	</>
);

export default AnnotationRows;
