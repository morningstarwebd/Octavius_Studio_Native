/**
 * bridge/media-reconciliation.ts
 *
 * Reconcile the media library against the ACTIVE PROJECT's storage.
 *
 * WHY THIS EXISTS
 * ---------------
 * A media row, a media asset record and a clip's `src` are THREE separate
 * records, written by different code paths. Nothing used to reconcile them, so
 * a row could keep pointing at a file OUTSIDE the project while the project
 * already held the identical content in its own content-addressed storage.
 *
 * The native resolver then refused the clip — correctly, by its own rule:
 *
 *     "clip 949015a11f15423198bfe references asset 34fe9669-…,
 *      which is not registered in project 0b4858d524a04ca2ba7bf"
 *
 * and the frame rendered as a blank texture with a "clip not shown" badge,
 * while the audio companion (ingested fresh, and therefore registered) played
 * fine. The scope check was doing its job; there was simply no repair path.
 *
 * WHAT IT DOES
 * ------------
 * For every upload row whose file lives OUTSIDE the project's assets dir:
 *
 * 1. Adopt it — `octavius_import_media` copies it into project storage
 *    (content-addressed, so identical bytes are NOT copied twice) and
 *    registers a `MediaAsset`.
 * 2. Rewrite the row to name the stored copy.
 * 3. Re-point the clips that referenced it to the stored copy.
 *
 * NOTHING IS DELETED. A row that cannot be adopted keeps its reference and is
 * reported as a skip, so the boot log attributes a black clip instead of
 * silently keeping one.
 *
 * WHY THE FACADE, NOT `engineStore.dispatch`
 * ------------------------------------------
 * The clip `src` rewrite is the load-bearing write: it is what tells the
 * renderer the clip's media is a project-owned path instead of an
 * out-of-project one. It MUST reach the Rust store, so every write goes
 * through `dispatchEditorCommand` — the one dispatch boundary — and the
 * native outcome is awaited.
 */

import { addMediaAsset, updateDetails, updateUpload } from "../engine/commands";
import { engineStore } from "../engine/engine-core";
import { dispatchEditorCommand } from "./dispatch-facade";
import { nativeFileUrl } from "./native-asset-url";
import {
	type NativeMediaClient,
	nativeMediaClient,
} from "./native-media-client";

export interface MediaReconciliationSkip {
	/** Upload id or clip id that was left behind. */
	id: string;
	/** Machine-stable reason. */
	reason: string;
}

export interface MediaReconciliationOutcome {
	/** Rows adopted into project storage. */
	adoptedUploads: number;
	/** Clips re-pointed at a project-owned copy. */
	relinkedClips: number;
	/** Everything left behind, named. */
	skipped: MediaReconciliationSkip[];
}

/**
 * True when `candidate` names a file inside the project's assets dir.
 *
 * The comparison is case-insensitive on Windows only: a case-sensitive
 * comparison on macOS would reject a legitimately-cased path, and a
 * case-INsensitive one on macOS would accept a path that is not the same
 * file. Windows paths are compared with both separators normalised so a
 * stored `C:\a\b` and a reported `C:/a/b` are the same directory.
 */
export function isInsideProjectAssets(
	assetsDir: string,
	candidate: string,
): boolean {
	const base = normalizeForCompare(assetsDir);
	const target = normalizeForCompare(candidate);
	if (!base || !target) return false;
	if (target === base) return true;
	return target.startsWith(`${base}/`);
}

function normalizeForCompare(value: string): string {
	let out = value.trim().replace(/\\/g, "/");
	while (out.length > 1 && out.endsWith("/")) out = out.slice(0, -1);
	if (
		typeof navigator !== "undefined" &&
		/windows/i.test(navigator.userAgent)
	) {
		out = out.toLowerCase();
	}
	return out;
}

/**
 * The filesystem path behind a Tauri asset-protocol URL.
 *
 * `nativeFileUrl` produces `http://asset.localhost/<encoded>` on Windows and
 * `asset://localhost/<encoded>` elsewhere; both carry the absolute path
 * percent-encoded. A row that kept such a URL but lost its `nativePath` can
 * still be located, and therefore still adopted.
 */
export function pathBehindAssetUrl(url: string): string | null {
	const trimmed = url.trim();
	// Tauri v2 writes `http://asset.localhost/<encoded>` on Windows and
	// `asset://localhost/<encoded>` elsewhere. Only those two hosts carry a
	// local path; any other host is a REMOTE url and names no file here.
	const match =
		/^[a-z][a-z0-9+.-]*:\/\/(asset\.localhost|localhost)\/(.*)$/i.exec(trimmed);
	if (!match) return null;
	const encoded = match[2];
	if (!encoded) return null;
	try {
		return decodeURIComponent(encoded);
	} catch {
		return null;
	}
}

/** The file a media row points at, whichever field carries it. */
export function rowSourcePath(row: {
	nativePath?: string | null;
	objectUrl?: string | null;
}): string | null {
	const native = row.nativePath?.trim();
	if (native) return native;
	const url = row.objectUrl?.trim();
	if (!url) return null;
	return pathBehindAssetUrl(url);
}

/**
 * Adopt every media row that lives outside the project and re-point the clips
 * that referenced it.
 *
 * `assetsDir` MUST be the ACTIVE project's assets directory. The first
 * `octavius_assets_init` of the boot sequence runs BEFORE the project is
 * hydrated, so it names the pre-hydrate project; the caller must ask again
 * once the project is the hydrated one.
 */
export async function reconcileProjectMedia(
	assetsDir: string,
	client: NativeMediaClient = nativeMediaClient,
): Promise<MediaReconciliationOutcome> {
	const outcome: MediaReconciliationOutcome = {
		adoptedUploads: 0,
		relinkedClips: 0,
		skipped: [],
	};
	if (!assetsDir || !assetsDir.trim()) return outcome;

	const state = engineStore.getState() as unknown as {
		uploads?: Array<{
			id: string;
			fileName?: string;
			objectUrl?: string | null;
			nativePath?: string | null;
		}>;
		clips?: Record<
			string,
			{
				id: string;
				assetId?: string | null;
				details?: { src?: unknown; nativePath?: unknown };
			}
		>;
	};
	const uploads = state.uploads ?? [];
	const clips = state.clips ?? {};

	// The old reference → the project's stored copy. Keyed by BOTH the row's
	// old `objectUrl` and its old path, because a clip may carry either.
	const relink = new Map<string, { src: string; nativePath: string }>();

	for (const upload of uploads) {
		const sourcePath = rowSourcePath(upload);
		if (!sourcePath) continue;
		// Already project-owned: nothing to do.
		if (isInsideProjectAssets(assetsDir, sourcePath)) continue;

		let imported: Awaited<ReturnType<NativeMediaClient["importMedia"]>>;
		try {
			imported = await client.importMedia(sourcePath);
		} catch (error) {
			outcome.skipped.push({
				id: upload.id,
				reason: `adopt-error:${
					error instanceof Error ? error.message : String(error)
				}`,
			});
			continue;
		}
		if (!imported || !imported.path) {
			outcome.skipped.push({ id: upload.id, reason: "adopt-no-path" });
			continue;
		}

		const storedPath = imported.path;
		const storedUrl = nativeFileUrl(storedPath);
		const committed = await dispatchEditorCommand(
			updateUpload(upload.id, {
				nativePath: storedPath,
				objectUrl: storedUrl,
				fileSize: imported.size_bytes ?? undefined,
				persistStatus: "persisted",
			}),
		);
		if (committed === false) {
			outcome.skipped.push({
				id: upload.id,
				reason: "native-dispatch-rejected",
			});
			continue;
		}

		// The project's own record for the stored copy.
		//
		// THE ID IS THE ROW'S ID, NOT THE IMPORT'S. A clip names its media by
		// `assetId`, and `addFileToTimeline` sets that to the UPLOAD ROW's id.
		// Registering the adopted copy under the import's fresh uuid would
		// leave every clip pointing at an id the project does not have, and
		// the renderer would fall back to the repair path — correct pixels,
		// but one WARN per clip per render request, forever.
		//
		// Registering under the ROW's id keeps the identity the clips already
		// carry, so the clip resolves through the normal registered path.
		await dispatchEditorCommand(
			addMediaAsset({
				id: upload.id,
				name:
					imported.source_name || imported.name || upload.fileName || "Media",
				kind:
					imported.kind === "image" || imported.kind === "audio"
						? imported.kind
						: "video",
				duration:
					typeof imported.duration_ms === "number"
						? imported.duration_ms / 1000
						: undefined,
				width: imported.width ?? undefined,
				height: imported.height ?? undefined,
				fps: imported.fps ?? undefined,
				nativePath: storedPath,
			}),
		);

		if (upload.objectUrl) {
			relink.set(upload.objectUrl.trim(), {
				src: storedUrl,
				nativePath: storedPath,
			});
		}
		relink.set(sourcePath, { src: storedUrl, nativePath: storedPath });
		outcome.adoptedUploads += 1;
	}

	// Re-point the clips that referenced an adopted row. The clip's `src` and
	// `nativePath` are what the renderer reads; both must name the stored copy.
	for (const clip of Object.values(clips)) {
		const src =
			typeof clip.details?.src === "string" ? clip.details.src.trim() : "";
		const clipPath =
			typeof clip.details?.nativePath === "string"
				? clip.details.nativePath.trim()
				: "";
		const target =
			(src ? relink.get(src) : undefined) ??
			(clipPath ? relink.get(clipPath) : undefined);
		if (!target) continue;
		const committed = await dispatchEditorCommand(
			updateDetails(clip.id, {
				src: target.src,
				nativePath: target.nativePath,
			}),
		);
		if (committed === false) {
			outcome.skipped.push({
				id: clip.id,
				reason: "native-dispatch-rejected",
			});
			continue;
		}
		outcome.relinkedClips += 1;
	}

	return outcome;
}
