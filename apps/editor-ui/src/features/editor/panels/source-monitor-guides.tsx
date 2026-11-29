"use client";
/**
 * source-monitor-guides.tsx
 * Source Monitor rulers, draggable guides and safe-margin overlays. The caller
 * positions this layer exactly over the picture; client coordinates are
 * converted into media pixels via `scale` before reaching the pure helpers in
 * source-monitor-model.ts.
 *
 * Honest-adaptation note: the donor labels ruler ticks with frame timecodes.
 * Our guide model is explicitly in media pixels, so ticks are labelled `px`
 * and no frame accuracy is implied (despite `fps` being part of the API).
 */
import {
	type CSSProperties,
	type JSX,
	type PointerEvent as ReactPointerEvent,
	useRef,
	useState,
} from "react";
import {
	clampFramePosition,
	moveGuide,
	upsertGuide,
	type SourceGuide,
} from "./source-monitor-model";
export interface SourceGuidesProps {
	/** Media natural width in pixels. */
	widthPx: number;
	/** Media natural height in pixels. */
	heightPx: number;
	/** CSS px per media px (zoom). */
	scale: number;
	fps: number;
	showRulers: boolean;
	showGuides: boolean;
	guidesLocked: boolean;
	safeMargins: boolean;
	guides: readonly SourceGuide[];
	onChangeGuides: (guides: SourceGuide[]) => void;
	className?: string;
}

const TICK_STEP_PX = 100;
const MAX_TICKS = 256;
const GUIDE_COLOR = "#3da5ff";
const PREVIEW_COLOR = "rgba(61,165,255,0.85)";
const SAFE_MARGIN_OUTER = "rgba(255,255,255,0.47)";
const SAFE_MARGIN_INNER = "rgba(255,255,255,0.35)";
const CROSSHAIR_COLOR = "rgba(255,255,255,0.55)";
const CROSSHAIR_ARM_PX = 8;
const HIT_PAD_PX = 3;
const MARGIN_BANDS = [
	{ label: "90", inset: 0.05, color: SAFE_MARGIN_OUTER },
	{ label: "80", inset: 0.1, color: SAFE_MARGIN_INNER },
] as const;
const CROSSHAIR_LINES = [
	{ id: "horizontal", dx: -CROSSHAIR_ARM_PX, dy: 0, w: CROSSHAIR_ARM_PX * 2, h: 1 },
	{ id: "vertical", dx: 0, dy: -CROSSHAIR_ARM_PX, w: 1, h: CROSSHAIR_ARM_PX * 2 },
] as const;

type Orientation = "vertical" | "horizontal";

interface Preview {
	orientation: Orientation;
	framePx: number;
}

interface DragState {
	kind: "top" | "left" | "guide";
	orientation: Orientation;
	id: string | null;
	pointerId: number;
}

function positive(value: number): number {
	return Number.isFinite(value) && value > 0 ? value : 0;
}

function validScale(value: number): number {
	return Number.isFinite(value) && value > 0 ? value : 1;
}

/** Media-pixel ticks, bounded so a corrupt size cannot flood the DOM. */
function tickPositions(maxPx: number): number[] {
	if (maxPx <= 0) return [];
	const result: number[] = [];
	for (let p = 0; p <= maxPx && result.length < MAX_TICKS; p += TICK_STEP_PX) {
		result.push(p);
	}
	return result;
}
function newGuideId(): string {
	return `guide-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`;
}
function hitStyle(pos: number, vertical: boolean, locked: boolean): CSSProperties {
	return vertical
		? { left: pos - HIT_PAD_PX, width: HIT_PAD_PX * 2 + 1, cursor: locked ? "default" : "ew-resize", touchAction: "none" }
		: { top: pos - HIT_PAD_PX, height: HIT_PAD_PX * 2 + 1, cursor: locked ? "default" : "ns-resize", touchAction: "none" };
}
function previewStyle(
	orientation: Orientation,
	framePx: number,
	maxWidth: number,
	maxHeight: number,
	zoom: number,
): CSSProperties {
	return orientation === "vertical"
		? { left: clampFramePosition(framePx, maxWidth) * zoom, borderColor: PREVIEW_COLOR }
		: { top: clampFramePosition(framePx, maxHeight) * zoom, borderColor: PREVIEW_COLOR };
}

export default function SourceGuides(props: SourceGuidesProps): JSX.Element {
	const {
		widthPx, heightPx, scale, showRulers, showGuides, guidesLocked,
		safeMargins, guides, onChangeGuides, className,
	} = props;

	const containerRef = useRef<HTMLDivElement | null>(null);
	const dragRef = useRef<DragState | null>(null);
	const previewRef = useRef<Preview | null>(null);
	const [preview, setPreviewState] = useState<Preview | null>(null);

	const safeWidth = positive(widthPx);
	const safeHeight = positive(heightPx);
	const safeScale = validScale(scale);
	const cssWidth = safeWidth * safeScale;
	const cssHeight = safeHeight * safeScale;

	const updatePreview = (next: Preview | null): void => {
		previewRef.current = next;
		setPreviewState(next);
	};

	/** Client point -> media px. Unclamped so moveGuide can detect a drop outside. */
	const toMedia = (clientX: number, clientY: number): { x: number; y: number } => {
		const element = containerRef.current;
		if (!element || !Number.isFinite(clientX) || !Number.isFinite(clientY)) {
			return { x: 0, y: 0 };
		}
		const rect = element.getBoundingClientRect();
		const left = Number.isFinite(rect.left) ? rect.left : 0;
		const top = Number.isFinite(rect.top) ? rect.top : 0;
		return { x: (clientX - left) / safeScale, y: (clientY - top) / safeScale };
	};

	const beginDrag = (event: ReactPointerEvent<HTMLElement>, drag: DragState): void => {
		dragRef.current = drag;
		try {
			event.currentTarget.setPointerCapture(event.pointerId);
		} catch {
			/* pointer capture is best-effort */
		}
	};

	const isPrimary = (event: ReactPointerEvent<HTMLElement>): boolean =>
		event.pointerType !== "mouse" || event.button === 0;

	const handleTopDown = (event: ReactPointerEvent<HTMLDivElement>): void => {
		if (!isPrimary(event)) return;
		event.preventDefault();
		const { y } = toMedia(event.clientX, event.clientY);
		updatePreview({ orientation: "horizontal", framePx: clampFramePosition(y, safeHeight) });
		beginDrag(event, { kind: "top", orientation: "horizontal", id: null, pointerId: event.pointerId });
	};

	const handleLeftDown = (event: ReactPointerEvent<HTMLDivElement>): void => {
		if (!isPrimary(event)) return;
		event.preventDefault();
		const { x } = toMedia(event.clientX, event.clientY);
		updatePreview({ orientation: "vertical", framePx: clampFramePosition(x, safeWidth) });
		beginDrag(event, { kind: "left", orientation: "vertical", id: null, pointerId: event.pointerId });
	};

	const handleGuideDown = (event: ReactPointerEvent<HTMLDivElement>, guide: SourceGuide): void => {
		if (guidesLocked || !isPrimary(event)) return;
		event.preventDefault();
		beginDrag(event, { kind: "guide", orientation: guide.orientation, id: guide.id, pointerId: event.pointerId });
	};

	const handlePointerMove = (event: ReactPointerEvent<HTMLDivElement>): void => {
		const drag = dragRef.current;
		if (!drag || drag.pointerId !== event.pointerId) return;
		const { x, y } = toMedia(event.clientX, event.clientY);
		if (drag.kind === "top") {
			updatePreview({ orientation: "horizontal", framePx: clampFramePosition(y, safeHeight) });
		} else if (drag.kind === "left") {
			updatePreview({ orientation: "vertical", framePx: clampFramePosition(x, safeWidth) });
		} else if (drag.kind === "guide" && drag.id !== null) {
			const maxPx = drag.orientation === "vertical" ? safeWidth : safeHeight;
			onChangeGuides(moveGuide(guides, drag.id, drag.orientation === "vertical" ? x : y, maxPx));
		}
	};

	const finishDrag = (event: ReactPointerEvent<HTMLDivElement>, commit: boolean): void => {
		const drag = dragRef.current;
		if (!drag || drag.pointerId !== event.pointerId) return;
		dragRef.current = null;
		if (commit) {
			if (drag.kind === "top" || drag.kind === "left") {
				const current = previewRef.current;
				if (current && current.orientation === drag.orientation) {
					const maxPx = drag.orientation === "horizontal" ? safeHeight : safeWidth;
					onChangeGuides(upsertGuide(guides, {
						id: newGuideId(),
						orientation: drag.orientation,
						framePx: clampFramePosition(current.framePx, maxPx),
					}, maxPx));
				}
			} else if (drag.kind === "guide" && drag.id !== null) {
				const { x, y } = toMedia(event.clientX, event.clientY);
				const maxPx = drag.orientation === "vertical" ? safeWidth : safeHeight;
				onChangeGuides(moveGuide(guides, drag.id, drag.orientation === "vertical" ? x : y, maxPx));
			}
		}
		updatePreview(null);
	};

	const topTicks = showRulers ? tickPositions(safeWidth) : [];
	const leftTicks = showRulers ? tickPositions(safeHeight) : [];

	return (
		<div
			ref={containerRef}
			data-no-media-drag
			className={`pointer-events-none absolute inset-0 z-10${className ? ` ${className}` : ""}`}
			onPointerMove={handlePointerMove}
			onPointerUp={(event) => finishDrag(event, true)}
			onPointerCancel={(event) => finishDrag(event, false)}
		>
			{safeMargins ? (
				<div aria-hidden="true">
					{MARGIN_BANDS.map((band) => (
						<div key={band.label} data-automation-id={`source.safe-margin.${band.label}`} className="absolute"
							style={{
								left: cssWidth * band.inset,
								top: cssHeight * band.inset,
								width: cssWidth * (1 - 2 * band.inset),
								height: cssHeight * (1 - 2 * band.inset),
								boxSizing: "border-box",
								border: `1px solid ${band.color}`,
							}}
						/>
					))}
					{CROSSHAIR_LINES.map((line) => (
						<div key={line.id} data-automation-id={`source.crosshair.${line.id}`} className="absolute"
							style={{
								left: cssWidth / 2 + line.dx,
								top: cssHeight / 2 + line.dy,
								width: line.w,
								height: line.h,
								background: CROSSHAIR_COLOR,
							}}
						/>
					))}
				</div>
			) : null}

			{showRulers ? (
				<>
					<div data-automation-id="source.ruler.left" aria-label="left ruler"
						className="pointer-events-auto absolute left-0 top-0 w-4 select-none overflow-hidden border-r border-white/20 bg-[#0b0d10]/80"
						style={{ bottom: 0, height: cssHeight, touchAction: "none", cursor: "crosshair" }}
						onPointerDown={handleLeftDown}
					>
						{leftTicks.map((p) => (
							<div key={p} className="absolute left-0 right-0" style={{ top: p * safeScale }}>
								<div className="absolute left-0 top-0 h-px w-1.5 bg-white/50" />
								<span className="absolute left-0.5 top-0.5 font-mono text-[9px] leading-none text-white/70">
									{Math.round(p)}px
								</span>
							</div>
						))}
					</div>
					<div data-automation-id="source.ruler.top" aria-label="top ruler"
						className="pointer-events-auto absolute left-0 top-0 h-4 select-none overflow-hidden border-b border-white/20 bg-[#0b0d10]/80"
						style={{ width: cssWidth, touchAction: "none", cursor: "crosshair" }}
						onPointerDown={handleTopDown}
					>
						{topTicks.map((p) => (
							<div key={p} className="absolute bottom-0 top-0" style={{ left: p * safeScale }}>
								<div className="absolute bottom-0 left-0 h-1.5 w-px bg-white/50" />
								<span className="absolute bottom-0 left-0.5 font-mono text-[9px] leading-none text-white/70">
									{Math.round(p)}px
								</span>
							</div>
						))}
					</div>
				</>
			) : null}

			{showGuides ? (
				<>
					{guides.map((guide) => {
						const vertical = guide.orientation === "vertical";
						const pos = clampFramePosition(guide.framePx, vertical ? safeWidth : safeHeight) * safeScale;
						return (
							<div key={guide.id} data-automation-id={`source.guide.${guide.id}`}
								aria-label={vertical ? "vertical guide" : "horizontal guide"}
								className={`pointer-events-auto absolute select-none${vertical ? " bottom-0 top-0" : " left-0 right-0"}`}
								style={hitStyle(pos, vertical, guidesLocked)}
								onPointerDown={(event) => handleGuideDown(event, guide)}
							>
								<div className={`absolute${vertical ? " bottom-0 top-0 left-[3px] w-px" : " left-0 right-0 top-[3px] h-px"}`}
									style={{ background: GUIDE_COLOR }} />
							</div>
						);
					})}
					{preview ? (
						<div aria-hidden="true" data-automation-id="source.guide.preview"
							className={`absolute${preview.orientation === "vertical" ? " bottom-0 top-0 border-l border-dashed" : " left-0 right-0 border-t border-dashed"}`}
							style={previewStyle(preview.orientation, preview.framePx, safeWidth, safeHeight, safeScale)}
						/>
					) : null}
				</>
			) : null}
		</div>
	);
}
