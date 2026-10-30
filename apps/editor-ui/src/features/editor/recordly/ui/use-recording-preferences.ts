"use client";

/**
 * Remembered capture choices as React state.
 *
 * The parser/writer live in `model/recording-preferences`; this hook only keeps
 * a live copy for the dialog and mirrors every change back to storage, so a
 * half-configured dialog survives closing it.
 */

import { useEffect, useState } from "react";
import {
	type RecordingPreferences,
	readRecordingPreferences,
	writeRecordingPreferences,
} from "../model/recording-preferences";

export interface RecordingPreferencesState {
	preferences: RecordingPreferences;
	/** Raw setter, for repairs the dialog performs (e.g. a vanished device). */
	setPreferences: React.Dispatch<React.SetStateAction<RecordingPreferences>>;
	/** Merge a patch into the current preferences. */
	update: (patch: Partial<RecordingPreferences>) => void;
}

export function useRecordingPreferencesState(): RecordingPreferencesState {
	const [preferences, setPreferences] = useState(readRecordingPreferences);

	useEffect(() => {
		writeRecordingPreferences(preferences);
	}, [preferences]);

	const update = (patch: Partial<RecordingPreferences>) => {
		setPreferences((current) => ({ ...current, ...patch }));
	};

	return { preferences, setPreferences, update };
}
