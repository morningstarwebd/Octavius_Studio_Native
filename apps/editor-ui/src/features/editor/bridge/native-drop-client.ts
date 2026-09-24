/**
 * Native media-drop surface (bridge).
 *
 * ── The gap this closes ──
 *
 * The web editor's media drop is a long client-side gesture living in
 * `store/upload-store.ts` (`addFileToTimeline`): resolve a lane, gap-fit the
 * drop position against that lane's clips, build the `Clip`, extend the root
 * sequence duration, select the new clip, reveal it. Every one of those steps
 * currently runs only in the TypeScript store, so on the desktop path the
 * native project never learns about a dropped file — the two stores diverge
 * the moment the pointer lands.
 *
 * `octavius_drop_media` moves that gesture to the authoritative native store
 * (`octavius_app::timeline_ops::commit_external_drop`) as ONE undo entry, and
 * returns the resulting project so this side can hydrate.
 *
 * ── Contract ──
 *
 * - The drop intent travels as the camelCase `intent` argument, matching the
 *   Rust `DropIntent` (`#[serde(rename_all = "camelCase")]`). Tauri renames
 *   command arguments to camelCase by default, so `intent` is sent verbatim.
 * - Off-shell (`invokeNative` returns `null`) this reports `{ applied: false }`
 *   and touches nothing — the web build stays a no-op, exactly like every
 *   other surface in this directory.
 * - A *rejected* drop is a successful call with `success: false`: the reducer
 *   refused a lane/type mismatch, which is a product outcome, not an IPC
 *   fault. Only a thrown promise is an error here.
 */

import { invokeNative } from "./native-event-bridge";

/** Editor file type carried by a drag payload (`timeline.tsx` `dragData.type`). */
export type DropFileType =
	| "video"
	| "image"
	| "audio"
	| "adjustment"
	| "colormatte"
	| string;

/** One external media drop, exactly as the Rust `DropIntent` expects it. */
export interface NativeDropIntent {
	/** Drag payload id; becomes the clip's `assetId`. */
	assetId: string;
	/** Display name (`upload.fileName`). */
	name: string;
	/** Editor file type driving clip type, lane type and validation. */
	fileType: DropFileType;
	/** Playable source (`details.src`). */
	src: string;
	/** Source duration in milliseconds. */
	durationMs: number;
	sourceInMs?: number;
	sourceOutMs?: number;
	width?: number;
	height?: number;
	fps?: number;
	/** Resolved drop position; omitted appends to the lane end. */
	dropTimeMs?: number;
	/** Lane the pointer landed on; omitted lets native pick one. */
	targetTrackId?: string;
	/** Colour for a `colormatte` drop. */
	color?: string;
}

/** Result of `octavius_drop_media`. `applied` is false when off-shell. */
export interface NativeDropResult {
	/** False when not running in the native shell (the call was a no-op). */
	applied: boolean;
	success: boolean;
	error: string | null;
	clipId: string | null;
	trackId: string | null;
	/** True when the drop materialised a new lane. */
	createdTrack: boolean;
	/** Post-drop project snapshot, for hydration. */
	project: Record<string, unknown> | null;
}

const INERT: NativeDropResult = {
	applied: false,
	success: false,
	error: null,
	clipId: null,
	trackId: null,
	createdTrack: false,
	project: null,
};

/** Wire shape returned by the Rust `DropMediaResult`. */
interface DropMediaWire {
	success: boolean;
	error: string | null;
	clip_id: string | null;
	track_id: string | null;
	created_track: boolean;
	project: Record<string, unknown> | null;
}

/**
 * Commit one media drop to the native store.
 *
 * Never throws: a transport failure is reported as `success: false` with the
 * message, because the caller is a drop handler that must not surface an
 * unhandled rejection from a pointer event.
 */
export function commitNativeDrop(intent: NativeDropIntent): Promise<NativeDropResult> {
	const pending = invokeNative<DropMediaWire>("octavius_drop_media", {
		intent: intent as unknown as Record<string, unknown>,
	});
	if (!pending) return Promise.resolve(INERT);
	return pending
		.then((wire) => ({
			applied: true,
			success: wire?.success === true,
			error: wire?.error ?? null,
			clipId: wire?.clip_id ?? null,
			trackId: wire?.track_id ?? null,
			createdTrack: wire?.created_track === true,
			project: wire?.project ?? null,
		}))
		.catch((error: unknown) => ({
			applied: true,
			success: false,
			error: error instanceof Error ? error.message : String(error),
			clipId: null,
			trackId: null,
			createdTrack: false,
			project: null,
		}));
}
