"use client";

/**
 * Keeps the dialog's session mirror in sync with the native recorder.
 *
 * Native pushes (`octavius://recording-state`) make phase transitions
 * immediate; a slow poll keeps the elapsed clock honest between pushes. A
 * missed tick or failed poll is harmless — the next push corrects it — so only
 * an illegal transition is reported.
 */

import { useEffect, useRef } from "react";
import { listenNativeEvent } from "../../bridge/native-event-bridge";
import type {
	NativeRecordingClient,
	NativeRecordingStatus,
} from "../../bridge/native-recording-client";

/** How often the elapsed clock is re-read while a take is running. */
const POLL_INTERVAL_MS = 500;

export interface NativeRecordingStatusOptions {
	open: boolean;
	/** True while a take is capturing or paused (polling is only then useful). */
	active: boolean;
	client: NativeRecordingClient;
	onStatus: (status: NativeRecordingStatus) => void;
	onError: (message: string) => void;
}

export function useNativeRecordingStatus({
	open,
	active,
	client,
	onStatus,
	onError,
}: NativeRecordingStatusOptions): void {
	const onStatusRef = useRef(onStatus);
	const onErrorRef = useRef(onError);
	onStatusRef.current = onStatus;
	onErrorRef.current = onError;

	useEffect(() => {
		if (!open) return;
		const unlisten = listenNativeEvent<NativeRecordingStatus>(
			"octavius://recording-state",
			(status) => {
				try {
					onStatusRef.current(status);
				} catch (error) {
					onErrorRef.current(
						error instanceof Error ? error.message : String(error),
					);
				}
			},
		);
		return () => {
			unlisten?.();
		};
	}, [open]);

	useEffect(() => {
		if (!open || !active) return;
		const timer = setInterval(() => {
			void client
				.status()
				.then((status) => {
					if (status) onStatusRef.current(status);
				})
				.catch(() => {
					// A missed tick is harmless; the next push or tick corrects it.
				});
		}, POLL_INTERVAL_MS);
		return () => clearInterval(timer);
	}, [open, active, client]);
}
