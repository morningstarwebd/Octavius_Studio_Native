import { engineStore } from "@/features/editor/engine";
import type { Clip, UploadedFile, MediaAsset, ProjectFolder, Track } from "@/features/editor/engine";
import { assetResolver } from "@/features/editor/media/storage/asset-resolver";
import { assetRefFileName } from "@/features/editor/media/storage/asset-ref";
import { opfsMediaStore } from "@/features/editor/media/storage/opfs-media-store";
import { resolveClipRef, type ClipResolution } from "./semantic-resolve";

/** Read-only access to the live editor state for agent tools. */
export function getProject() {
  return engineStore.getState();
}

/**
 * Outcome of resolving an editor object by natural-language reference.
 *
 * The agent must never mutate when `status` is `ambiguous` or `none` — it must
 * either present the candidates to the user or report that nothing matched.
 */
export type ResolutionStatus =
  | "exact-id"
  | "exact-name"
  | "semantic"
  | "selection"
  | "unique"
  | "ambiguous"
  | "none";

export interface Resolution<T> {
  status: ResolutionStatus;
  match: T | null;
  candidates: Array<{ id: string; name: string }>;
  kind?: string;
}

function toCandidates<T extends { id: string; name?: string }>(
  items: T[],
): Array<{ id: string; name: string }> {
  return items.map((i) => ({ id: i.id, name: i.name ?? "" }));
}

function resolveByName<T extends { id: string; name?: string }>(
  ref: string,
  items: T[],
): Resolution<T> {
  const lower = ref.toLowerCase();
  if (items.some((i) => i.id === ref)) {
    return { status: "exact-id", match: items.find((i) => i.id === ref)!, candidates: [] };
  }
  const exact = items.filter((i) => (i.name ?? "").toLowerCase() === lower);
  if (exact.length === 1) {
    return { status: "exact-name", match: exact[0], candidates: [] };
  }
  const fuzzy = items.filter((i) => (i.name ?? "").toLowerCase().includes(lower));
  if (fuzzy.length === 1) {
    return { status: "unique", match: fuzzy[0], candidates: [] };
  }
  if (fuzzy.length > 1) {
    return { status: "ambiguous", match: null, candidates: toCandidates(fuzzy) };
  }
  return { status: "none", match: null, candidates: [] };
}

/**
 * Strict clip resolution. Delegates to the semantic ladder in semantic-resolve:
 * Exact ID -> Exact name -> Semantic/positional -> Unique fuzzy -> Multiple -> ASK -> No match -> FAIL.
 * When no ref is given, falls back to the single selected clip (if any).
 */
export function resolveClipStrict(ref?: string): Resolution<Clip> {
  if (!ref) {
    const s = engineStore.getState();
    const sel = s.ui?.selection?.[0];
    const clip = sel ? s.clips[sel] : undefined;
    if (clip) return { status: "semantic", match: clip, candidates: [], kind: "selection" };
    return { status: "none", match: null, candidates: [] };
  }
  const r: ClipResolution = resolveClipRef(ref);
  return {
    status: r.status,
    match: r.match,
    candidates: r.candidates.map((c) => ({ id: c.id, name: c.name })),
    kind: r.kind,
  };
}

/** Strict upload/media resolution. */
export function resolveUploadStrict(ref?: string): Resolution<UploadedFile> {
  const uploads = engineStore.getState().uploads;
  if (ref) {
    const r = resolveByName(ref, uploads);
    // Uploads use `fileName` instead of `name`.
    if (r.status !== "none") return r;
  }
  // Try fileName for uploads specifically.
  if (ref) {
    const lower = ref.toLowerCase();
    const byName = uploads.filter((u) => (u.fileName ?? "").toLowerCase().includes(lower));
    if (byName.length === 1) return { status: "unique", match: byName[0], candidates: [] };
    if (byName.length > 1)
      return {
        status: "ambiguous",
        match: null,
        candidates: byName.map((u) => ({ id: u.id, name: u.fileName })),
      };
  }
  return resolveSelectedUpload();
}

function resolveSelectedUpload(): Resolution<UploadedFile> {
	const s = engineStore.getState();
	const selected = s.ui?.selection?.[0];
	const hit = s.uploads.find((u) => u.id === selected);
	if (hit) return { status: "selection", match: hit, candidates: [] };
	return { status: "none", match: null, candidates: [] };
}

/** Upper bound on how many candidates a single question lists. */
const MAX_ASK_CANDIDATES = 10;

export interface UploadCandidateAsk {
	kind: "selection";
	candidates: Array<{ id: string; name: string }>;
	question: string;
}

/**
 * Locked plan 05.4: several plausible assets must become a QUESTION, not a
 * dead end.
 *
 * Previously "Import the video into the timeline" with three videos and no
 * selection fell through to `{status:"none"}`, which tools reported as
 * "Media asset not found." — technically true, uselessly. Returns `null`
 * whenever the target is already unambiguous (exactly one asset, or one
 * selected), so complete requests are never interrupted.
 */
export function resolveUploadCandidates(
	uploads: Array<Pick<UploadedFile, "id"> & { fileName?: string }>,
	selectedId: string | null,
): UploadCandidateAsk | null {
	// An explicit selection is a decision the human already made.
	if (selectedId && uploads.some((u) => u.id === selectedId)) return null;
	if (uploads.length === 1) return null;
	if (uploads.length === 0) return null;

	const shown = uploads.slice(0, MAX_ASK_CANDIDATES);
	const names = shown.map((u) => u.fileName ?? u.id);
	const total = uploads.length;
	const list = names.map((n, i) => `${i + 1}. ${n}`).join("\n");
	const question =
		total > shown.length
			? `I found ${total} videos in Project Media. Which one should I use? (showing the first ${shown.length})\n${list}`
			: total === 2
				? `I found two videos in Project Media. Which one should I use?\n${list}`
				: `I found ${total} videos in Project Media. Which one should I use?\n${list}`;

	return {
		kind: "selection",
		candidates: shown.map((u) => ({ id: u.id, name: u.fileName ?? u.id })),
		question,
	};
}

/**
 * Bridge a project-library row into the upload shape timeline placement
 * needs. The bytes are NOT copied: playable-source resolution at placement
 * time (`resolvePlayableSource`, native-path preference) works off the
 * carried `assetRef` / `nativePath`, so a bridged row plays exactly like the
 * library entry it came from.
 */
export function bridgeMediaAsset(asset: MediaAsset): UploadedFile {
	return {
		id: asset.id,
		fileName: asset.name,
		filePath: asset.nativePath ?? "",
		fileSize: 0,
		contentType:
			asset.kind === "video"
				? "video/mp4"
				: asset.kind === "audio"
					? "audio/mpeg"
					: "image/png",
		type: asset.kind,
		objectUrl: "",
		status: "completed",
		progress: 100,
		createdAt: Date.now(),
		duration: asset.duration,
		width: asset.width,
		height: asset.height,
		fps: asset.fps,
		folderId: null,
		persistStatus: asset.persistStatus,
		assetRef: asset.assetRef,
		nativePath: asset.nativePath,
		sourceUrl: asset.sourceUrl,
	};
}

/**
 * Project-media resolution across BOTH inventories.
 *
 * Upload rows win (backwards compatible). Library rows (`mediaAssets`:
 * native-ingested / downloaded assets) resolve second, bridged into the
 * upload shape — previously the agent could neither list nor touch them, so
 * "import the video from the project media" died with "Media asset not
 * found." even with the file sitting in the library.
 */
export function resolveMediaStrict(ref?: string): Resolution<UploadedFile> {
	const fromUploads = resolveUploadStrict(ref);
	if (fromUploads.match) return fromUploads;
	const assets = engineStore.getState().mediaAssets ?? [];
	if (ref && assets.length > 0) {
		const r = resolveByName(ref, assets);
		if (r.match) return { ...r, match: bridgeMediaAsset(r.match) };
		if (r.status === "ambiguous") return { ...r, match: null };
	}
	return fromUploads;
}

/** Strict folder resolution. */
export function resolveFolderStrict(ref?: string): Resolution<ProjectFolder> {
  if (!ref) return { status: "none", match: null, candidates: [] };
  return resolveByName(ref, engineStore.getState().folders);
}

/** Strict track resolution (for transition tools). */
export function resolveTrackStrict(ref?: string): Resolution<Track> {
  const tracks = Object.values(engineStore.getState().tracks);
  if (ref) return resolveByName(ref, tracks);
  return { status: "none", match: null, candidates: [] };
}

/** Build an agent-facing error result from a non-matching resolution. */
export function resolutionError<T>(
  r: Resolution<T>,
  noun: string,
): { ok: false; error: string; matches?: Array<{ id: string; name: string }> } {
  if (r.status === "ambiguous") {
    return {
      ok: false,
      error: `Multiple ${noun} match. Ask the user which one to use.`,
      matches: r.candidates,
    };
  }
  return { ok: false, error: `No ${noun} found.` };
}

/**
 * Resolve a clip's playable source URL from its linked media asset.
 *
 * Uses the canonical AssetResolver so persisted (OPFS) assets resolve after a
 * reload, not just in-memory object URLs. Returns null only when no playable
 * source can be found.
 */
export async function getClipSourceUrl(clip: Clip): Promise<string | null> {
  const s = engineStore.getState();
  const upload = s.uploads.find((u) => u.id === clip.assetId);
  if (!upload) {
    // Some clips carry their own src (e.g. extracted audio, text).
    const src = (clip.details as { src?: unknown })?.src;
    return typeof src === "string" ? src : null;
  }
  if (upload.objectUrl) return upload.objectUrl;
  if (upload.assetRef) {
    const url = await assetResolver.createObjectUrl(upload.assetRef);
    if (url) return url;
  }
  const src = (clip.details as { src?: unknown })?.src;
  return typeof src === "string" ? src : null;
}

/**
 * Recover a File for an upload regardless of where its bytes live:
 * in-memory File → refetched object URL → OPFS-backed blob. Returns null when
 * the asset cannot be materialized (e.g. missing persisted file).
 */
export async function resolveUploadFile(upload: UploadedFile): Promise<File | null> {
  if (upload.file) return upload.file;
  const makeFile = (blob: Blob): File =>
    new File([blob], upload.fileName, {
      type: upload.contentType || blob.type || "application/octet-stream",
    });

  if (upload.objectUrl) {
    try {
      const blob = await (await fetch(upload.objectUrl)).blob();
      return makeFile(blob);
    } catch {
      // fall through to OPFS
    }
  }
  if (upload.assetRef) {
    const fileName = assetRefFileName(upload.assetRef);
    if (fileName) {
      const blob = await opfsMediaStore.get(fileName);
      if (blob) return makeFile(blob);
    }
  }
  return null;
}
