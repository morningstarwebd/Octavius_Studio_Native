"use client";

/**
 * Screen recorder. A deliberately small surface: choose a source, pick the
 * quality and the camera treatment, then record. Zoom/pan keyframes are
 * generated natively at stop — there is nothing to configure here.
 *
 * Presentational only: session state and command intents live in
 * `useRecordingDialog`, which mirrors the Rust transition table.
 */

import {
	Dialog,
	DialogContent,
	DialogDescription,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import {
	Select,
	SelectContent,
	SelectItem,
	SelectTrigger,
	SelectValue,
} from "@/components/ui/select";
import React from "react";
import type {
	NativeRecordingClient,
	NativeRecordingResult,
} from "../../bridge/native-recording-client";
import type { RecordingIngestOutcome } from "../adapters/recording-ingest";
import type { RecordingSessionState } from "../model/recording-session";
import { formatElapsed } from "../model/recording-session";
import { OptionRow } from "./controls";
import { NO_MIC, useRecordingDialog } from "./use-recording-dialog";

const PHASE_LABEL: Record<RecordingSessionState["phase"], string> = {
	idle: "Ready",
	requesting: "Starting…",
	capturing: "Recording",
	paused: "Paused",
	stopping: "Finishing…",
	completed: "Finished",
	cancelled: "Discarded",
	failed: "Failed",
};

const FALLBACK_MOTION = [
	{ id: "subtle", label: "Subtle", description: "A gentle push on each click." },
	{ id: "balanced", label: "Balanced", description: "Natural zoom with smooth panning." },
	{ id: "bold", label: "Bold", description: "A strong zoom for dense screens." },
];

export interface RecordScreenDialogProps {
	open: boolean;
	onOpenChange: (open: boolean) => void;
	client?: NativeRecordingClient;
	ingest?: (result: NativeRecordingResult) => Promise<RecordingIngestOutcome>;
	onIngested?: (outcome: RecordingIngestOutcome) => void;
}

export const RecordScreenDialog: React.FC<RecordScreenDialogProps> = ({
	open,
	onOpenChange,
	client,
	ingest,
	onIngested,
}) => {
	const model = useRecordingDialog({ open, onOpenChange, client, ingest, onIngested });
	const {
		capabilities,
		sourceOptions,
		devices,
		sourceId,
		setSourceId,
		microphone,
		setMicrophone,
		fps,
		setFps,
		countdown,
		setCountdown,
		motionPreset,
		setMotionPreset,
		aspectRatio,
		setAspectRatio,
		countdownRemaining,
		cancelCountdown,
		session,
		message,
		outcome,
		busy,
		loading,
		actions,
		canConfigure,
		start,
		pause,
		resume,
		cancel,
		stop,
		handleOpenChange,
	} = model;

	const configureLocked = !canConfigure || busy || countdownRemaining !== null;
	const motionOptions = capabilities?.motionPresets?.length
		? capabilities.motionPresets.map((preset) => ({
				value: preset.id,
				label: preset.label,
		  }))
		: FALLBACK_MOTION.map((preset) => ({ value: preset.id, label: preset.label }));
	const motionDescription = [...(capabilities?.motionPresets ?? FALLBACK_MOTION)].find(
		(preset) => preset.id === motionPreset,
	)?.description;

	return (
		<Dialog open={open} onOpenChange={handleOpenChange}>
			<DialogContent className="max-w-md overflow-hidden p-0">
				<DialogHeader className="border-b border-border/40 px-6 pb-4 pt-5">
					<DialogTitle className="text-base font-semibold tracking-tight">
						Record your screen
					</DialogTitle>
					<DialogDescription className="text-[11px] leading-relaxed text-muted-foreground">
						Capture a display or window. Clicks become smooth zoom and pan
						keyframes automatically when you stop.
					</DialogDescription>
				</DialogHeader>

				<div className="space-y-5 px-6 pb-5 pt-4">
					{capabilities?.nativeCapture ? (
						<div className="space-y-3">
							<div className="space-y-1.5">
								<span className="text-[10px] font-medium uppercase tracking-wide text-muted-foreground">
									Source
								</span>
								<Select
									value={sourceId}
									onValueChange={setSourceId}
									disabled={configureLocked || loading}
								>
									<SelectTrigger className="h-9 w-full text-xs">
										<SelectValue
											placeholder={loading ? "Finding displays and windows…" : "Choose a source"}
										/>
									</SelectTrigger>
									<SelectContent className="max-h-72">
										{sourceOptions.map(({ source, label }) => (
											<SelectItem key={source.id} value={source.id} className="text-xs">
												{label}
											</SelectItem>
										))}
									</SelectContent>
								</Select>
							</div>

							<div className="space-y-1.5">
								<span className="text-[10px] font-medium uppercase tracking-wide text-muted-foreground">
									Microphone
								</span>
								<Select
									value={microphone}
									onValueChange={setMicrophone}
									disabled={configureLocked}
								>
									<SelectTrigger className="h-9 w-full text-xs">
										<SelectValue />
									</SelectTrigger>
									<SelectContent className="max-h-64">
										<SelectItem value={NO_MIC} className="text-xs">None</SelectItem>
										{devices.map((device) => (
											<SelectItem key={device} value={device} className="text-xs">
												{device}
											</SelectItem>
										))}
									</SelectContent>
								</Select>
							</div>

							<div className="rounded-lg border border-border/40 bg-muted/20 px-3 py-2.5">
								<OptionRow
									label="Quality"
									value={fps}
									options={[
										{ value: "60", label: "High · 60 fps" },
										{ value: "30", label: "Standard · 30 fps" },
									]}
									disabled={configureLocked}
									onChange={setFps}
								/>
								<OptionRow
									label="Format"
									value={aspectRatio}
									options={[
										{ value: "native", label: "Native" },
										{ value: "16:9", label: "Landscape · 16:9" },
										{ value: "9:16", label: "Vertical · 9:16" },
										{ value: "1:1", label: "Square · 1:1" },
									]}
									disabled={configureLocked}
									onChange={setAspectRatio}
								/>
								<OptionRow
									label="Countdown"
									value={String(countdown)}
									options={[
										{ value: "0", label: "Off" },
										{ value: "3", label: "3 seconds" },
										{ value: "5", label: "5 seconds" },
									]}
									disabled={configureLocked}
									onChange={setCountdown}
								/>
								<OptionRow
									label="Motion"
									value={motionPreset}
									options={motionOptions}
									disabled={configureLocked}
									onChange={setMotionPreset}
								/>
								{motionDescription ? (
									<p className="pt-1 text-[10px] text-muted-foreground">{motionDescription}</p>
								) : null}
							</div>
						</div>
					) : null}

					{countdownRemaining !== null ? (
						<div
							className="flex flex-col items-center justify-center gap-1 rounded-lg border border-primary/40 bg-primary/10 py-6"
							role="status"
							aria-live="assertive"
						>
							<span className="font-mono text-4xl font-semibold tabular-nums">
								{countdownRemaining}
							</span>
							<span className="text-[10px] text-muted-foreground">
								Recording starts at zero.
							</span>
						</div>
					) : null}

					<div className="flex items-center justify-between rounded-lg border border-border/40 px-3 py-2">
						<span className="text-xs text-muted-foreground">{PHASE_LABEL[session.phase]}</span>
						<span className="font-mono text-sm tabular-nums">{formatElapsed(session.elapsedMs)}</span>
					</div>

					{message ? (
						<p className="rounded-md border border-destructive/40 bg-destructive/10 px-2 py-1.5 text-[11px] text-destructive" role="alert">
							{message}
						</p>
					) : null}
					{outcome?.ok ? (
						<p className="text-[11px] text-muted-foreground">Added to your timeline with motion keyframes.</p>
					) : null}
					{outcome?.warnings.length ? (
						<ul className="list-disc space-y-0.5 pl-4 text-[10px] text-muted-foreground">
							{outcome.warnings.map((warning) => <li key={warning}>{warning}</li>)}
						</ul>
					) : null}
				</div>

				<div className="flex items-center justify-end gap-2 border-t border-border/40 bg-muted/10 px-6 py-3">
					{canConfigure ? (
						<>
							<button type="button" onClick={() => onOpenChange(false)} className="h-8 rounded-md px-3 text-[11px] text-muted-foreground hover:bg-muted hover:text-foreground">
								Close
							</button>
							{countdownRemaining !== null ? (
								<button type="button" onClick={cancelCountdown} className="h-8 rounded-md border border-border/60 px-3 text-[11px] hover:bg-muted">
									Cancel
								</button>
							) : (
								<button
									type="button"
									disabled={!actions.start || busy || loading || !sourceId}
									onClick={() => void start()}
									className="h-8 rounded-md bg-primary px-4 text-[11px] font-medium text-primary-foreground transition-colors hover:bg-primary/90 disabled:pointer-events-none disabled:opacity-40"
								>
									Start recording
								</button>
							)}
						</>
					) : (
						<>
							<button type="button" disabled={!actions.cancel || busy} onClick={() => void cancel()} className="h-8 rounded-md px-3 text-[11px] text-muted-foreground hover:bg-muted disabled:opacity-40">
								Discard
							</button>
							{actions.pause ? (
								<button type="button" disabled={busy} onClick={() => void pause()} className="h-8 rounded-md border border-border/60 px-3 text-[11px] hover:bg-muted disabled:opacity-40">
									Pause
								</button>
							) : null}
							{actions.resume ? (
								<button type="button" disabled={busy} onClick={() => void resume()} className="h-8 rounded-md border border-border/60 px-3 text-[11px] hover:bg-muted disabled:opacity-40">
									Resume
								</button>
							) : null}
							<button type="button" disabled={!actions.stop || busy} onClick={() => void stop()} className="h-8 rounded-md bg-primary px-4 text-[11px] font-medium text-primary-foreground transition-colors hover:bg-primary/90 disabled:pointer-events-none disabled:opacity-40">
								Stop &amp; add
							</button>
						</>
					)}
				</div>
			</DialogContent>
		</Dialog>
	);
};

export default RecordScreenDialog;
