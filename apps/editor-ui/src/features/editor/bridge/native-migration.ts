/**
 * bridge/native-migration.ts
 *
 * Phase 0C: migrate legacy `blob:`/OPFS media into project-owned native
 * storage on boot (shell only).
 *
 * WHAT MOVES
 * ----------
 * 1. Every upload row with an `assetRef` but no `nativePath`: its OPFS bytes
 *    are streamed through `streamFileToNativeStorage`, and the row is
 *    rewritten to the stored copy (`nativePath` + asset-protocol `objectUrl`).
 * 2. Every timeline clip whose `details.src` is a `blob:` URL: it is pointed
 *    at the migrated upload's native URL when a matching row exists.
 *
 * FAILURE POLICY (Lock 7): nothing is deleted. An OPFS-missing row keeps its
 * blob URL (the web player still shows it); an unmigratable clip keeps its
 * `blob:` src. Every skip is named in the returned outcome so the boot log —
 * and the monitor banner that reads it — can attribute a black clip instead
 * of silently keeping one.
 *
 * WHY THE FACADE, NOT `engineStore.dispatch` (fixed after Phase 5 review)
 * -----------------------------------------------------------------------
 * This originally dispatched straight into the local store. That is the local
 * mirror only: the clip `details.src` rewrite — the single most important line
 * in this file — never reached the Rust store, which is the thing that has to
 * resolve the media path. The project *looked* migrated in the UI while the
 * renderer still read a `blob:` URL it cannot open, i.e. a black clip, which
 * is the exact failure Phase 0 exists to eliminate.
 *
 * Both writes now go through `dispatchEditorCommand`, which is the one
 * dispatch boundary: local leg for responsiveness plus the native leg that
 * makes the rewrite authoritative. The native outcome is awaited and a
 * `false` is recorded as a skip, so a migration that did not commit is
 * reported rather than assumed.
 */

import { updateDetails, updateUpload } from "../engine/commands";
import { engineStore } from "../engine/engine-core";
import { dispatchEditorCommand } from "./dispatch-facade";
import { assetRefFileName, isAssetRef } from "../media/storage/asset-ref";
import { opfsMediaStore } from "../media/storage/opfs-media-store";
import { nativeFileUrl } from "./native-asset-url";
import { streamFileToNativeStorage } from "./native-ingest";

export interface MigrationSkip {
	/** Upload id or clip id that was left behind. */
	id: string;
	/** Machine-stable reason: `opfs-missing` | `no-matching-upload` | `native-error:<msg>`. */
	reason: string;
}

export interface MigrationOutcome {
	migratedUploads: number;
	migratedClips: number;
	skipped: MigrationSkip[];
}

/**
 * Move legacy media into native storage. Resolves when every reachable row
 * has moved; never throws — the outcome names everything left behind.
 */
export async function migrateLegacyMediaToNativeStorage(): Promise<MigrationOutcome> {
	const outcome: MigrationOutcome = {
		migratedUploads: 0,
		migratedClips: 0,
		skipped: [],
	};
	const state = engineStore.getState() as unknown as {
		uploads?: Array<{
			id: string;
			fileName: string;
			assetRef?: string | null;
			objectUrl?: string | null;
			nativePath?: string | null;
		}>;
		clips?: Record<string, { id: string; details?: { src?: unknown } }>;
	};
	const uploads = state.uploads ?? [];
	const clips = state.clips ?? {};

	// 1. Upload rows: OPFS bytes → native storage.
	const blobToNative = new Map<string, string>();
	for (const upload of uploads) {
		if (upload.nativePath) continue;
		if (!upload.assetRef || !isAssetRef(upload.assetRef)) continue;
		const fileName = assetRefFileName(upload.assetRef);
		if (!fileName) {
			outcome.skipped.push({ id: upload.id, reason: "opfs-missing" });
			continue;
		}
		let blob: Blob | null = null;
		try {
			blob = await opfsMediaStore.get(fileName);
		} catch {
			blob = null;
		}
		if (!blob) {
			outcome.skipped.push({ id: upload.id, reason: "opfs-missing" });
			continue;
		}
		try {
			const imported = await streamFileToNativeStorage(blob, upload.fileName);
			const storedPath = imported.path;
			if (!storedPath) {
				throw new Error("Native import finished without a stored path.");
			}
			const nativeUrl = nativeFileUrl(storedPath);
			// Through the facade, and awaited: the local leg keeps the UI
			// responsive, the native leg is what makes the stored path
			// authoritative. A rejected native leg is a skip, not a silent
			// local-only "success".
			const committed = await dispatchEditorCommand(
				updateUpload(upload.id, {
					nativePath: storedPath,
					objectUrl: nativeUrl,
					fileSize: imported.size_bytes ?? undefined,
					persistStatus: "persisted",
				}),
			);
			if (committed === false) {
				outcome.skipped.push({ id: upload.id, reason: "native-dispatch-rejected" });
				continue;
			}
			if (upload.objectUrl) blobToNative.set(upload.objectUrl, nativeUrl);
			outcome.migratedUploads += 1;
		} catch (error) {
			outcome.skipped.push({
				id: upload.id,
				reason: `native-error:${error instanceof Error ? error.message : String(error)}`,
			});
		}
	}

	// 2. Timeline clips: `blob:` src → the migrated row's native URL.
	for (const clip of Object.values(clips)) {
		const src = clip?.details?.src;
		if (typeof src !== "string" || !src.startsWith("blob:")) continue;
		const nativeUrl = blobToNative.get(src);
		if (!nativeUrl) {
			outcome.skipped.push({ id: clip.id, reason: "no-matching-upload" });
			continue;
		}
		try {
			// The load-bearing write: this is what tells the renderer the clip's
			// media is a native path instead of an unopenable `blob:` URL. It
			// MUST reach the Rust store, hence the facade and the awaited
			// outcome rather than a local-only dispatch.
			const committed = await dispatchEditorCommand(
				updateDetails(clip.id, { src: nativeUrl }),
			);
			if (committed === false) {
				outcome.skipped.push({
					id: clip.id,
					reason: "native-dispatch-rejected",
				});
				continue;
			}
			outcome.migratedClips += 1;
		} catch (error) {
			outcome.skipped.push({
				id: clip.id,
				reason: `native-error:${error instanceof Error ? error.message : String(error)}`,
			});
		}
	}

	return outcome;
}
