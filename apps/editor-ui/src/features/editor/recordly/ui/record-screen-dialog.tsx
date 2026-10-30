"use client";

/**
 * Screen capture dialog.
 *
 * Presentational only: the session state and the command intents live in
 * `useRecordingDialog`. Every button is gated by the same action table the hook
 * mirrors from the Rust transition table, so an illegal click cannot be
 * attempted and a rejected command is still shown as a typed message.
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
import { OptionRow, ToggleRow } from "./controls";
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

export interface RecordScreenDialogProps {
	open: boolean;
	onOpenChange: (open: boolean) => void;
	/** Injectable for tests; defaults to the real IPC client. */
	client?: NativeRecordingClient;
	/** Injectable ingest; defaults to the real adapter. */
	ingest?: (result: NativeRecordingResult) => Promise<RecordingIngestOutcome>;
	/** Notified once a finished take has been ingested. */
	onIngested?: (outcome: RecordingIngestOutcome) => void;
}

export const RecordScreenDialog: React.FC<RecordScreenDialogProps> = ({
	open,
	onOpenChange,
	client,
	ingest,
	onIngested,
}) => {
	const model = useRecordingDialog({
		open,
		onOpenChange,
		client,
		ingest,
		onIngested,
	});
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
		systemAudio,
		setSystemAudio,
		countdown,
		setCountdown,
		autoApplyZooms,
		setAutoApplyZooms,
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
		saveDiagnostics,
		importRecording,
		handleOpenChange,
	} = model;

	const configureLocked = !canConfigure || busy || countdownRemaining !== null;
	const importInputRef = React.useRef<HTMLInputElement>(null);

	return (
		<Dialog open={open} onOpenChange={handleOpenChange}>
			<DialogContent className="max-w-md">
				<DialogHeader>
					<DialogTitle className="text-sm">Record your screen</DialogTitle>
					<DialogDescription className="text-[11px]">
						Captures a display or window and adds it to your media library and
						timeline, with the pointer replayed from telemetry.
					</DialogDescription>
				</DialogHeader>

				<input
					ref={importInputRef}
					type="file"
					multiple
					accept="video/*,.mp4,.mov,.mkv,.webm,.json"
					className="hidden"
					onChange={(event) => {
						const files = Array.from(event.target.files ?? []);
						event.target.value = "";
						if (files.length) void importRecording(files);
					}}
				/>

				<div className="space-y-3">
					{capabilities?.nativeCapture ? (
						<>
							<div className="space-y-1">
								<span className="text-[11px] text-muted-foreground">
									Source
								</span>
								<Select
									value={sourceId}
									onValueChange={setSourceId}
									disabled={configureLocked || loading}
								>
									<SelectTrigger className="h-7 w-full text-[11px]">
										<SelectValue
											placeholder={
												loading
													? "Looking for displays and windows…"
													: "Choose a source"
											}
										/>
									</SelectTrigger>
									<SelectContent className="max-h-72">
										{sourceOptions.map(({ source, label }) => (
											<SelectItem
												key={source.id}
												value={source.id}
												className="text-[11px]"
											>
												{label}
											</SelectItem>
										))}
									</SelectContent>
								</Select>
							</div>

							<div className="space-y-1">
								<span className="text-[11px] text-muted-foreground">
									Microphone
								</span>
								<Select
									value={microphone}
									onValueChange={setMicrophone}
									disabled={configureLocked}
								>
									<SelectTrigger className="h-7 w-full text-[11px]">
										<SelectValue />
									</SelectTrigger>
									<SelectContent className="max-h-72">
										<SelectItem value={NO_MIC} className="text-[11px]">
											No microphone
										</SelectItem>
										{devices.map((device) => (
											<SelectItem
												key={device}
												value={device}
												className="text-[11px]"
											>
												{device}
											</SelectItem>
										))}
									</SelectContent>
								</Select>
							</div>

							<OptionRow
								label="Frame rate"
								value={fps}
								options={[
									{ value: "30", label: "30 fps" },
									{ value: "60", label: "60 fps" },
								]}
								disabled={configureLocked}
								onChange={setFps}
							/>
							<OptionRow
								label="Countdown"
								value={String(countdown)}
								options={[
									{ value: "0", label: "Off" },
									{ value: "3", label: "3 s" },
									{ value: "5", label: "5 s" },
									{ value: "10", label: "10 s" },
								]}
								disabled={configureLocked}
								onChange={setCountdown}
							/>
							<ToggleRow
								label="System audio"
								value={systemAudio}
								disabled={!capabilities.systemAudio || configureLocked}
								onChange={setSystemAudio}
							/>
							<ToggleRow
								label="Auto-zoom on new recordings"
								value={autoApplyZooms}
								disabled={configureLocked}
								onChange={setAutoApplyZooms}
							/>
							{capabilities.systemAudio ? null : (
								<p className="text-[10px] text-muted-foreground">
									System audio capture is not available on this platform.
								</p>
							)}
						</>
					) : null}

					{countdownRemaining !== null ? (
						<div
							className="flex flex-col items-center justify-center gap-1 rounded-md border border-primary/40 bg-primary/10 py-5"
							role="status"
							aria-live="assertive"
						>
							<span className="font-mono text-3xl font-semibold tabular-nums">
								{countdownRemaining}
							</span>
							<span className="text-[10px] text-muted-foreground">
								Recording starts when the count reaches zero.
							</span>
						</div>
					) : null}

					<div className="flex items-center justify-between rounded-md border border-border/50 bg-muted/30 px-3 py-2">
						<span className="text-[11px] text-muted-foreground">
							{PHASE_LABEL[session.phase]}
						</span>
						<span className="font-mono text-sm tabular-nums">
							{formatElapsed(session.elapsedMs)}
						</span>
					</div>

					{message ? (
						<p
							className="rounded-md border border-destructive/40 bg-destructive/10 px-2 py-1.5 text-[11px] text-destructive"
							role="alert"
						>
							{message}
						</p>
					) : null}

					{outcome?.ok ? (
						<p className="text-[11px] text-muted-foreground">
							Added to your media library and timeline.
						</p>
					) : null}
					{outcome?.warnings.length ? (
						<ul className="list-disc space-y-0.5 pl-4 text-[10px] text-muted-foreground">
							{outcome.warnings.map((warning) => (
								<li key={warning}>{warning}</li>
							))}
						</ul>
					) : null}

					<div className="flex items-center justify-end gap-2 pt-1">
						{canConfigure ? (
							<>
								<button
									type="button"
									disabled={busy || loading || countdownRemaining !== null}
									onClick={() => void saveDiagnostics()}
									className="h-8 rounded-md px-3 text-[11px] text-muted-foreground hover:bg-muted hover:text-foreground disabled:pointer-events-none disabled:opacity-40"
								>
									Save diagnostics…
								</button>
								<button
									type="button"
									disabled={busy || countdownRemaining !== null}
									onClick={() => importInputRef.current?.click()}
									className="h-8 rounded-md px-3 text-[11px] text-muted-foreground hover:bg-muted hover:text-foreground disabled:pointer-events-none disabled:opacity-40"
								>
									Import recording…
								</button>
								<button
									type="button"
									onClick={() => onOpenChange(false)}
									className="h-8 rounded-md px-3 text-[11px] text-muted-foreground hover:bg-muted hover:text-foreground"
								>
									Close
								</button>
								{countdownRemaining !== null ? (
									<button
										type="button"
										onClick={cancelCountdown}
										className="h-8 rounded-md border border-border/60 px-3 text-[11px] hover:bg-muted"
									>
										Cancel countdown
									</button>
								) : (
									<button
										type="button"
										disabled={!actions.start || busy || loading || !sourceId}
										onClick={() => void start()}
										className="h-8 rounded-md bg-primary px-3 text-[11px] font-medium text-primary-foreground transition-colors hover:bg-primary/90 disabled:pointer-events-none disabled:opacity-40"
									>
										Start recording
									</button>
								)}
							</>
						) : (
							<>
								<button
									type="button"
									disabled={busy}
									onClick={() => void saveDiagnostics()}
									className="h-8 rounded-md px-3 text-[11px] text-muted-foreground hover:bg-muted hover:text-foreground disabled:pointer-events-none disabled:opacity-40"
								>
									Save diagnostics…
								</button>
								<button
									type="button"
									disabled={!actions.cancel || busy}
									onClick={() => void cancel()}
									className="h-8 rounded-md px-3 text-[11px] text-muted-foreground hover:bg-muted hover:text-foreground disabled:pointer-events-none disabled:opacity-40"
								>
									Discard
								</button>
								{actions.pause ? (
									<button
										type="button"
										disabled={busy}
										onClick={() => void pause()}
										className="h-8 rounded-md border border-border/60 px-3 text-[11px] hover:bg-muted disabled:pointer-events-none disabled:opacity-40"
									>
										Pause
									</button>
								) : null}
								{actions.resume ? (
									<button
										type="button"
										disabled={busy}
										onClick={() => void resume()}
										className="h-8 rounded-md border border-border/60 px-3 text-[11px] hover:bg-muted disabled:pointer-events-none disabled:opacity-40"
									>
										Resume
									</button>
								) : null}
								<button
									type="button"
									disabled={!actions.stop || busy}
									onClick={() => void stop()}
									className="h-8 rounded-md bg-primary px-3 text-[11px] font-medium text-primary-foreground transition-colors hover:bg-primary/90 disabled:pointer-events-none disabled:opacity-40"
								>
									Stop &amp; add
								</button>
							</>
						)}
					</div>
				</div>
			</DialogContent>
		</Dialog>
	);
};

export default RecordScreenDialog;
