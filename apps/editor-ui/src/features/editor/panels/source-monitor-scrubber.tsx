"use client";

/**
 * source-monitor-scrubber.tsx — frame-snapped Source scrub bar with donor-style
 * ticks, In/Out band, source markers and playhead. Playback time is mirrored
 * imperatively through playheadRef so scrubbing never re-renders the panel.
 */
import { type JSX, type RefObject, useRef, useState } from "react";
import { cn } from "@/lib/utils";
import type { SourceMarker } from "./source-monitor-model";

export interface SourceMonitorScrubberProps {
	hasSource: boolean;
	totalFrames: number;
	fps: number;
	inPct: number | null;
	outPct: number | null;
	markers: readonly SourceMarker[];
	ticks: readonly number[];
	playheadRef: RefObject<HTMLDivElement | null>;
	onSeekFrame: (frame: number) => void;
}

const clamp = (value: number) => Math.min(1, Math.max(0, Number.isFinite(value) ? value : 0));

export default function SourceMonitorScrubber(props: SourceMonitorScrubberProps): JSX.Element {
	const { hasSource, totalFrames, fps, inPct, outPct, markers, ticks, playheadRef, onSeekFrame } = props;
	const scrubberRef = useRef<HTMLDivElement>(null);
	const [scrubbing, setScrubbing] = useState(false);

	const frameAtClientX = (clientX: number): number => {
		const rect = scrubberRef.current?.getBoundingClientRect();
		if (!rect || !Number.isFinite(rect.width) || rect.width <= 0) return 0;
		return Math.floor(clamp((clientX - rect.left) / rect.width) * totalFrames);
	};

	return (
		<div ref={scrubberRef} data-automation-id="source.scrubBar"
			onClick={hasSource ? (e) => onSeekFrame(frameAtClientX(e.clientX)) : undefined}
			onMouseDown={hasSource ? (e) => { setScrubbing(true); onSeekFrame(frameAtClientX(e.clientX)); } : undefined}
			onMouseMove={hasSource ? (e) => { if (scrubbing) onSeekFrame(frameAtClientX(e.clientX)); } : undefined}
			onMouseUp={() => setScrubbing(false)} onMouseLeave={() => setScrubbing(false)}
			className={cn("relative mt-1 h-6 overflow-hidden rounded-full border border-[rgba(255,255,255,0.04)] bg-[#18181D] select-none",
				hasSource ? "cursor-pointer" : "pointer-events-none cursor-default opacity-60")}>
			{inPct !== null && outPct !== null && outPct > inPct && (
				<div className="absolute inset-y-0 bg-primary/15" style={{ left: `${inPct}%`, width: `${outPct - inPct}%` }} />
			)}
			{ticks.map((frame) => (
				<div key={frame} className="absolute bottom-0 w-px bg-muted-foreground/45"
					style={{ left: `${(frame / (totalFrames || 1)) * 100}%`, height: frame % Math.max(1, Math.round(fps)) === 0 ? 8 : 4 }} />
			))}
			{markers.map((marker) => (
				<button key={marker.id} type="button" title={marker.label} aria-label={marker.label}
					data-automation-id={`source.marker.${marker.id}`}
					className="absolute bottom-0 h-2 w-2 rotate-45 border border-black/40"
					style={{ left: `${(marker.frame / (totalFrames || 1)) * 100}%`, backgroundColor: marker.color }}
					onClick={(e) => { e.stopPropagation(); onSeekFrame(marker.frame); }} />
			))}
			{inPct !== null && <div className="absolute inset-y-0 w-[2px] bg-primary" style={{ left: `${inPct}%`, transform: "translateX(-1px)" }} />}
			{outPct !== null && <div className="absolute inset-y-0 w-[2px] bg-primary" style={{ left: `${outPct}%`, transform: "translateX(-1px)" }} />}
			{hasSource && (
				<div ref={playheadRef} className="pointer-events-none absolute inset-0" aria-hidden="true">
					<div className="absolute inset-y-0 -left-px w-[2px] bg-primary">
						<div className="absolute -top-0.5 left-1/2 h-1.5 w-2.5 -translate-x-1/2 rounded-sm bg-primary" />
					</div>
				</div>
			)}
		</div>
	);
}
