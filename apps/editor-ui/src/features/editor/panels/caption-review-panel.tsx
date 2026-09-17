"use client";

import React, { useMemo, useCallback } from "react";
import { ScrollArea } from "@/components/ui/scroll-area";
import { useEngineSelector, useEngineDispatch } from "../engine/engine-provider";
import { selectActiveClip, selectSelection } from "../engine/selectors";
import { selectClip, setPlayhead } from "../engine/commands";

interface CaptionClip {
	id: string;
	name?: string;
	display: { from: number; to: number };
	details: {
		text?: string;
		words?: Array<{ word: string; start: number; end: number; is_keyword?: boolean; is_power?: boolean }>;
		fontFamily?: string;
		fontWeight?: number;
		fontSize?: number;
		fontStyle?: string;
		textTransform?: string;
		letterSpacing?: string;
		lineHeight?: number;
		textAlign?: string;
		color?: string;
		activeColor?: string;
		appearedColor?: string;
		isKeywordColor?: string;
		backgroundColor?: string;
		boxShadow?: { x: number; y: number; blur: number; color: string };
		glow?: { enabled?: boolean; color?: string; blur?: number; radius?: number; opacity?: number };
		borderWidth?: number;
		borderColor?: string;
		textDecoration?: string;
		wordBehavior?: { mode?: string };
	};
}

function formatTime(ms: number): string {
	const totalSec = ms / 1000;
	const min = Math.floor(totalSec / 60);
	const sec = Math.floor(totalSec % 60);
	const ms2 = Math.floor((totalSec % 1) * 100);
	return `${String(min).padStart(2, "0")}:${String(sec).padStart(2, "0")}.${String(ms2).padStart(2, "0")}`;
}

function CaptionReviewItem({
	clip,
	isActive,
	onClick,
	onTimeClick,
}: {
	clip: CaptionClip;
	isActive: boolean;
	onClick: () => void;
	onTimeClick: (timeMs: number) => void;
}) {
	const d = clip.details;
	const text = d.text || "";
	const words = d.words || [];

	const glow = d.glow;
	const boxShadow = d.boxShadow;
	const textShadows = [
		boxShadow ? `${boxShadow.x}px ${boxShadow.y}px ${boxShadow.blur}px ${boxShadow.color}` : "",
		glow?.enabled ? `0 0 ${glow.radius ?? glow.blur ?? 18}px ${glow.color ?? "#c4b5fd"}` : "",
	].filter(Boolean).join(", ");

	const previewStyle: React.CSSProperties = {
		fontFamily: d.fontFamily || "Inter",
		fontWeight: d.fontWeight || 400,
		fontSize: "12px",
		fontStyle: d.fontStyle || "normal",
		textTransform: d.textTransform as any || "none",
		letterSpacing: d.letterSpacing || "normal",
		lineHeight: d.lineHeight || 1.2,
		textAlign: (d.textAlign as any) || "center",
		color: d.color || "#FFFFFF",
		textShadow: textShadows || undefined,
		WebkitTextStroke: d.borderWidth ? `${d.borderWidth}px ${d.borderColor || "transparent"}` : undefined,
		paintOrder: "stroke fill" as const,
		textDecoration: d.textDecoration || "none",
		wordBreak: "break-word" as const,
	};

	const keywordColor = d.isKeywordColor || d.activeColor || "#FFD700";

	return (
		<div
			className={`flex flex-col rounded-md border transition-[border-color,background-color,box-shadow] cursor-pointer ${
				isActive
					? "border-blue-500/60 bg-blue-500/10 ring-1 ring-blue-500/30"
					: "border-border/20 bg-white/[0.02] hover:bg-white/[0.05] hover:border-border/40"
			}`}
			onClick={onClick}
		>
			{/* Time range */}
			<div className="flex items-center gap-1 px-2 py-1 border-b border-border/15">
				<button
					className="text-[8px] font-mono text-zinc-500 hover:text-zinc-300 transition-colors"
					onClick={(e) => {
						e.stopPropagation();
						onTimeClick(clip.display.from);
					}}
					title="Seek to start"
				>
					{formatTime(clip.display.from)}
				</button>
				<span className="text-[8px] text-zinc-700">â†’</span>
				<button
					className="text-[8px] font-mono text-zinc-500 hover:text-zinc-300 transition-colors"
					onClick={(e) => {
						e.stopPropagation();
						onTimeClick(clip.display.to);
					}}
					title="Seek to end"
				>
					{formatTime(clip.display.to)}
				</button>
				{clip.name && (
					<span className="text-[8px] text-zinc-600 ml-auto truncate max-w-[80px]">
						{clip.name}
					</span>
				)}
			</div>

			{/* Text preview */}
			<div className="px-2 py-2">
				{words.length > 0 ? (
					<div style={previewStyle}>
						{words.map((w, i) => {
							const isKw = w.is_keyword || w.is_power;
							return (
								<span
									key={i}
									style={{
										color: isKw ? keywordColor : previewStyle.color,
										fontWeight: isKw ? 800 : previewStyle.fontWeight,
									}}
								>
									{w.word}{" "}
								</span>
							);
						})}
					</div>
				) : (
					<p style={previewStyle}>{text || "Empty caption"}</p>
				)}
			</div>
		</div>
	);
}

export default function CaptionReviewPanel() {
	const clip = useEngineSelector(selectActiveClip);
	const selection = useEngineSelector(selectSelection);
	const allClips = useEngineSelector((p: any) => p.clips || {});
	const dispatch = useEngineDispatch();

	const captionClips = useMemo(() => {
		const clips: CaptionClip[] = [];
		for (const [id, c] of Object.entries(allClips)) {
			if ((c as any)?.type === "caption") {
				clips.push(c as unknown as CaptionClip);
			}
		}
		clips.sort((a, b) => a.display.from - b.display.from);
		return clips;
	}, [allClips]);

	const activeClipId = useMemo(() => {
		if (selection.length === 1) return selection[0];
		if (clip) return clip.id;
		return null;
	}, [selection, clip]);

	const handleSelect = useCallback(
		(clipId: string) => {
			dispatch(selectClip(clipId));
		},
		[dispatch],
	);

	const handleSeek = useCallback(
		(timeMs: number) => {
			dispatch(setPlayhead(timeMs));
		},
		[dispatch],
	);

	if (captionClips.length === 0) {
		return null;
	}

	return (
		<div className="flex flex-col h-full min-h-0">
			<div className="flex items-center justify-between px-2 py-1.5 border-b border-border/30 shrink-0">
				<span className="text-[10px] font-medium text-zinc-400">
					Review ({captionClips.length})
				</span>
			</div>
			<ScrollArea className="flex-1 min-h-0">
				<div className="flex flex-col gap-1.5 p-2">
					{captionClips.map((c) => (
						<CaptionReviewItem
							key={c.id}
							clip={c}
							isActive={activeClipId === c.id}
							onClick={() => handleSelect(c.id)}
							onTimeClick={handleSeek}
						/>
					))}
				</div>
			</ScrollArea>
		</div>
	);
}
