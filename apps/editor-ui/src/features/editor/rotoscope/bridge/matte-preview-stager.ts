/**
 * Preview staging: put the matte files where the native preview can read them.
 *
 * In the desktop shell the Program Monitor's only pixel surface is the native
 * render, and the native evaluator resolves a matte mask from
 * `<project assets>/mattes/<set>/v<version>` — never from IndexedDB. So a
 * rotoscope matte the user applied is invisible to the preview (and, with
 * `missingMatte: "fail"`, an outright render error) until those files exist.
 * Export already stages its own window; this module does the same for the
 * timeline the user scrubs, then re-seats the native preview provider.
 *
 * Rules this pass obeys:
 *   - it never mutates the project. A clip whose canonical native mask is
 *     missing is REPORTED, not rewritten: a background task that dispatched
 *     `UPDATE_DETAILS` would push an undo entry the user never asked for.
 *   - it runs in the background, debounced, single-flight and coalesced, and a
 *     failure is recorded in the status instead of throwing into the UI.
 *   - one delivery per (set, timing) signature, so scrubbing or an unrelated
 *     edit costs nothing; `noteMatteContentChanged` marks a set dirty again.
 *   - a matte corrected AFTER it was published is reported, never quietly
 *     re-served: published versions are immutable, so re-staging the same
 *     version would "succeed" while leaving the old frames on disk.
 *   - `octavius_matte_preview_sync` runs once per pass — never per frame — and
 *     only forces a cache invalidation when this pass actually landed files.
 */

import { engineStore } from "../../engine/engine-core";
import { invokeNative, isNativeShell } from "../../bridge/native-event-bridge";
import {
	collectMatteClips,
	groupMatteClipTimings,
	hasCanonicalMatteMask,
	loadMatteSetMeta,
	stageMatteSetPlan,
	type MatteClipEntry,
	type StagedMatteSet,
} from "./matte-stage-client";
import {
	planMatteSet,
	type MatteExportWindow,
	type MatteSetMeta,
	type MatteSetPlan,
} from "./matte-plan";
import { markMatteStagingPending } from "./matte-readiness";

export type MattePreviewState = "idle" | "staged" | "failed";

export interface MattePreviewStatus {
	state: MattePreviewState;
	/** Matte sets this pass delivered (an already-published set is not counted). */
	sets: number;
	/** Frames those sets carried, i.e. what the preview can now resolve. */
	frames: number;
	/** What went wrong, per set; `null` when nothing did. */
	message: string | null;
	/** Why this pass ran ("hydrate", "rotoscope-apply", "matte-corrected", …). */
	reason: string;
}

/** Seams so the pass is testable without Tauri, React or IndexedDB. */
export interface MattePreviewDeps {
	isShell: () => boolean;
	collect: () => MatteClipEntry[];
	loadMeta: (entry: MatteClipEntry) => Promise<MatteSetMeta>;
	stage: (plan: MatteSetPlan, open: Set<string>) => Promise<StagedMatteSet>;
	/** Discard one in-flight transfer that this pass did not finish. */
	abortSession: (stagingId: string) => Promise<unknown>;
	/** Re-seat the native preview provider (`force` = drop cached pixels). */
	sync: (force: boolean) => Promise<boolean>;
	/** Ask the monitor for one fresh frame (never awaited by the pass). */
	refreshPreview?: () => void;
	/** Identity of the open project — mattes live under its assets dir. */
	projectId?: () => string;
	/** The frame window to deliver — the whole timeline, not an export range. */
	window: () => MatteExportWindow;
}

const defaultDeps: MattePreviewDeps = {
	isShell: isNativeShell,
	collect: collectMatteClips,
	loadMeta: loadMatteSetMeta,
	stage: stageMatteSetPlan,
	abortSession: (stagingId) =>
		invokeNative<boolean>("octavius_matte_stage_abort", { stagingId }) as never,
	sync: (force) => invokeNative<boolean>("octavius_matte_preview_sync", { force }) as never,
	refreshPreview: () => {
		void import("../../player/native-preview-scrub").then(
			(scrub) => scrub.refreshNativePreviewNow({ hardCancel: false, reason: "revision" }),
			() => {},
		);
	},
	projectId: () => (engineStore.getState() as { ui?: { projectId?: string } }).ui?.projectId ?? "",
	window: () => previewWindowFrom(engineStore.getState() as unknown as TimelineClock),
};

const DEBOUNCE_MS = 400;

/** The slice of project state the preview frame window is derived from. */
export interface TimelineClock {
	sequences?: Record<string, { fps?: number; duration?: number }>;
	rootSequenceId?: string;
	clips?: Record<string, { display?: { to?: number } }>;
}

/**
 * The whole timeline, so any frame the user scrubs to is covered: the native
 * renderer asks for a source timestamp per output frame, and a timestamp it
 * asks for but never received is a failed frame, not a soft fallback.
 */
export function previewWindowFrom(state: TimelineClock): MatteExportWindow {
	const root = state.sequences?.[state.rootSequenceId ?? ""];
	const fps = root?.fps && root.fps > 0 ? root.fps : 30;
	const endMs = Object.values(state.clips ?? {}).reduce(
		(max, clip) => Math.max(max, clip?.display?.to ?? 0),
		0,
	);
	const totalFrames = Math.max(0, Math.ceil(((endMs || root?.duration || 0) / 1000) * fps));
	return { startFrame: 0, totalFrames, fps };
}

/**
 * `setId → timing fingerprint`. Two clips sharing one set (a linked duplicate)
 * must agree, so the fingerprint is the sorted per-clip timing: a trim, a move
 * or a speed change alters which source timestamps the renderer asks for, and
 * that is exactly when the set has to be re-planned.
 *
 * The project id is part of it: matte files live under the OPEN project's asset
 * directory, so switching to a project with identical clips (a copy) must
 * re-deliver into the new directory, not trust what was staged for the old one.
 */
export function matteSetSignatures(
	entries: MatteClipEntry[],
	projectId = "",
): Map<string, string> {
	const bySet = new Map<string, string[]>();
	for (const entry of entries) {
		const clip = entry.clip;
		const flags = (clip.details ?? {}) as Record<string, unknown>;
		const part =
			`${clip.id}:${clip.display?.from ?? 0}:${clip.display?.to ?? 0}:` +
			`${clip.trim?.from ?? 0}:${clip.trim?.to ?? 0}:` +
			`${flags.reverse === true ? "r" : ""}` +
			`${typeof flags.timeRemap === "number" ? flags.timeRemap : ""}` +
			`${typeof flags.playbackRate === "number" ? `x${flags.playbackRate}` : ""}` +
			`@v${entry.version}`;
		const list = bySet.get(entry.setId) ?? [];
		list.push(part);
		bySet.set(entry.setId, list);
	}
	const out = new Map<string, string>();
	for (const [setId, parts] of bySet) {
		out.set(setId, `${projectId}\u0000${parts.sort().join("|")}`);
	}
	return out;
}

function idle(reason: string): MattePreviewStatus {
	return { state: "idle", sets: 0, frames: 0, message: null, reason };
}

/**
 * One background pass. Exported for tests and for an explicit "retry now"
 * affordance; the UI calls `scheduleMattePreviewStage`.
 */
export async function runMattePreviewPass(
	reason: string,
	deps: MattePreviewDeps = defaultDeps,
): Promise<MattePreviewStatus> {
	if (!deps.isShell()) return publish(idle(reason));

	const entries = deps.collect();
	const signatures = matteSetSignatures(entries, deps.projectId?.() ?? "");
	const window = deps.window();
	const timings = groupMatteClipTimings(entries);

	const problems: string[] = [];
	// A clip with no canonical native mask entry cannot be masked by Rust at
	// all, so name the clip and stop: writing the entry here would edit the
	// project from a background task and cost the user an undo step.
	const blocked = new Set<string>();
	for (const entry of entries) {
		if (hasCanonicalMatteMask(entry.clip, entry.setId)) continue;
		blocked.add(entry.setId);
		problems.push(
			`clip '${entry.clip.id}' references matte set '${entry.setId}' with no native mask ` +
				`entry — re-apply the rotoscope so the matte reaches preview and export`,
		);
	}

	const open = new Set<string>();
	let sets = 0;
	let frames = 0;
	let landed = false;
	for (const setId of [...signatures.keys()].sort()) {
		const signature = signatures.get(setId)!;
		const alreadyDelivered = delivered.get(setId) === signature;
		if (blocked.has(setId)) continue;
		if (alreadyDelivered && dirty.has(setId)) {
			// The frames changed but the version did not, and a published
			// version is immutable: staging would "succeed" against the OLD
			// files. Say so instead of letting the user judge a stale mask.
			problems.push(
				`matte set '${setId}' was corrected after it was published — the native preview ` +
					`and export still read those frames; publish a new matte version to replace them`,
			);
			continue;
		}
		if (alreadyDelivered) continue;
		try {
			const entry = entries.find((e) => e.setId === setId)!;
			const meta = await deps.loadMeta(entry);
			const plan = planMatteSet(timings.get(setId) ?? [], meta, window);
			const staged = await deps.stage(plan, open);
			delivered.set(setId, signature);
			dirty.delete(setId);
			sets += 1;
			frames += staged.frameCount;
			landed = true;
		} catch (error) {
			problems.push(
				`matte set '${setId}': ${error instanceof Error ? error.message : String(error)}`,
			);
		}
	}

	// Discard anything still in flight. Published versions are left alone.
	for (const id of [...open]) {
		open.delete(id);
		try {
			await deps.abortSession(id);
		} catch {
			// The temp directory is swept on the next begin.
		}
	}

	// Re-seat the preview provider once per pass: files that just landed must be
	// picked up, and a project that lost its mattes must drop the old provider.
	// `force` only when this pass wrote files — otherwise Rust's own signature
	// check makes it a no-op and the preview keeps its cached pixels.
	const installed = await deps.sync(landed);
	// A re-seat means the pixels the monitor holds are no longer the ones its
	// project describes (new files, or a new revision for the same files), so
	// ask for one frame — the pass itself never waits on it.
	if (landed || installed) deps.refreshPreview?.();

	return publish({
		state: problems.length > 0 ? "failed" : "staged",
		sets,
		frames,
		message: problems.length > 0 ? problems.join("; ") : null,
		reason,
	});
}

export function getMattePreviewStatus(): MattePreviewStatus {
	return current;
}

export function subscribeMattePreviewStatus(
	listener: (status: MattePreviewStatus) => void,
): () => void {
	listeners.add(listener);
	return () => listeners.delete(listener);
}

function publish(status: MattePreviewStatus): MattePreviewStatus {
	current = status;
	for (const listener of listeners) listener(status);
	return status;
}

/** `setId → timing signature` last delivered successfully. */
const delivered = new Map<string, string>();
/** Sets whose frames changed since delivery (a stroke, a re-run, a new frame). */
const dirty = new Set<string>();

let current: MattePreviewStatus = idle("boot");
const listeners = new Set<(status: MattePreviewStatus) => void>();

let pendingReason: string | null = null;
let timer: ReturnType<typeof setTimeout> | null = null;
let running = false;

/**
 * Queue a pass. Coalesced: one gesture can fire several project changes (a
 * hydrate touches the clock, the keyframe mirror and the history snapshot in
 * sequence) and must cost one staging run; changes that land while a pass is
 * in flight queue exactly one more, for the newer state.
 */
export function scheduleMattePreviewStage(reason: string): void {
	if (!isNativeShell()) return;
	pendingReason = reason;
	// Gate the monitor from the gesture, not from the end of the debounce: a
	// scrub inside the window would otherwise render against a revision whose
	// frames are still being transferred and fail on `missingMatte`.
	markMatteStagingPending(true);
	if (running) return;
	if (timer !== null) clearTimeout(timer);
	timer = setTimeout(() => {
		timer = null;
		const why = pendingReason ?? "schedule";
		pendingReason = null;
		running = true;
		void runMattePreviewPass(why)
			.catch(() => {
				/* the status carries the failure; never throw into the caller */
			})
			.finally(() => {
				running = false;
				if (pendingReason) {
					scheduleMattePreviewStage(pendingReason);
					return;
				}
				// The pass settled (staged or failed). Releasing the gate lets the
				// on-demand path render again; a failure must show, not freeze.
				markMatteStagingPending(false);
				defaultDeps.refreshPreview?.();
			});
	}, DEBOUNCE_MS);
}

/**
 * A matte set's frames changed (a run finished, a stroke was corrected, a
 * frame became ready). Mark it so the next pass re-plans instead of accepting
 * the copy already on disk — and, when the version cannot change, reports that
 * the published frames are what the preview is showing.
 */
export function noteMatteContentChanged(setId: string): void {
	dirty.add(setId);
}

/** Test seam: forget what was delivered and any queued pass. */
export function resetMattePreviewStager(): void {
	if (timer !== null) clearTimeout(timer);
	timer = null;
	pendingReason = null;
	running = false;
	markMatteStagingPending(false);
	delivered.clear();
	dirty.clear();
	current = idle("reset");
}
