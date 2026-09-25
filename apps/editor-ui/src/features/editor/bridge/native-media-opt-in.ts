/**
 * bridge/native-media-opt-in.ts
 *
 * M1 one-surface opt-in (plan V2 Phase 7): the Project Media panel offers a
 * native pick → probe → import path behind an explicit toggle. The blob+OPFS
 * pipeline stays the default and is never rerouted by this module.
 *
 * CONTAINED BOUNDARY: this slice proves native ingest ownership of metadata
 * (dialog → ffprobe → SHA-256 → library row). The row lands in the bin with
 * its `nativePath`, real size/mime, and a playable asset-protocol URL, so it is
 * both inspectable AND droppable: the timeline copies `objectUrl` into the
 * clip's `details.src`, and the Rust resolver decodes that URL back to the very
 * file it points at (`octavius_media::resolve_media_source`). One `src` value,
 * both renderers.
 */

import { nativeFileUrl } from "./native-asset-url";
import {
	type NativeProbeResult,
	nativeMediaClient,
} from "./native-media-client";

/** Storage seam (localStorage outside tests). */
export interface OptInStorage {
	getItem(key: string): string | null;
	setItem(key: string, value: string): void;
}

/** One bin row registered from a native import. */
export interface BinRow {
	id: string;
	fileName: string;
	nativePath: string;
	kind: string;
	duration?: number;
	width?: number;
	height?: number;
	/** Real byte size. Never defaulted to 0 — see the module header. */
	sizeBytes?: number;
	/** MIME type from the probe/import payload. */
	mime?: string;
	/**
	 * Playable URL for this asset (asset-protocol URL for the native path).
	 * Derived here, once, so every consumer agrees on what `src` means.
	 */
	objectUrl: string;
}

/** Injectable seams so the flow is testable without Tauri or React. */
export interface MediaOptInDeps {
	storage: OptInStorage;
	pickMedia: () => Promise<string | null>;
	probeMedia: (path: string) => Promise<NativeProbeResult | null>;
	importMedia: (path: string) => Promise<{
		id: string;
		name: string;
		kind: string;
		size_bytes?: number;
		mime?: string;
		/** Phase 0: the stored copy's absolute path (project-owned storage). */
		path?: string;
	} | null>;
	addBinRow: (row: BinRow) => void;
}

export type NativeImportOutcome =
	| { ok: true; id: string; name: string }
	| { ok: false; cancelled?: boolean; error?: string };

const OPT_IN_KEY = "octavius.nativeMediaOptIn";

function defaultStorage(): OptInStorage {
	if (typeof window !== "undefined" && window.localStorage)
		return window.localStorage;
	return { getItem: () => null, setItem: () => {} };
}

const defaultDeps: MediaOptInDeps = {
	storage: defaultStorage(),
	pickMedia: () => nativeMediaClient.pickMedia(),
	probeMedia: (path) => nativeMediaClient.probeMedia(path),
	importMedia: (path) => nativeMediaClient.importMedia(path),
	addBinRow: () => {},
};

/**
 * Build the opt-in flow over injectable seams.
 *
 * Sequence per import: dialog → probe (probe `error` data aborts with the
 * message; off-shell null aborts as unavailable) → transactional import →
 * one bin row.
 *
 * The row is COMPLETE, not a placeholder: real size, real mime, real duration
 * and dimensions from the probe, and a playable `objectUrl` derived from the
 * native path. A native import that produced a `0B` row with an empty source
 * was the observable defect — the asset existed in the native library but the
 * panel could not describe it and the timeline could not play it.
 *
 * Cancel at any point resolves `{ ok: false, cancelled: true }` and imports
 * nothing.
 */
export function createNativeMediaOptIn(deps: MediaOptInDeps = defaultDeps) {
	function isOptedIn(): boolean {
		return deps.storage.getItem(OPT_IN_KEY) === "1";
	}

	function setOptedIn(optedIn: boolean): void {
		deps.storage.setItem(OPT_IN_KEY, optedIn ? "1" : "0");
	}

	async function importViaNative(): Promise<NativeImportOutcome> {
		const path = await deps.pickMedia();
		if (!path) return { ok: false, cancelled: true };

		const probe = await deps.probeMedia(path);
		if (!probe) {
			return {
				ok: false,
				error: "Native probe is unavailable outside the desktop app.",
			};
		}
		if (probe.error) {
			return {
				ok: false,
				error: `Native probe rejected the file: ${probe.error}`,
			};
		}

		const imported = await deps.importMedia(path);
		if (!imported) {
			return {
				ok: false,
				error: "Native import is unavailable outside the desktop app.",
			};
		}

		// Phase 0: `octavius_import_media` stores a project-owned COPY, so the
		// row must reference `imported.path` — the picked path is only the
		// source the copy was made from. Pointing the row at the picked file
		// would keep working on the author's machine and break everywhere the
		// file is moved, renamed, or never existed (remote/url rows).
		const storedPath = imported.path ?? path;
		deps.addBinRow({
			id: imported.id,
			fileName: imported.name,
			nativePath: storedPath,
			kind: imported.kind,
			duration:
				typeof probe.duration_ms === "number"
					? probe.duration_ms / 1000
					: undefined,
			width: probe.width ?? undefined,
			height: probe.height ?? undefined,
			// Prefer the import payload (authoritative, measured at write time),
			// fall back to the probe. `undefined` means "unknown" — never 0,
			// which is what rendered as `0B` and hid a perfectly good file.
			sizeBytes: imported.size_bytes ?? probe.size_bytes ?? undefined,
			mime: imported.mime ?? probe.mime ?? undefined,
			objectUrl: nativeFileUrl(storedPath),
		});
		return { ok: true, id: imported.id, name: imported.name };
	}

	return { isOptedIn, setOptedIn, importViaNative };
}

/** The flow bound to the real native client. */
export const nativeMediaOptIn = createNativeMediaOptIn();
