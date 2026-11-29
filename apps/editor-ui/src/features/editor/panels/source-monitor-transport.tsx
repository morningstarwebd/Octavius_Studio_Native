"use client";

/**
 * source-monitor-transport.tsx — donor-style Source transport strip.
 * All actions are supplied by the panel; this component owns no playback state.
 */
import { type JSX } from "react";
import { Button } from "@/components/ui/button";
import { Pause, Play, SkipBack, SkipForward, Video, Volume2, VolumeX, AudioLines } from "lucide-react";

export interface SourceMonitorTransportProps {
	hasSource: boolean;
	playing: boolean;
	muted: boolean;
	showingWaveform: boolean;
	canExtractAudio: boolean;
	canExtractVideo: boolean;
	extracting: "audio" | "video" | null;
	onAddMarker: () => void;
	onSetIn: () => void;
	onSetOut: () => void;
	onGoIn: () => void;
	onStepBack: () => void;
	onTogglePlay: () => void;
	onStepForward: () => void;
	onGoOut: () => void;
	onClearMarks: () => void;
	onInsert: () => void;
	onOverwrite: () => void;
	onExtractAudio: () => void;
	onExtractVideo: () => void;
	onToggleMute: () => void;
}

const TRANSPORT_BUTTON_CLASS = "h-7 w-7 shrink-0 rounded-md text-[#9A9AA3] hover:bg-[rgba(255,255,255,0.04)] hover:text-foreground disabled:pointer-events-none disabled:opacity-35";
const ACTION_BUTTON_CLASS = "h-6 gap-1 px-2 text-[10px] text-[#9A9AA3] hover:text-foreground disabled:pointer-events-none disabled:opacity-35";

export default function SourceMonitorTransport(props: SourceMonitorTransportProps): JSX.Element {
	const {
		hasSource, playing, muted, showingWaveform, canExtractAudio, canExtractVideo, extracting,
		onAddMarker, onSetIn, onSetOut, onGoIn, onStepBack, onTogglePlay,
		onStepForward, onGoOut, onClearMarks, onInsert, onOverwrite,
		onExtractAudio, onExtractVideo, onToggleMute,
	} = props;

	const transport = [
		{ id: "source.transport.markers.add", label: "Add Marker (M)", node: <span className="font-mono text-[10px]">M</span>, action: onAddMarker },
		{ id: "source.transport.src.markIn", label: "Set In Point (I)", node: <span className="font-mono text-[10px]">[</span>, action: onSetIn },
		{ id: "source.transport.src.markOut", label: "Set Out Point (O)", node: <span className="font-mono text-[10px]">]</span>, action: onSetOut },
		{ id: "source.transport.src.goIn", label: "Go to In (Shift+I)", node: <span className="font-mono text-[10px]">⇤</span>, action: onGoIn },
		{ id: "source.transport.src.stepBack", label: "Previous Frame (Left)", node: <SkipBack className="h-3 w-3" />, action: onStepBack },
		{ id: "source.transport.src.play", label: "Play/Pause (Space)", node: playing ? <Pause className="h-3 w-3" /> : <Play className="h-3 w-3" />, action: onTogglePlay },
		{ id: "source.transport.src.stepFwd", label: "Next Frame (Right)", node: <SkipForward className="h-3 w-3" />, action: onStepForward },
		{ id: "source.transport.src.goOut", label: "Go to Out (Shift+O)", node: <span className="font-mono text-[10px]">⇥</span>, action: onGoOut },
		{ id: "source.transport.clearMarks", label: "Clear In/Out", node: <span className="font-mono text-[10px]">×</span>, action: onClearMarks },
	];

	return (
		<>
			<div className="flex flex-wrap items-center justify-center gap-1 border-t border-[rgba(255,255,255,0.04)] px-2 py-1.5">
				{transport.map((control) => (
					<Button key={control.id} variant="ghost" size="icon" disabled={!hasSource}
						data-automation-id={control.id} title={control.label} aria-label={control.label}
						onClick={control.action} className={TRANSPORT_BUTTON_CLASS}>{control.node}</Button>
				))}
			</div>
			<div className="flex items-center justify-center gap-1 border-t border-[rgba(255,255,255,0.04)] px-2 py-1.5">
				<Button variant="ghost" size="sm" disabled={!hasSource || extracting !== null}
					data-automation-id="source.insert" title="Insert (,)" onClick={onInsert} className={ACTION_BUTTON_CLASS}>
					Insert <span className="font-mono">,</span>
				</Button>
				<Button variant="ghost" size="sm" disabled={!hasSource || extracting !== null}
					data-automation-id="source.overwrite" title="Overwrite (.)" onClick={onOverwrite} className={ACTION_BUTTON_CLASS}>
					Overwrite <span className="font-mono">.</span>
				</Button>
				<div className="mx-0.5 h-4 w-px bg-[rgba(255,255,255,0.08)]" />
				<Button variant="ghost" size="icon" className="h-6 w-6 shrink-0"
					disabled={!canExtractAudio || extracting !== null} data-automation-id="source.extract.audio"
					title="Extract audio only" onClick={onExtractAudio}>
					{extracting === "audio"
						? <div className="h-3.5 w-3.5 animate-spin rounded-full border-2 border-gray-400 border-t-transparent" />
						: <Volume2 className="h-3.5 w-3.5" />}
				</Button>
				<Button variant="ghost" size="icon" className="h-6 w-6 shrink-0"
					disabled={!canExtractVideo || extracting !== null} data-automation-id="source.extract.video"
					title="Extract video only" onClick={onExtractVideo}>
					{extracting === "video"
						? <div className="h-3.5 w-3.5 animate-spin rounded-full border-2 border-gray-400 border-t-transparent" />
						: <Video className="h-3.5 w-3.5" />}
				</Button>
				<Button variant="ghost" size="icon" className="h-6 w-6 shrink-0" disabled={!hasSource}
					data-automation-id="source.transport.toggleMute"
					title={muted ? "Unmute (Source)" : "Mute (Source)"}
					aria-label={muted ? "Unmute (Source)" : "Mute (Source)"} onClick={onToggleMute}>
					{muted ? <VolumeX className="h-3.5 w-3.5" /> : <Volume2 className="h-3.5 w-3.5" />}
				</Button>
				{showingWaveform && <AudioLines className="ml-auto h-3 w-3 opacity-40" aria-hidden="true" />}
			</div>
		</>
	);
}
