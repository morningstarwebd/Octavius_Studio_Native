"use client";

/**
 * source-monitor-chrome.tsx — shared Source Monitor panel primitives:
 * transport button styling and the click-to-seek source ruler.
 * Extracted from SourceMonitor.tsx (line limits); no state of its own.
 */

import React, { useRef } from "react";
import { ChevronLeft, ChevronRight, Film } from "lucide-react";
import type {
	PatchingState,
	PatchTrack,
	SourceRange,
} from "./source-monitor-model";
import type { SourceStreamInfoDto } from "./source-monitor-actions";

export const btn =
	"flex h-7 min-w-7 items-center justify-center rounded-md px-1 text-muted-foreground transition-colors hover:bg-white/[0.06] hover:text-foreground disabled:pointer-events-none disabled:opacity-35";
export const btnSm = `${btn} h-[22px] min-w-[22px] text-[10px]`;

export function TransportButton({
	title,
	onClick,
	disabled,
	children,
	primary,
	draggable,
	onDragStart,
}: {
	title: string;
	onClick?: () => void;
	disabled?: boolean;
	primary?: boolean;
	children: React.ReactNode;
	draggable?: boolean;
	onDragStart?: React.DragEventHandler<HTMLButtonElement>;
}) {
	return (
		<button
			type="button"
			title={title}
			aria-label={title}
			onClick={onClick}
			disabled={disabled}
			draggable={draggable}
			onDragStart={onDragStart}
			className={primary ? "flex h-9 w-9 flex-none items-center justify-center rounded-full bg-[#8B78D6]/25 text-[#B7A9E8] transition-colors hover:bg-[#8B78D6]/40 hover:text-white disabled:pointer-events-none disabled:opacity-35" : `${btn} ${draggable ? "cursor-grab active:cursor-grabbing" : ""}`}
		>
			{children}
		</button>
	);
}

export interface RulerMarker {
	id: string;
	positionMs: number;
	label?: string;
}

export function SourceRuler({
	positionMs,
	durationMs,
	range,
	onSeek,
	markers,
	onMarkerSeek,
	onMarkerDelete,
}: {
	positionMs: number;
	durationMs: number;
	range: SourceRange;
	onSeek: (positionMs: number) => void;
	markers?: RulerMarker[];
	onMarkerSeek?: (positionMs: number) => void;
	onMarkerDelete?: (id: string) => void;
}) {
	const ref = useRef<HTMLDivElement | null>(null);
	const draggingRef = useRef(false);
	const duration = Math.max(0, durationMs);
	const pct = (ms: number) =>
		duration > 0 ? `${Math.min(100, Math.max(0, (ms / duration) * 100))}%` : "0%";
	const seekAt = (clientX: number) => {
		const el = ref.current;
		if (!el || duration <= 0) return;
		const rect = el.getBoundingClientRect();
		const ratio = Math.min(1, Math.max(0, (clientX - rect.left) / rect.width));
		onSeek(ratio * duration);
	};
	const onPointerDown = (e: React.PointerEvent) => {
		if (duration <= 0) return;
		draggingRef.current = true;
		e.currentTarget.setPointerCapture(e.pointerId);
		seekAt(e.clientX);
	};
	const onPointerMove = (e: React.PointerEvent) => {
		if (draggingRef.current) seekAt(e.clientX);
	};
	const endDrag = () => {
		draggingRef.current = false;
	};
	return (
		<div
			ref={ref}
			onPointerDown={onPointerDown}
			onPointerMove={onPointerMove}
			onPointerUp={endDrag}
			onPointerCancel={endDrag}
			title="Source ruler — click or drag to scrub"
			className="relative h-6 w-full cursor-ew-resize touch-none select-none"
		>
			<div className="absolute inset-x-0 top-1/2 h-[3px] -translate-y-1/2 rounded-full bg-white/15" />
			{duration > 0 && (
				<>
					<div
						className="absolute top-1/2 h-[3px] -translate-y-1/2 rounded-full bg-[#8B78D6]/30"
						style={{ left: pct(range.fromMs), width: pct(range.toMs - range.fromMs) }}
					/>
					<div
						className="absolute top-1/2 h-[3px] -translate-y-1/2 rounded-full bg-[#8B78D6]"
						style={{ left: "0%", width: pct(positionMs) }}
					/>
					{[10, 20, 30, 40, 50, 60, 70, 80, 90].map((tick) => (
						<span
							key={tick}
							aria-hidden
							className="absolute top-1/2 h-1.5 w-px -translate-y-1/2 bg-white/25"
							style={{ left: `${tick}%` }}
						/>
					))}
					<div
						className="absolute top-1/2 h-4 w-[6px] -translate-x-1/2 -translate-y-1/2 rounded-full bg-[#8B78D6]"
						style={{ left: pct(positionMs) }}
					/>
					{(markers ?? []).map((m) => (
						<button
							key={m.id}
							type="button"
							title={`${m.label ?? "Marker"} — click to jump, right-click to delete`}
							className="absolute top-1/2 h-2.5 w-2.5 -translate-x-1/2 -translate-y-1/2 rotate-45 border border-black/50 bg-[#8B78D6]"
							style={{ left: pct(m.positionMs) }}
							onPointerDown={(e) => e.stopPropagation()}
							onClick={(e) => {
								e.stopPropagation();
								onMarkerSeek?.(m.positionMs);
							}}
							onContextMenu={(e) => {
								e.preventDefault();
								e.stopPropagation();
								onMarkerDelete?.(m.id);
							}}
						/>
					))}
				</>
			)}
		</div>
	);
}

export interface HeaderSourceRef {
	assetId: string;
	name: string;
}

/** Panel header: title, active source name/select (open + recent), prev/next. */
export function SourceMonitorHeader({
	entryName,
	openSources,
	recent,
	activeAssetId,
	index,
	onSelect,
	onOpenRecent,
	onPrev,
	onNext,
}: {
	entryName: string | null;
	openSources: HeaderSourceRef[];
	recent: { id: string; name: string }[];
	activeAssetId: string | null;
	index: number;
	onSelect: (id: string) => void;
	onOpenRecent: (id: string, name: string) => void;
	onPrev: () => void;
	onNext: () => void;
}) {
	const hasSwitcher = openSources.length > 1 || recent.length > 0;
	return (
		<div className="flex h-10 shrink-0 items-center gap-2 border-b border-border/60 px-2.5">
			<span className="shrink-0 text-[13px] font-semibold text-foreground">
				Source Monitor
			</span>
			<span className="h-4 w-px shrink-0 bg-border/60" aria-hidden />
			<Film className="h-3.5 w-3.5 shrink-0 text-muted-foreground" />
			{hasSwitcher ? (
				<select
					aria-label="Open and recent sources"
					className="h-7 max-w-[170px] rounded-md border border-border/60 bg-white/[0.03] px-1.5 text-[11px] text-muted-foreground outline-none"
					value={activeAssetId ?? ""}
					onChange={(e) => {
						const id = e.target.value;
						if (openSources.some((o) => o.assetId === id)) {
							onSelect(id);
						} else {
							const r = recent.find((a) => a.id === id);
							if (r) onOpenRecent(r.id, r.name);
						}
					}}
				>
					{openSources.length > 0 && (
						<optgroup label="Open">
							{openSources.map((e) => (
								<option key={e.assetId} value={e.assetId} className="bg-zinc-900">
									{e.name}
								</option>
							))}
						</optgroup>
					)}
					{recent.length > 0 && (
						<optgroup label="Recent">
							{recent.map((a) => (
								<option key={a.id} value={a.id} className="bg-zinc-900">
									{a.name}
								</option>
							))}
						</optgroup>
					)}
				</select>
			) : (
				<span
					className="min-w-0 flex-1 truncate text-[12px] text-foreground/90"
					title={entryName ?? undefined}
				>
					{entryName ?? "No clip selected"}
				</span>
			)}
			{hasSwitcher && (
				<>
					<span className="flex-1" />
					<TransportButton title="Previous source" disabled={index <= 0} onClick={onPrev}>
						<ChevronLeft className="h-3.5 w-3.5" />
					</TransportButton>
					<TransportButton
						title="Next source"
						disabled={index < 0 || index >= openSources.length - 1}
						onClick={onNext}
					>
						<ChevronRight className="h-3.5 w-3.5" />
					</TransportButton>
				</>
			)}
		</div>
	);
}

const selClass =
	"h-[22px] max-w-[110px] rounded border border-border/60 bg-transparent px-1 text-[10px] text-muted-foreground outline-none";

/**
 * Source patching (Phase 3): per-stream enable + destination track.
 * Unset selections resolve to model defaults at edit time.
 */
export function SourcePatchingPanel({
	streams,
	tracks,
	patching,
	onChange,
}: {
	streams: SourceStreamInfoDto[];
	tracks: PatchTrack[];
	patching: PatchingState;
	onChange: (patch: Partial<PatchingState>) => void;
}) {
	const videoStreams = streams.filter((s) => s.kind === "video");
	const audioStreams = streams.filter((s) => s.kind === "audio");
	const videoTracks = tracks.filter((t) => t.type === "video");
	const audioTracks = tracks.filter((t) => t.type === "audio");
	const effectiveAudioIndices =
		patching.audioStreamIndices ??
		(audioStreams.length > 0
			? [(audioStreams.find((s) => s.default)?.index ?? audioStreams[0].index)]
			: []);
	if (videoStreams.length === 0 && audioStreams.length === 0) return null;
	return (
		<div className="flex shrink-0 flex-col gap-1 border-t border-border/60 px-2 py-1.5 text-[10px] text-muted-foreground">
			{videoStreams.length > 0 && (
				<div className="flex items-center gap-1.5">
					<span className="w-10 shrink-0">Video</span>
					<select
						aria-label="Video source stream"
						className={selClass}
						value={patching.videoStreamIndex ?? videoStreams[0].index}
						onChange={(e) =>
							onChange({ videoStreamIndex: Number(e.target.value) })
						}
					>
						{videoStreams.map((s) => (
							<option key={s.index} value={s.index} className="bg-zinc-900">
								Stream {s.index + 1}
							</option>
						))}
					</select>
					<span aria-hidden>→</span>
					<select
						aria-label="Video destination track"
						className={selClass}
						value={patching.videoDestTrackId ?? ""}
						onChange={(e) =>
							onChange({
								videoDestTrackId: e.target.value || undefined,
							})
						}
					>
						<option value="" className="bg-zinc-900">Auto track</option>
						{videoTracks.map((t) => (
							<option key={t.id} value={t.id} disabled={t.locked} className="bg-zinc-900">
								{t.name ?? t.id}{t.locked ? " (locked)" : ""}
							</option>
						))}
					</select>
				</div>
			)}
			{audioStreams.map((s) => {
				const checked = effectiveAudioIndices.includes(s.index);
				return (
					<div key={s.index} className="flex items-center gap-1.5">
						<label className="flex w-10 shrink-0 cursor-pointer items-center gap-1">
							<input
								type="checkbox"
								checked={checked}
								onChange={(e) => {
									const next = new Set(effectiveAudioIndices);
									if (e.target.checked) next.add(s.index);
									else next.delete(s.index);
									onChange({ audioStreamIndices: [...next].sort((a, b) => a - b) });
								}}
							/>
							Audio{s.index + 1}
						</label>
						<span aria-hidden>→</span>
						<select
							aria-label={`Audio stream ${s.index + 1} destination track`}
							disabled={!checked}
							className={selClass}
							value={patching.audioDestTrackIds[s.index] ?? ""}
							onChange={(e) =>
								onChange({
									audioDestTrackIds: {
										[s.index]: e.target.value || undefined,
									} as Record<number, string>,
								})
							}
						>
							<option value="" className="bg-zinc-900">Auto track</option>
							{audioTracks.map((t) => (
								<option key={t.id} value={t.id} disabled={t.locked} className="bg-zinc-900">
									{t.name ?? t.id}{t.locked ? " (locked)" : ""}
								</option>
							))}
						</select>
					</div>
				);
			})}
		</div>
	);
}
