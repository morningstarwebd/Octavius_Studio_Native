/**
 * bridge/native-asset-url.ts
 *
 * Turn an absolute filesystem path into a URL the webview can actually load.
 *
 * ── Why a helper ──
 *
 * A native import produces a file on disk, not a `File` object, so there is no
 * `URL.createObjectURL` step and therefore no `blob:` URL. The React player
 * consumes `details.src` as a media URL in ~30 places, so the value written at
 * import time has to be loadable as-is — a raw Windows path is not.
 *
 * Tauri's answer is the **asset protocol**: `convertFileSrc(path)` returns
 * `http://asset.localhost/<percent-encoded path>` on Windows and
 * `asset://localhost/<percent-encoded path>` elsewhere, which the webview
 * serves from disk. That URL is also exactly what the Rust side decodes back
 * into a path (`octavius_media::resolve_media_source`), so ONE value in
 * `details.src` satisfies both renderers — no parallel fields to drift.
 *
 * ── Why not `@tauri-apps/api` ──
 *
 * Same reason as `native-event-bridge.ts`: the web build must not gain a Tauri
 * dependency. Tauri 2 injects `convertFileSrc` on
 * `window.__TAURI_INTERNALS__`, so this uses it when present and otherwise
 * replicates its two-line body. Both branches produce the identical string, so
 * a version that stops exposing the helper still yields working URLs.
 *
 * Outside the shell there is nothing to convert to: callers get the path back
 * unchanged, which is the honest "no native storage here" answer.
 */

/** The slice of Tauri's injected internals this module needs. */
interface TauriInternalsWithFileSrc {
	convertFileSrc?: (filePath: string, protocol?: string) => string;
}

function injectedConvertFileSrc(): ((path: string) => string) | null {
	if (typeof window === "undefined") return null;
	const internals = (
		window as unknown as { __TAURI_INTERNALS__?: TauriInternalsWithFileSrc }
	).__TAURI_INTERNALS__;
	if (!internals || typeof internals.convertFileSrc !== "function") return null;
	return (path: string) => internals.convertFileSrc!(path);
}

/** True when `value` looks like a filesystem path rather than a URL. */
export function looksLikeFilePath(value: string): boolean {
	if (!value) return false;
	// A scheme means it is already a URL (blob:, http:, asset:, data:, ...).
	if (/^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(value)) {
		// Windows drive letters look like a one-letter scheme (`C:`), so they
		// are explicitly re-classified as paths.
		return /^[a-zA-Z]:[\\/]/.test(value);
	}
	return true;
}

/**
 * Build the asset-protocol URL for an absolute path.
 *
 * Returns the input unchanged when it is already a URL (a `blob:`/`http:`/`asset:`
 * value needs no conversion), when the path is empty, or when the code is not
 * running in a Tauri host — in the last case a path is the only truthful thing
 * to return, and the caller's `<video>` will fail visibly rather than silently
 * load something else.
 */
export function nativeFileUrl(path: string): string {
	if (!path) return path;
	if (!looksLikeFilePath(path)) return path;

	const convert = injectedConvertFileSrc();
	// [media-debug] import/display diagnosis: which converter produced the URL matters —
	// the injected Tauri helper and the fallback replica encode differently.
	console.debug("[media-debug] nativeFileUrl", {
		path,
		injectedConvertPresent: convert !== null,
		userAgent: typeof navigator !== "undefined" ? navigator.userAgent : "no-navigator",
	});
	if (convert) {
		const url = convert(path);
		console.debug("[media-debug] nativeFileUrl -> injected", { path, url });
		return url;
	}

	// Replica of Tauri 2's `convertFileSrc` for a host that does not expose it.
	const encoded = encodeURIComponent(path);
	const isWindows =
		typeof navigator !== "undefined" && /windows/i.test(navigator.userAgent);
	const url = isWindows
		? `http://asset.localhost/${encoded}`
		: `asset://localhost/${encoded}`;
	console.debug("[media-debug] nativeFileUrl -> fallback-replica", { path, url, isWindows });
	return url;
}

/**
 * The best playable `src` for a media record: its native file when it has one,
 * otherwise whatever URL it already carried.
 *
 * This is the single decision point for "what goes into `details.src`", so the
 * timeline drop, the upload record, and any future importer cannot disagree.
 */
export function preferredMediaSrc(record: {
	nativePath?: string | null;
	objectUrl?: string | null;
}): string {
	// [media-debug] single decision point for "what goes into details.src" —
	// log which branch won so a blank monitor can be traced to its source.
	const winner = record.nativePath ? "nativePath" : record.objectUrl ? "objectUrl" : "empty";
	const src = record.nativePath ? nativeFileUrl(record.nativePath) : (record.objectUrl ?? "");
	console.debug("[media-debug] preferredMediaSrc", {
		winner,
		nativePath: record.nativePath ?? null,
		objectUrl: record.objectUrl ?? null,
		src,
	});
	return src;
}
