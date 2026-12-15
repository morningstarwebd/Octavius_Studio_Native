/**
 * source-edit.ts — Source Monitor Insert/Overwrite execution (Phase 3).
 *
 * Builds timeline clip(s) from the active source entry + patching
 * resolution, plans via the pure planners (`timeline/source-insert.ts`,
 * `timeline/timeline-overwrite.ts`), then applies ONE atomic batch:
 * local beginBatch/endBatch (one undo entry) + native replay inside one
 * native batch with cancel-restore on decline (audio-range-ops pattern;
 * verbatim replay is safe here — every command carries explicit ids, no
 * SPLIT_CLIP minting). Validation happens before any dispatch: a locked
 * or mismatched destination rejects with zero commands applied.
 * Source selection/playhead focus is preserved after the edit.
 */

import {
	engineStore,
	nanoid,
	type Clip,
	type EditorCommand,
	type UploadedFile,
} from "../../engine/engine-core";
import { addClip } from "../../engine/commands";
import { preferredMediaSrc } from "../../bridge/native-asset-url";
import { nativeContentRouter } from "../../bridge/native-content-driver";
import { nativePersistenceClient } from "../../bridge/native-persistence-client";
import { hydrateFromNativeProject } from "../../bridge/native-authority-hydrate";
import { replayRecordedBatch } from "../../engine/audio-range-replay";
import { planInsertCommands } from "../../timeline/source-insert";
import { planOverwriteCommands } from "../../timeline/timeline-overwrite";
import {
	effectiveRange,
	resolvePatching,
	type PatchingState,
	type ResolvedPatching,
} from "./source-monitor-model";
import type { OpenSourceEntry } from "./source-monitor-store";

export type SourceEditKind = "insert" | "overwrite";

export type SourceEditResult =
	| {
			ok: true;
			placedClipIds: string[];
			shiftedLockedTrackIds: string[];
			removedTransitionIds: string[];
	  }
	| { ok: false; error: string };

const EPSILON_MS = 0.5;

function knownPositive(raw: unknown): number | undefined {
	return typeof raw === "number" && Number.isFinite(raw) && raw > 0 ? raw : undefined;
}

function defaultTransform(): Clip["transform"] {
	return {
		x: 0,
		y: 0,
		scaleX: 1,
		scaleY: 1,
		rotate: 0,
		opacity: 1,
		flipX: false,
		flipY: false,
		anchorX: 0.5,
		anchorY: 0.5,
	};
}

/**
 * Build the timeline clip(s) for resolved placements at `atMs`.
 * Video clip mirrors `addFileToTimeline`'s shape exactly; the audio
 * companion references the SAME asset (no extracted WAV) and the video
 * clip is muted (volume 0) whenever a companion is placed, matching the
 * extraction flow's landing state.
 */
export function buildSourceClips(
	upload: UploadedFile,
	entry: OpenSourceEntry,
	resolved: ResolvedPatching,
	atMs: number,
): Clip[] {
	const range = effectiveRange(entry.inMs, entry.outMs, entry.durationMs);
	const durationMs = range.toMs - range.fromMs;
	const playableSrc =
		preferredMediaSrc({ nativePath: upload.nativePath, objectUrl: upload.objectUrl }) ||
		upload.objectUrl ||
		"";
	const sourceDurationSec = knownPositive((upload as any).duration);
	const groupId =
		resolved.video && resolved.audio.length > 0 ? nanoid() : undefined;
	const clips: Clip[] = [];

	if (resolved.video) {
		clips.push({
			id: nanoid(),
			type: upload.type === "audio" ? "audio" : upload.type === "image" ? "image" : "video",
			trackId: resolved.video.trackId,
			assetId: upload.id,
			name: upload.fileName,
			display: { from: atMs, to: atMs + durationMs },
			trim: { from: range.fromMs, to: range.toMs },
			transform: defaultTransform(),
			details: {
				src: playableSrc,
				...(upload.nativePath ? { nativePath: upload.nativePath } : {}),
				width: upload.width ?? 0,
				height: upload.height ?? 0,
				name: upload.fileName,
				volume: resolved.audio.length > 0 ? 0 : 100,
				playbackRate: 1,
			},
			appliedEffects: [],
			effectIds: [],
			keyframeIds: [],
			sourceFps: knownPositive((upload as any).fps),
			sourceDuration: sourceDurationSec,
			insertionIn: range.fromMs,
			insertionOut: range.toMs,
			linkGroupId: groupId,
			metadata: {
				previewUrl: upload.type === "video" ? playableSrc : undefined,
				duration: sourceDurationSec,
				width: upload.width,
				height: upload.height,
				fps: knownPositive((upload as any).fps),
			},
		});
	}

	for (const a of resolved.audio) {
		clips.push({
			id: nanoid(),
			type: "audio",
			trackId: a.trackId,
			assetId: upload.id,
			name: upload.fileName,
			display: { from: atMs, to: atMs + durationMs },
			trim: { from: range.fromMs, to: range.toMs },
			transform: defaultTransform(),
			details: {
				src: playableSrc,
				...(upload.nativePath ? { nativePath: upload.nativePath } : {}),
				width: 0,
				height: 0,
				name: upload.fileName,
				volume: 100,
				playbackRate: 1,
				audioSourceType: "extracted",
			},
			appliedEffects: [],
			effectIds: [],
			keyframeIds: [],
			sourceFps: knownPositive((upload as any).fps),
			sourceDuration: sourceDurationSec,
			insertionIn: range.fromMs,
			insertionOut: range.toMs,
			linkGroupId: groupId,
			metadata: { duration: sourceDurationSec },
		});
	}

	return clips;
}

export async function executeSourceEdit(
	kind: SourceEditKind,
	entry: OpenSourceEntry,
	patching: PatchingState,
): Promise<SourceEditResult> {
	const state = engineStore.getState();
	const upload = (state.uploads ?? []).find((u) => u.id === entry.assetId);
	if (!upload) {
		return { ok: false, error: "MediaMissing: source asset is not in the project library" };
	}
	if (entry.availability === "offline") {
		return { ok: false, error: "MediaOffline: source file cannot be resolved" };
	}
	const range = effectiveRange(entry.inMs, entry.outMs, entry.durationMs);
	if (!(range.toMs - range.fromMs > EPSILON_MS)) {
		return { ok: false, error: "InvalidRange: select a source In/Out range first" };
	}
	if (knownPositive((upload as any).duration) == null && upload.type !== "image") {
		return {
			ok: false,
			error:
				"Media duration is unknown — the file imported but its length could not be determined. Please re-import or re-probe the file.",
		};
	}
	const sequence = state.sequences[state.rootSequenceId];
	if (!sequence) {
		return { ok: false, error: "NoSequence: active sequence not found" };
	}
	const resolvedResult = resolvePatching(
		state.tracks as Record<string, any>,
		sequence.trackIds,
		entry.streams ?? [],
		patching,
	);
	if (!resolvedResult.ok) {
		return { ok: false, error: resolvedResult.error };
	}
	const atMs = Math.max(0, state.ui?.playheadTime ?? 0);
	const clips = buildSourceClips(upload, entry, resolvedResult.resolved, atMs);
	if (clips.length === 0) {
		return { ok: false, error: "NothingToPlace: no enabled source streams" };
	}

	// Insert planning is pure against pre-edit state; overwrite planning
	// runs after local placement (drag-drop precedent), inside the same
	// local batch so the whole edit is one undo entry on both legs.
	let insertPlan: ReturnType<typeof planInsertCommands> | null = null;
	if (kind === "insert") {
		insertPlan = planInsertCommands(state, clips, atMs);
		if (!insertPlan.ok) return { ok: false, error: insertPlan.error };
	}

	const collected: EditorCommand[] = [];
	engineStore.beginBatch();
	try {
		const initial: EditorCommand[] =
			kind === "insert" && insertPlan?.ok
				? insertPlan.commands
				: clips.map((c) => addClip(c, c.trackId));
		for (const cmd of initial) {
			collected.push(cmd);
			engineStore.dispatch(cmd);
		}
		if (kind === "overwrite") {
			const planned = planOverwriteCommands(
				engineStore.getState(),
				clips.map((c) => c.id),
			);
			for (const cmd of planned) {
				collected.push(cmd);
				engineStore.dispatch(cmd);
			}
		}
	} finally {
		engineStore.endBatch(kind === "insert" ? "Insert source clip" : "Overwrite source clip");
	}

	try {
		await replayRecordedBatch(collected, new Map(), {
			beginBatch: () => nativeContentRouter.batchBegin(),
			endBatch: () => nativeContentRouter.batchEnd(),
			cancelBatch: (restore) => nativeContentRouter.batchCancel(restore),
			dispatchNative: (cmd) => nativeContentRouter.dispatch(cmd),
			fetchNativeClips: async () => {
				const project = await nativePersistenceClient.getProject();
				return (project?.clips ?? {}) as Record<string, Clip>;
			},
		});
	} catch (err) {
		console.error("[source-edit] native mirror failed", err);
		try {
			const project = await nativePersistenceClient.getProject();
			if (project) await hydrateFromNativeProject(project);
		} catch {
			/* hydrate is best-effort; the reported error stands */
		}
		return {
			ok: false,
			error: `NativeMirrorFailed: ${err instanceof Error ? err.message : String(err)}`,
		};
	}

	return {
		ok: true,
		placedClipIds: clips.map((c) => c.id),
		shiftedLockedTrackIds: insertPlan?.ok ? insertPlan.shiftedLockedTrackIds : [],
		removedTransitionIds: insertPlan?.ok ? insertPlan.removedTransitionIds : [],
	};
}
