"use client";

/**
 * State and intents for the screen-capture dialog.
 *
 * The native session owns the capture; this hook only mirrors its state and
 * forwards intents. Every action is gated by `recordingActions`, which mirrors
 * the Rust transition table, so an illegal click cannot be attempted and a
 * rejected command is still surfaced as a typed message rather than a silent
 * no-op.
 *
 * Closing is refused while a take is in flight: closing would leave the
 * encoder running with no UI to stop it. The user stops (and ingests) or
 * discards first.
 *
 * The capture choices (frame rate, microphone, system audio, countdown) are
 * app preferences owned by `model/recording-preferences`; this hook reads them
 * once and writes them back on every change. The countdown is presentation
 * only — the native session starts when the count reaches zero, and cancelling
 * it means the encoder was never launched.
 */

import { useEffect, useMemo, useRef, useState } from "react";
import {
	type NativeRecordingCapabilities,
	type NativeRecordingClient,
	type NativeRecordingResult,
	type NativeRecordingSource,
	type NativeRecordingStatus,
	type RecordingOutcome,
	nativeRecordingClient,
} from "../../bridge/native-recording-client";
import {
	importRecordingFile,
	isRecordingFile,
	isSidecarFile,
} from "../adapters/recording-import";
import { ingestRecording } from "../adapters/recording-ingest";
import type { RecordingIngestOutcome } from "../adapters/recording-ingest";
import { NO_MIC, asCountdown, asFps } from "../model/recording-preferences";
import {
	INITIAL_RECORDING_SESSION,
	type RecordingSessionState,
	applyNativeStatus,
	recordingActions,
} from "../model/recording-session";
import { useNativeRecordingStatus } from "./use-native-recording-status";
import { useRecordingPreferencesState } from "./use-recording-preferences";

export { NO_MIC };

const OFF_SHELL = "Screen recording is available in the desktop app.";

function messageOf(error: unknown): string {
	return error instanceof Error ? error.message : String(error);
}

function sourceLabel(source: NativeRecordingSource): string {
	const size = `${source.width}×${source.height}`;
	if (source.kind === "window") {
		return source.appName
			? `${source.title} — ${source.appName} (${size})`
			: `${source.title} (${size})`;
	}
	return `${source.title} (${size})`;
}

export interface RecordingDialogOptions {
	open: boolean;
	onOpenChange: (open: boolean) => void;
	/** Injectable for tests; defaults to the real IPC client. */
	client?: NativeRecordingClient;
	/** Injectable ingest; defaults to the real adapter. */
	ingest?: (result: NativeRecordingResult) => Promise<RecordingIngestOutcome>;
	/** Injectable file import; defaults to the real adapter. */
	importFile?: (
		video: File,
		sidecar: File | null,
	) => Promise<RecordingIngestOutcome>;
	/** Notified once a finished take has been ingested. */
	onIngested?: (outcome: RecordingIngestOutcome) => void;
}

export function useRecordingDialog({
	open,
	onOpenChange,
	client = nativeRecordingClient,
	ingest = ingestRecording,
	importFile = importRecordingFile,
	onIngested,
}: RecordingDialogOptions) {
	const [capabilities, setCapabilities] =
		useState<NativeRecordingCapabilities | null>(null);
	const [sources, setSources] = useState<NativeRecordingSource[]>([]);
	const [devices, setDevices] = useState<string[]>([]);
	const [sourceId, setSourceId] = useState("");
	const {
		preferences,
		setPreferences,
		update: updatePreferences,
	} = useRecordingPreferencesState();
	const [countdownRemaining, setCountdownRemaining] = useState<number | null>(
		null,
	);
	const countdownTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
	const [session, setSession] = useState<RecordingSessionState>(
		INITIAL_RECORDING_SESSION,
	);
	const [message, setMessage] = useState<string | null>(null);
	const [outcome, setOutcome] = useState<RecordingIngestOutcome | null>(null);
	const [busy, setBusy] = useState(false);
	const [loading, setLoading] = useState(false);

	const { fps, microphone, systemAudio, countdown, autoApplyZooms } =
		preferences;

	useEffect(
		() => () => {
			if (countdownTimer.current) clearTimeout(countdownTimer.current);
		},
		[],
	);

	// Load capabilities + pickers whenever the dialog opens.
	useEffect(() => {
		if (!open) return;
		let cancelled = false;
		setLoading(true);
		setMessage(null);
		setOutcome(null);
		setSession(INITIAL_RECORDING_SESSION);
		if (countdownTimer.current) {
			clearTimeout(countdownTimer.current);
			countdownTimer.current = null;
		}
		setCountdownRemaining(null);

		void (async () => {
			const caps = await client.capabilities();
			if (cancelled) return;
			setCapabilities(caps);
			if (!caps) {
				setMessage(OFF_SHELL);
				setLoading(false);
				return;
			}
			if (!caps.nativeCapture) {
				setMessage(caps.reason ?? "Native screen capture is unavailable.");
				setLoading(false);
				return;
			}
			const [sourceOutcome, deviceList] = await Promise.all([
				client.sources(),
				client.audioDevices(),
			]);
			if (cancelled) return;
			if (sourceOutcome?.ok) {
				setSources(sourceOutcome.value);
				setSourceId((current) => current || sourceOutcome.value[0]?.id || "");
			} else if (sourceOutcome) {
				setMessage(sourceOutcome.error.message);
			}
			setDevices(deviceList ?? []);
			// A remembered microphone that is gone must not make start fail.
			if (deviceList && deviceList.length > 0) {
				setPreferences((current) =>
					current.microphone === NO_MIC ||
					deviceList.includes(current.microphone)
						? current
						: { ...current, microphone: NO_MIC },
				);
			}
			setLoading(false);
		})().catch((error: unknown) => {
			if (cancelled) return;
			setLoading(false);
			setMessage(messageOf(error));
		});

		return () => {
			cancelled = true;
		};
	}, [open, client]);

	// Status pushes keep transitions immediate; the hook's tick keeps the clock
	// honest between pushes.
	const active = session.phase === "capturing" || session.phase === "paused";
	useNativeRecordingStatus({
		open,
		active,
		client,
		onStatus: (status) => setSession(applyNativeStatus(status)),
		onError: setMessage,
	});

	const actions = recordingActions(session.phase);
	const canConfigure =
		session.phase === "idle" ||
		session.phase === "completed" ||
		session.phase === "cancelled" ||
		session.phase === "failed";

	const sourceOptions = useMemo(
		() => sources.map((source) => ({ source, label: sourceLabel(source) })),
		[sources],
	);

	const applyStatus = (
		result: RecordingOutcome<NativeRecordingStatus> | null,
	) => {
		if (!result) {
			setMessage(OFF_SHELL);
			return;
		}
		if (result.ok) setSession(applyNativeStatus(result.value));
		else setMessage(result.error.message);
	};

	const withBusy = async (work: () => Promise<void>) => {
		setBusy(true);
		setMessage(null);
		try {
			await work();
		} catch (error) {
			setMessage(messageOf(error));
		} finally {
			setBusy(false);
		}
	};

	const cancelCountdown = () => {
		if (countdownTimer.current) {
			clearTimeout(countdownTimer.current);
			countdownTimer.current = null;
		}
		setCountdownRemaining(null);
	};

	const runCapture = () =>
		withBusy(async () => {
			if (!sourceId) {
				setMessage("Choose a display or window to record.");
				return;
			}
			setOutcome(null);
			const result = await client.start({
				sourceId,
				fps: Number(fps),
				microphone: microphone === NO_MIC ? undefined : microphone,
				systemAudio: systemAudio && capabilities?.systemAudio === true,
			});
			applyStatus(result);
		});

	/**
	 * Count the chosen pre-roll down, then take the exact zero-delay path. The
	 * encoder is only launched when the last tick fires, so cancelling means
	 * no session ever existed.
	 */
	const start = () => {
		if (!sourceId) {
			setMessage("Choose a display or window to record.");
			return;
		}
		if (countdown === 0) {
			void runCapture();
			return;
		}
		cancelCountdown();
		setMessage(null);
		setOutcome(null);
		let remaining: number = countdown;
		setCountdownRemaining(remaining);
		const tick = () => {
			remaining -= 1;
			if (remaining <= 0) {
				countdownTimer.current = null;
				setCountdownRemaining(null);
				void runCapture();
				return;
			}
			setCountdownRemaining(remaining);
			countdownTimer.current = setTimeout(tick, 1000);
		};
		countdownTimer.current = setTimeout(tick, 1000);
	};

	const pause = () => withBusy(async () => applyStatus(await client.pause()));
	const resume = () => withBusy(async () => applyStatus(await client.resume()));
	const cancel = () =>
		withBusy(async () => {
			applyStatus(await client.cancel());
			setOutcome(null);
		});

	const stop = () =>
		withBusy(async () => {
			const stopped = await client.stop();
			if (!stopped) {
				setMessage(OFF_SHELL);
				return;
			}
			if (!stopped.ok) {
				setMessage(stopped.error.message);
				return;
			}
			const result = stopped.value;
			setSession({
				phase: "completed",
				sessionId: result.sessionId,
				elapsedMs: result.durationMs,
				error: null,
			});
			const ingested = await ingest(result);
			setOutcome(ingested);
			onIngested?.(ingested);
			if (!ingested.ok) setMessage(ingested.error);
		});

	/**
	 * Save the live/last session's diagnostics through the native save dialog.
	 * The encoder log is preserved past ingest, so this stays available after
	 * the take (or a failed take) has been imported.
	 */
	const saveDiagnostics = () =>
		withBusy(async () => {
			const saved = await client.saveDiagnostics();
			if (!saved) {
				setMessage(OFF_SHELL);
				return;
			}
			if (!saved.ok) {
				setMessage(saved.error.message);
				return;
			}
			setMessage(
				saved.value
					? `Diagnostics saved to ${saved.value}`
					: "Diagnostics save cancelled.",
			);
		});

	// Never strand a running encoder behind a closed dialog.
	const handleOpenChange = (next: boolean) => {
		if (!next && countdownRemaining !== null) cancelCountdown();
		if (!next && !canConfigure) return;
		onOpenChange(next);
	};

	/**
	 * Adopt picked files: the first video is the footage, a `.json` file is its
	 * telemetry sidecar. Both go through the same adopt step a live take uses.
	 */
	const importRecording = (files: File[]) =>
		withBusy(async () => {
			const video = files.find(isRecordingFile);
			const sidecar = files.find(isSidecarFile) ?? null;
			if (!video) {
				setMessage(
					"Pick a video file, and optionally its .json telemetry sidecar.",
				);
				return;
			}
			setOutcome(null);
			const result = await importFile(video, sidecar);
			setOutcome(result);
			onIngested?.(result);
			if (!result.ok) setMessage(result.error);
		});

	return {
		capabilities,
		sourceOptions,
		devices,
		sourceId,
		setSourceId,
		microphone,
		setMicrophone: (value: string) => updatePreferences({ microphone: value }),
		fps,
		setFps: (value: string) => updatePreferences({ fps: asFps(value) }),
		systemAudio,
		setSystemAudio: (value: boolean) =>
			updatePreferences({ systemAudio: value }),
		countdown,
		setCountdown: (value: string) =>
			updatePreferences({ countdown: asCountdown(value) }),
		autoApplyZooms,
		setAutoApplyZooms: (value: boolean) =>
			updatePreferences({ autoApplyZooms: value }),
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
	};
}

export type RecordingDialogModel = ReturnType<typeof useRecordingDialog>;
