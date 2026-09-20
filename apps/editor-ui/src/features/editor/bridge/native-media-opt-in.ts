/**
 * bridge/native-media-opt-in.ts
 *
 * M1 one-surface opt-in (plan V2 Phase 7): the Project Media panel offers a
 * native pick → probe → import path behind an explicit toggle. The blob+OPFS
 * pipeline stays the default and is never rerouted by this module.
 *
 * CONTAINED BOUNDARY: this slice proves native ingest ownership of metadata
 * (dialog → ffprobe → SHA-256 → library row). The row lands in the bin with
 * its `nativePath` plus probe metadata so it is visible and inspectable;
 * playable-URL plumbing (asset-protocol) is the next M1 slice, so dropping
 * the row on the timeline fails loudly at source resolution instead of
 * silently playing a blob. That loud failure is the migration seam, not a
 * bug to paper over.
 */

import {
	nativeMediaClient,
	type NativeProbeResult,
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
}

/** Injectable seams so the flow is testable without Tauri or React. */
export interface MediaOptInDeps {
	storage: OptInStorage;
	pickMedia: () => Promise<string | null>;
	probeMedia: (path: string) => Promise<NativeProbeResult | null>;
	importMedia: (path: string) => Promise<{ id: string; name: string; kind: string } | null>;
	addBinRow: (row: BinRow) => void;
}

export type NativeImportOutcome =
	| { ok: true; id: string; name: string }
	| { ok: false; cancelled?: boolean; error?: string };

const OPT_IN_KEY = "octavius.nativeMediaOptIn";

function defaultStorage(): OptInStorage {
	if (typeof window !== "undefined" && window.localStorage) return window.localStorage;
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
 * one bin row. Cancel at any point resolves `{ ok: false, cancelled: true }`
 * and imports nothing.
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
			return { ok: false, error: "Native probe is unavailable outside the desktop app." };
		}
		if (probe.error) {
			return { ok: false, error: `Native probe rejected the file: ${probe.error}` };
		}

		const imported = await deps.importMedia(path);
		if (!imported) {
			return { ok: false, error: "Native import is unavailable outside the desktop app." };
		}

		deps.addBinRow({
			id: imported.id,
			fileName: imported.name,
			nativePath: path,
			kind: imported.kind,
			duration:
				typeof probe.duration_ms === "number" ? probe.duration_ms / 1000 : undefined,
			width: probe.width ?? undefined,
			height: probe.height ?? undefined,
		});
		return { ok: true, id: imported.id, name: imported.name };
	}

	return { isOptedIn, setOptedIn, importViaNative };
}

/** The flow bound to the real native client. */
export const nativeMediaOptIn = createNativeMediaOptIn();
