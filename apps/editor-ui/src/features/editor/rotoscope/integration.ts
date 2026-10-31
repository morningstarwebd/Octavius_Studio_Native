/**
 * Glue between the rotoscope TS client and the engine.
 *
 * The panel keeps the user-facing state (URLs, blobs, status). When
 * the user clicks "Apply to timeline", this module dispatches the
 * correct engine commands to:
 *
 *   1. Insert a new track above the source video.
 *   2. Add the rotoscoped subject clip on that new track.
 *   3. Stamp isRotoscopeSubject + the matte quality on the clip.
 *   4. Optionally link the subject clip to the source video clip.
 */
import { nanoid } from "nanoid";
import { engineStore, type Clip, type Track } from "../engine/engine-core";
import {
	addClip,
	addTrack,
	insertTrackAbove,
	insertTrackBelow,
	linkClips,
	setClipRotoscopeFlags,
} from "../engine/commands";
import {
	selectActiveRotoscopeSubject,
	selectOrderedTracks,
	selectRotoscopeSourceTrack,
	selectRotoscopeSubjectTrack,
	selectTrackAboveRotoscopeSubject,
} from "../engine/selectors";
import { dispatchEditorCommand } from "../bridge/dispatch-facade";
import { canonicalMatteMask } from "./bridge/matte-plan";
import { scheduleMattePreviewStage } from "./bridge/matte-preview-stager";
export interface ApplyRotoscopeArgs {
	sourceVideoClipId: string;
	sourceTrackId: string;
	/** Id of the browser-native matte set persisted in IndexedDB. */
	matteSetId: string;
	/** Version of the matte set at apply time. */
	matteVersion: number;
	/** Source video URL used by the renderer to draw the subject before matte compositing. */
	sourceVideoSrc: string;
	width?: number;
	height?: number;
	durationSec?: number;
	fps?: number;
	/** Display range in ms. Defaults to the source clip display range. */
	display?: { from: number; to: number };
	/** Analysis-resolution size of the matte set (from the rotoscope panel). */
	analysisWidth?: number;
	analysisHeight?: number;
}

export interface ApplyRotoscopeResult {
	subjectClipId: string;
	subjectTrackId: string;
}

/**
 * Find the lowest text/caption track above the source video, if any.
 * The new subject track is inserted immediately above the source and
 * immediately below that lowest text track, per the integration spec.
 */
function findUpperTextTrack(sourceTrackId: string): Track | null {
	const state = engineStore.getState();
	const ordered = selectOrderedTracks(state);
	const sourceIdx = ordered.findIndex((t) => t.id === sourceTrackId);
	if (sourceIdx < 0) return null;
	for (let i = sourceIdx + 1; i < ordered.length; i++) {
		const t = ordered[i];
		if (t && (t.group === "text" || t.group === "subtitle")) return t;
	}
	return null;
}

export function applyRotoscopeToTimeline(
	args: ApplyRotoscopeArgs,
): ApplyRotoscopeResult {
	const state = engineStore.getState();
	const sourceClip = state.clips[args.sourceVideoClipId];
	if (!sourceClip) {
		throw new Error("Source video clip not found on timeline.");
	}
	const display = args.display ?? {
		from: sourceClip.display?.from ?? 0,
		to: sourceClip.display?.to ?? 5000,
	};

	// Capture the source track id BEFORE inserting (the reducer references
	// state.tracks[sourceTrackId] from the current snapshot, which is fine).
	const sourceTrackId = args.sourceTrackId;

	// 1. Insert a fresh track immediately above the source. The reducer
	//    creates the new track with the right type/group/order; we then
	//    read it back as the new subject track.
	void dispatchEditorCommand(insertTrackAbove(sourceTrackId));
	const afterInsert = engineStore.getState();
	const ordered = selectOrderedTracks(afterInsert);
	const srcIdx = ordered.findIndex((t) => t.id === sourceTrackId);
	if (srcIdx <= 0) {
		throw new Error("Could not locate the source track after insert.");
	}
	// The new track is the one immediately above the source.
	const subjectTrack = ordered[srcIdx - 1];
	if (!subjectTrack) {
		throw new Error("Could not locate the newly inserted subject track.");
	}
	const subjectTrackId = subjectTrack.id;

  // 2. Add the subject clip on the new track. Carry the source clip's in-point so the
  //    subject replays exactly the selected segment (a cut clip has trim.from > 0).
  const sourceTrimFrom = sourceClip.trim?.from ?? 0;
  const sourceTrimTo = sourceClip.trim?.to ?? display.to - display.from;
  const subjectClipId = nanoid();
  // Canonical matte mask for native export. It deliberately carries NO
  // `enabled` key: the browser treats such an entry as inactive (the subject
  // canvas already applies the matte via destination-in), while the native
  // evaluator processes it. Without this entry native would export the source
  // video unmasked.
  const matteMask = canonicalMatteMask({
    setId: args.matteSetId,
    version: args.matteVersion,
    width: args.analysisWidth ?? args.width ?? 0,
    height: args.analysisHeight ?? args.height ?? 0,
  });
  const subjectClip: Clip = {
    id: subjectClipId,
    type: "video",
    trackId: subjectTrackId,
    name: "Rotoscope subject",
    display,
    trim: { from: sourceTrimFrom, to: sourceTrimTo },
		transform: {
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
		},
		details: {
			src: args.sourceVideoSrc,
			width: args.width || 0,
			height: args.height || 0,
			duration: (args.durationSec || 0) * 1000,
			fps: args.fps || 30,
			isRotoscopeSubject: true,
			masks: { masks: [matteMask], activeMaskId: null },
		},
		appliedEffects: [],
		effectIds: [],
		keyframeIds: [],
	};
  void dispatchEditorCommand(addClip(subjectClip, subjectTrackId));

  // Hide the original source segment so only the cutout is visible; it stays on the
  // timeline (linked) and can be re-enabled from the clip menu.
  void dispatchEditorCommand({
    type: "UPDATE_CLIP",
    payload: { clipId: args.sourceVideoClipId, details: { enabled: false } },
  });


  // 3. Stamp rotoscope provenance. The renderer (Phase 4) reads
  //    rotoscopeMatteSetId + rotoscopeMatteVersion to composite the
  //    IndexedDB-stored matte via player/items/roto-subject.tsx +
  //    rotoscope/render/matte-source.ts; no server artifact is referenced.
	void dispatchEditorCommand(
		setClipRotoscopeFlags(subjectClipId, {
			isRotoscopeSubject: true,
			rotoscopeSourceTrackId: sourceTrackId,
			rotoscopeMatteSetId: args.matteSetId,
			rotoscopeMatteVersion: args.matteVersion,
		}),
	);

	// 4. Link the subject to the source so they move together.
	void dispatchEditorCommand(linkClips([args.sourceVideoClipId, subjectClipId]));

	// 5. Deliver the frames. The subject clip now carries a matte mask, and the
	//    native renderer (preview Program Monitor and export) reads matte
	//    frames from disk, not IndexedDB — without this the just-applied cutout
	//    would render unmasked, or fail outright.
	scheduleMattePreviewStage("rotoscope-apply");

	return { subjectClipId, subjectTrackId };
}
export function resolveTextInsertTrack(): Track | null {
	const state = engineStore.getState();
	const subject = selectActiveRotoscopeSubject(state);
	if (!subject) {
		// No rotoscope subject: use the first text track, as before.
		const ordered = selectOrderedTracks(state);
		for (const t of ordered) {
			if (t.group === "text") return t;
		}
		return null;
	}
	const behindEnabled = state.ui?.sendTextBehindRotoscopeSubject;
	if (!behindEnabled) {
		// Toggle off: same as no subject.
		const ordered = selectOrderedTracks(state);
		for (const t of ordered) {
			if (t.group === "text") return t;
		}
		return null;
	}
	// Toggle on + subject exists: insert the text clip on a NEW track
	// that lives between the source video and the rotoscope subject.
	const sourceTrack = selectRotoscopeSourceTrack(state);
	const subjectTrack = selectRotoscopeSubjectTrack(state);
	const upperText = selectTrackAboveRotoscopeSubject(state);
	if (!sourceTrack) {
		// No source track we can target. Fall back to placing below subject.
		if (subjectTrack) {
			void dispatchEditorCommand(insertTrackBelow(subjectTrack.id));
			const after = engineStore.getState();
			const ordered = selectOrderedTracks(after);
			const sIdx = ordered.findIndex((t) => t.id === subjectTrack.id);
			if (sIdx >= 0 && sIdx + 1 < ordered.length) {
				return ordered[sIdx + 1] ?? null;
			}
		}
		return null;
	}
	// Strategy: insert above source (this gets us above the source).
	// If there is a text track above the subject, we need to put the
	// new text track BELOW that text and ABOVE the subject. Simpler:
	// insertTrackBelow(sourceTrackId), which always lands between the
	// source and whatever is directly above it.
	void dispatchEditorCommand(insertTrackBelow(sourceTrack.id));
	const after = engineStore.getState();
	const ordered = selectOrderedTracks(after);
	const sIdx = ordered.findIndex((t) => t.id === sourceTrack.id);
	if (sIdx < 0) return null;
	const candidate = ordered[sIdx + 1];
	if (!candidate) return null;
	if (candidate.id === upperText?.id) {
		// We accidentally landed on the text track. The reducer may have
		// pushed it up; do nothing and let the caller use the next track.
		return ordered[sIdx + 2] ?? null;
	}
	return candidate;
}
