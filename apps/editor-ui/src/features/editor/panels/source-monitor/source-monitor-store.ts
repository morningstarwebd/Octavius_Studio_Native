/**
 * source-monitor-store.ts — ephemeral Source Monitor session state.
 *
 * This store is a CACHE, never a second owner of persisted state (plan
 * §5.1 owner record): open-sources list, active source, playback mirror
 * and session In/Out live here only. Persisted review metadata
 * (sourceReview checkpoints, markers, subclips) lands in Phase 2 through
 * non-undoable dispatches — nothing in this file writes project state,
 * so opening/scrubbing/switching can never dirty the project or create
 * timeline undo entries (plan §2.10/§2.11).
 *
 * All decoding/playback authority is Rust (`octavius_source_*`); this
 * store mirrors clock snapshots by polling status while playing.
 */

import { create } from "zustand";
import { driveNativeTransport } from "../../player/native-transport-driver";
import { driveNativeAudio } from "../../player/native-audio-driver";
import { engineStore } from "../../engine/engine-core";
import { dispatchEditorCommand } from "../../bridge/dispatch-facade";
import { removeSourceMarker } from "../../engine/commands";
import {
	clampMs,
	nextShuttleRate,
	snapMsToFrame,
	type PatchingState,
} from "./source-monitor-model";
import { executeSourceEdit } from "./source-edit";

import {
	buildSourceMarker,
	checkpointSourceReview,
	dispatchAddSourceMarker,
	invokeSourceMonitor as invoke,
	type SourceClockSnapshotDto,
	type SourceOpenResultDto,
} from "./source-monitor-actions";

export type { SourceStreamInfoDto } from "./source-monitor-actions";

export interface OpenSourceEntry {
	assetId: string;
	name: string;
	sessionId?: string;
	streams: import("./source-monitor-actions").SourceStreamInfoDto[];
	availability: "online" | "offline" | "audio-only";
	durationMs: number;
	fps: number;
	width: number;
	height: number;
	positionMs: number;
	inMs?: number;
	outMs?: number;
}

interface SourceMonitorState {
	openSources: OpenSourceEntry[];
	activeAssetId: string | null;
	playing: boolean;
	rate: number;
	error: string | null;
	openSource: (assetId: string, name: string) => Promise<void>;
	selectSource: (assetId: string) => Promise<void>;
	closeSource: (assetId: string) => Promise<void>;
	closeAllSources: () => Promise<void>;
	play: (rate?: number) => Promise<void>;
	pause: () => Promise<void>;
	togglePlay: () => Promise<void>;
	shuttle: (direction: 1 | -1) => Promise<void>;
	seek: (positionMs: number) => Promise<void>;
	stepFrame: (frames: number) => Promise<void>;
	setInPoint: () => void;
	setOutPoint: () => void;
	clearMarks: () => void;
	goToIn: () => Promise<void>;
	goToOut: () => Promise<void>;
	addMarker: () => void;
	gotoNextMarker: () => Promise<void>;
	gotoPrevMarker: () => Promise<void>;
	removeMarker: (id: string) => void;
	patching: PatchingState;
	setPatching: (patch: Partial<PatchingState>) => void;
	insertSelection: () => Promise<void>;
	overwriteSelection: () => Promise<void>;
}

let pollTimer: ReturnType<typeof setInterval> | null = null;

function stopPolling(): void {
	if (pollTimer) {
		clearInterval(pollTimer);
		pollTimer = null;
	}
}

function activeEntry(state: SourceMonitorState): OpenSourceEntry | undefined {
	return state.openSources.find((e) => e.assetId === state.activeAssetId);
}

export const useSourceMonitorStore = create<SourceMonitorState>((set, get) => {
	const startPolling = () => {
		stopPolling();
		pollTimer = setInterval(() => {
			const entry = activeEntry(get());
			if (!entry?.sessionId) {
				stopPolling();
				return;
			}
			void invoke<{ current: SourceClockSnapshotDto | null }>(
				"octavius_source_status",
				{ sessionId: entry.sessionId },
			)
				.then((status) => {
					const current = status.current;
					if (!current) {
						stopPolling();
						return;
					}
					set((state) => ({
						playing: current.playing,
						rate: current.rate,
						openSources: state.openSources.map((e) =>
							e.assetId === state.activeAssetId
								? { ...e, positionMs: current.positionMs }
								: e,
						),
					}));
				})
				.catch(() => stopPolling());
		}, 250);
	};

	// Phase 2 checkpoint (plan §2.11): implemented in source-monitor-actions.
	const checkpointReview = checkpointSourceReview;

	const patchActive = (patch: Partial<OpenSourceEntry>) =>
		set((state) => ({
			openSources: state.openSources.map((e) =>
				e.assetId === state.activeAssetId ? { ...e, ...patch } : e,
			),
		}));

	// Focused-monitor-only playback (plan §2.3): starting Source playback
	// pauses the Program transport. Program play does not auto-pause Source
	// here (its transport lives in native-transport-driver); Source stops
	// when the user pauses/switches. Audio focus policy lands with Phase 1b.
	const pauseProgram = () => {
		try {
			// Both legs, per the transport entrypoint parity contract:
			// pausing Program video without its audio would leak sound.
			void driveNativeTransport({ type: "pause" });
			void driveNativeAudio({ type: "pause" });
		} catch {
			// best effort only
		}
	};

	return {
		openSources: [],
		activeAssetId: null,
		playing: false,
		rate: 1,
		error: null,
		patching: { audioDestTrackIds: {} },

		openSource: async (assetId, name) => {
			const previous = get().openSources.find((e) => e.assetId === assetId);
			const reviewed = (engineStore.getState().mediaAssets ?? []).find(
				(a) => a.id === assetId,
			)?.sourceReview;
			stopPolling();
			try {
				const res = await invoke<SourceOpenResultDto>("octavius_source_open", {
					assetId,
					restorePositionMs: previous?.positionMs ?? reviewed?.lastPositionMs ?? null,
				});
				const entry: OpenSourceEntry = {
					assetId: res.assetId,
					name: previous?.name ?? name,
					sessionId: res.sessionId ?? undefined,
					availability: res.availability,
					durationMs: res.durationMs,
					fps: res.fps,
					width: res.width,
					height: res.height,
					streams: res.streams ?? [],
					positionMs: res.positionMs,
					inMs: previous?.inMs ?? reviewed?.inMs,
					outMs: previous?.outMs ?? reviewed?.outMs,
				};
				set((state) => ({
					openSources: [
						...state.openSources.filter((e) => e.assetId !== assetId),
						entry,
					],
					activeAssetId: assetId,
					playing: false,
					rate: 1,
					error: res.error,
				}));
				if (res.sessionId) startPolling();
			} catch (error) {
				set({ error: error instanceof Error ? error.message : String(error) });
			}
		},

		selectSource: async (assetId) => {
			const entry = get().openSources.find((e) => e.assetId === assetId);
			if (!entry) return;
			if (entry.assetId === get().activeAssetId && entry.sessionId) {
				await get().seek(entry.positionMs);
				return;
			}
			await get().openSource(assetId, entry.name);
		},

		closeSource: async (assetId) => {
			const entry = get().openSources.find((e) => e.assetId === assetId);
			const wasActive = entry?.assetId === get().activeAssetId;
			if (wasActive && entry) {
				checkpointReview(entry.assetId, { lastPositionMs: entry.positionMs });
			}
			if (entry?.sessionId) {
				void invoke("octavius_source_close", {
					sessionId: entry.sessionId,
				}).catch(() => {});
			}
			const remaining = get().openSources.filter((e) => e.assetId !== assetId);
			set({
				openSources: remaining,
				activeAssetId: wasActive ? null : get().activeAssetId,
				playing: wasActive ? false : get().playing,
				rate: wasActive ? 1 : get().rate,
			});
			if (wasActive) {
				stopPolling();
				const next = remaining[remaining.length - 1];
				if (next) await get().openSource(next.assetId, next.name);
			}
		},

		closeAllSources: async () => {
			const entry = activeEntry(get());
			if (entry) checkpointReview(entry.assetId, { lastPositionMs: entry.positionMs });
			stopPolling();
			if (entry?.sessionId) {
				await invoke("octavius_source_close", {
					sessionId: entry.sessionId,
				}).catch(() => {});
			}
			set({ openSources: [], activeAssetId: null, playing: false, rate: 1 });
		},

		play: async (rate) => {
			const entry = activeEntry(get());
			if (!entry?.sessionId) return;
			pauseProgram();
			const nextRate = rate ?? get().rate ?? 1;
			try {
				await invoke<SourceClockSnapshotDto>("octavius_source_play", {
					sessionId: entry.sessionId,
					rate: nextRate === 0 ? 1 : nextRate,
				});
				set({ playing: true, rate: nextRate === 0 ? 1 : nextRate, error: null });
			} catch (error) {
				set({ error: error instanceof Error ? error.message : String(error) });
			}
		},

		pause: async () => {
			const entry = activeEntry(get());
			if (!entry?.sessionId) return;
			try {
				const snap = await invoke<SourceClockSnapshotDto>(
					"octavius_source_pause",
					{ sessionId: entry.sessionId },
				);
				set({ playing: false, rate: snap.rate });
				patchActive({ positionMs: snap.positionMs });
				checkpointReview(entry.assetId, { lastPositionMs: snap.positionMs }, true);
			} catch (error) {
				set({ error: error instanceof Error ? error.message : String(error) });
			}
		},

		togglePlay: async () => {
			if (get().playing) await get().pause();
			else await get().play(1);
		},

		shuttle: async (direction) => {
			await get().play(nextShuttleRate(get().playing ? get().rate : 0, direction));
		},

		seek: async (positionMs) => {
			const entry = activeEntry(get());
			if (!entry?.sessionId) return;
			const clamped = clampMs(positionMs, entry.durationMs);
			patchActive({ positionMs: clamped });
			try {
				const snap = await invoke<SourceClockSnapshotDto>(
					"octavius_source_seek",
					{ sessionId: entry.sessionId, positionMs: clamped },
				);
				patchActive({ positionMs: snap.positionMs });
			} catch (error) {
				set({ error: error instanceof Error ? error.message : String(error) });
			}
		},

		stepFrame: async (frames) => {
			const entry = activeEntry(get());
			if (!entry?.sessionId) return;
			try {
				const snap = await invoke<SourceClockSnapshotDto>(
					"octavius_source_step_frame",
					{ sessionId: entry.sessionId, frames },
				);
				set({ playing: false });
				patchActive({ positionMs: snap.positionMs });
			} catch (error) {
				set({ error: error instanceof Error ? error.message : String(error) });
			}
		},

		setInPoint: () => {
			const entry = activeEntry(get());
			if (!entry) return;
			const snapped = snapMsToFrame(entry.positionMs, entry.fps);
			const clearOut = entry.outMs != null && snapped > entry.outMs;
			patchActive(clearOut ? { inMs: snapped, outMs: undefined } : { inMs: snapped });
			checkpointReview(
				entry.assetId,
				clearOut ? { inMs: snapped, outMs: undefined } : { inMs: snapped },
			);
		},

		setOutPoint: () => {
			const entry = activeEntry(get());
			if (!entry) return;
			const snapped = snapMsToFrame(entry.positionMs, entry.fps);
			const clearIn = entry.inMs != null && snapped < entry.inMs;
			patchActive(clearIn ? { inMs: undefined, outMs: snapped } : { outMs: snapped });
			checkpointReview(
				entry.assetId,
				clearIn ? { inMs: undefined, outMs: snapped } : { outMs: snapped },
			);
		},

		clearMarks: () => {
			const entry = activeEntry(get());
			patchActive({ inMs: undefined, outMs: undefined });
			if (entry) checkpointReview(entry.assetId, { inMs: undefined, outMs: undefined });
		},

		goToIn: async () => {
			const entry = activeEntry(get());
			if (entry?.inMs != null) await get().seek(entry.inMs);
		},

		goToOut: async () => {
			const entry = activeEntry(get());
			if (entry?.outMs != null) await get().seek(entry.outMs);
		},

		addMarker: () => {
			const entry = activeEntry(get());
			if (!entry) return;
			const existingCount = (engineStore.getState().sourceMarkers ?? []).filter(
				(m) => m.assetId === entry.assetId,
			).length;
			const marker = buildSourceMarker(
				entry.assetId,
				snapMsToFrame(entry.positionMs, entry.fps),
				existingCount,
			);
			dispatchAddSourceMarker(marker);
			patchActive({});
		},

		gotoNextMarker: async () => {
			const entry = activeEntry(get());
			if (!entry) return;
			const markers = (engineStore.getState().sourceMarkers ?? [])
				.filter((m) => m.assetId === entry.assetId)
				.sort((a, b) => a.positionMs - b.positionMs);
			const target = markers.find((m) => m.positionMs > entry.positionMs + 0.5);
			if (target) await get().seek(target.positionMs);
		},

		gotoPrevMarker: async () => {
			const entry = activeEntry(get());
			if (!entry) return;
			const markers = (engineStore.getState().sourceMarkers ?? [])
				.filter((m) => m.assetId === entry.assetId)
				.sort((a, b) => b.positionMs - a.positionMs);
			const target = markers.find((m) => m.positionMs < entry.positionMs - 0.5);
			if (target) await get().seek(target.positionMs);
		},

		removeMarker: (id) => {
			// Mirror the marker removal to the native store; `skipHistory` keeps
			// it out of the local undo stack (Rust owns the exclusion).
			void dispatchEditorCommand(removeSourceMarker(id), { skipHistory: true });
			patchActive({});
		},

		setPatching: (patch) =>
			set((s) => ({
				patching: {
					...s.patching,
					...patch,
					audioDestTrackIds: {
						...s.patching.audioDestTrackIds,
						...(patch.audioDestTrackIds ?? {}),
					},
				},
			})),

		insertSelection: async () => {
			const s = get();
			const entry = activeEntry(s);
			if (!entry) return;
			const r = await executeSourceEdit("insert", entry, s.patching);
			set({ error: r.ok ? null : r.error });
		},

		overwriteSelection: async () => {
			const s = get();
			const entry = activeEntry(s);
			if (!entry) return;
			const r = await executeSourceEdit("overwrite", entry, s.patching);
			set({ error: r.ok ? null : r.error });
		},
	};
});
