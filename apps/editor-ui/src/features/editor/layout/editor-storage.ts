import type { Project, Clip, FontData } from "../engine/engine-core";
import { createEmptyProject } from "../engine/engine-core";
import { isLumetriColorParams, createLumetriColorParams } from "../engine/lumetri-types";
import { nativeFileUrl } from "../bridge/native-asset-url";
import { normalizeAdjustmentEffects } from "../engine/adjustment-effects";
import { normalizePersistedFonts } from "../utils/fonts";

export const PROJECT_STORAGE_KEY = "acs_project_v1";
/** Kept when the stored project cannot be read, so the next save cannot destroy it. */
export const PROJECT_STORAGE_BACKUP_KEY = "acs_project_v1_recovery";
export const PROJECT_SAVE_DEBOUNCE_MS = 800;

export function validateProjectLumetri(project: Project): Project {
	const validatedClips = { ...project.clips };
	let hasChanges = false;

	for (const [clipId, clip] of Object.entries(validatedClips)) {
		const appliedEffects = clip.appliedEffects || [];
		const lumetriEffect = appliedEffects.find(
			(e) => e.kind === "lumetri-color",
		);

		if (lumetriEffect && lumetriEffect.params) {
			if (!isLumetriColorParams(lumetriEffect.params)) {
				const defaultLumetri = createLumetriColorParams();
				lumetriEffect.params = defaultLumetri;
				hasChanges = true;
				console.log(`[Editor] Fixed invalid Lumetri in clip ${clipId}`);
			}
		}
	}

	return hasChanges ? { ...project, clips: validatedClips } : project;
}

export type ProjectSaveResult = { ok: true } | { ok: false; error: unknown };

/**
 * Set when unreadable stored data could not be copied aside (e.g. quota is
 * already exhausted). From then on the original bytes are the only copy, so
 * autosave must refuse to overwrite them.
 */
let storedProjectIsUnrecoverable = false;

/**
 * Persist the project. A failed write (quota exceeded, storage unavailable) is
 * REPORTED, never swallowed: the caller must not believe it autosaved.
 */
export function saveProjectToStorage(project: Project): ProjectSaveResult {
	if (storedProjectIsUnrecoverable) {
		const error = new Error(
			"The stored project could not be preserved; refusing to overwrite it",
		);
		console.error("[Editor] Project autosave refused:", error.message);
		return { ok: false, error };
	}
	// Never let a structurally invalid project overwrite the last good
	// autosave. The loader rejects a project without its root sequence on
	// reopen (it preserves the bytes and starts empty), so persisting one
	// would destroy the session instead of saving it. The pending edit is
	// kept by the caller and retried once the project is valid again.
	const rootSequenceId = project.rootSequenceId;
	if (!rootSequenceId || !project.sequences?.[rootSequenceId]) {
		const error = new Error(
			"Refusing to autosave a project without its root sequence",
		);
		console.error("[Editor] Project autosave refused:", error.message);
		return { ok: false, error };
	}
	try {
		localStorage.setItem(PROJECT_STORAGE_KEY, JSON.stringify(project));
		return { ok: true };
	} catch (error) {
		console.error("[Editor] Project autosave failed:", error);
		return { ok: false, error };
	}
}

/**
 * Keep an edit pending until it is actually persisted: a failed save must not
 * clear it, or the retry (next change, idle flush, pagehide) would save nothing.
 */
export function commitPendingSave<T>(
	pending: T | null,
	save: (value: T) => ProjectSaveResult,
): T | null {
	if (!pending) return null;
	return save(pending).ok ? null : pending;
}

/**
 * Preserve unreadable stored data under a recovery key before the caller can
 * fall back to an empty project (which the next autosave would overwrite).
 * Never overwrites an existing recovery copy. If the copy cannot be written,
 * autosave is disabled for the session so the original stays intact.
 */
function preserveUnreadableProject(): void {
	try {
		const raw = localStorage.getItem(PROJECT_STORAGE_KEY);
		if (!raw) return;
		if (!localStorage.getItem(PROJECT_STORAGE_BACKUP_KEY)) {
			localStorage.setItem(PROJECT_STORAGE_BACKUP_KEY, raw);
			console.error("[Editor] Unreadable project preserved at", PROJECT_STORAGE_BACKUP_KEY);
		}
	} catch (error) {
		storedProjectIsUnrecoverable = true;
		console.error(
			"[Editor] Could not preserve the unreadable project; autosave will not overwrite it",
			error,
		);
	}
}

export function loadProjectFromStorage(): Project {
	try {
		const raw = localStorage.getItem(PROJECT_STORAGE_KEY);
		if (!raw) return createEmptyProject();

		const parsed = JSON.parse(raw) as Partial<Project>;
		if (
			parsed &&
			typeof parsed === "object" &&
			parsed.clips &&
			parsed.tracks &&
			parsed.sequences
		) {
			const rootSeqId =
				parsed.rootSequenceId || Object.keys(parsed.sequences || {})[0];
			const seq = rootSeqId ? parsed.sequences?.[rootSeqId] : null;

			if (!rootSeqId || !seq) {
				console.log("Invalid project in storage, creating empty");
				preserveUnreadableProject();
				return createEmptyProject();
			}

			// Keep every uploaded asset. A missing object URL or a virtual
			// adjustment asset is still project data; the native load path keeps
			// it too, and deleting it here loses the user's edit. Blob URLs that
			// have a native path are resolved in place.
			const uploads = (parsed.uploads || [])
				.filter(Boolean)
				.map((upload) => {
					if (
						upload.nativePath &&
						typeof upload.objectUrl === "string" &&
						upload.objectUrl.startsWith("blob:")
					) {
						return { ...upload, objectUrl: nativeFileUrl(upload.nativePath) };
					}
					return upload;
				});

			const nativePathByAssetId = new Map<string, string>();
			for (const upload of uploads) {
				if (upload.nativePath) nativePathByAssetId.set(upload.id, upload.nativePath);
			}

			const validClips = { ...parsed.clips };
			for (const [clipId, clip] of Object.entries(validClips)) {
				if (!clip) {
					delete validClips[clipId];
					continue;
				}
				const clipAny = clip as any;
				const src = clipAny?.details?.src || clipAny?.metadata?.previewUrl;
				const nativePath = clipAny?.assetId ? nativePathByAssetId.get(clipAny.assetId) : undefined;
				if (nativePath && typeof src === "string" && src.startsWith("blob:")) {
					const resolved = nativeFileUrl(nativePath);
					clipAny.details = { ...clipAny.details, src: resolved };
					clipAny.metadata = { ...clipAny.metadata, previewUrl: resolved };
				}
				// No deletion: a dead blob source is a visible media failure, not a
				// reason to destroy the clip. Adjustment/colormatte clips are valid
				// project data and are kept, matching the native loader.
			}

			// Keep every media asset; only null entries are meaningless.
			const validMediaAssets = (parsed.mediaAssets || []).filter(Boolean);

			for (const [clipId, clip] of Object.entries(validClips)) {
				if (clip) validClips[clipId] = normalizeAdjustmentEffects(clip as Clip);
			}

			for (const [clipId, clip] of Object.entries(validClips)) {
				if (!clip) continue;
				const disp = (clip as any).display as { from: number; to: number } | undefined;
				const fromOk = disp && Number.isFinite(disp.from) && disp.from >= 0;
				const toOk = disp && Number.isFinite(disp.to) && disp.to > (disp.from ?? 0);
				if (!fromOk || !toOk) {
					const durMs = (() => {
						const raw = (clip as any).details?.duration as unknown;
						if (typeof raw === "number" && Number.isFinite(raw) && raw > 0) return raw * 1000;
						const t = (clip as any).trim;
						if (t && Number.isFinite(t.from) && Number.isFinite(t.to) && t.to > t.from) return t.to - t.from;
						return 5000;
					})();
					const safeFrom = fromOk ? (disp as any).from : 0;
					(clip as any).display = { from: safeFrom, to: safeFrom + durMs };
					const trim = (clip as any).trim as { from: number; to: number } | undefined;
					if (!trim || !Number.isFinite(trim.from) || !Number.isFinite(trim.to) || trim.to <= trim.from) {
						(clip as any).trim = { from: 0, to: durMs };
					}
				}
			}

			for (const clip of Object.values(validClips) as Clip[]) {
				const raw = (clip as unknown as { details?: Record<string, unknown> })?.details?.volume as unknown;
				if (typeof raw === "number" && raw > 0 && raw <= 2) {
					(clip as unknown as { details: Record<string, unknown> }).details.volume = Math.round(raw * 100);
				}
			}

			const defaultUi = createEmptyProject().ui;
			const parsedUi = (parsed.ui as unknown as Record<string, unknown>) || {};
			const parsedGuides = (parsedUi.guides as unknown as Record<string, unknown>) || {};
			const mergedGuides = {
				...defaultUi.guides,
				...(parsedGuides as object),
				composition: {
					...defaultUi.guides.composition,
					...((parsedGuides.composition as Record<string, unknown>) || {}),
				},
				aspectRatio: {
					...defaultUi.guides.aspectRatio,
					...((parsedGuides.aspectRatio as Record<string, unknown>) || {}),
				},
				safeZone: {
					...defaultUi.guides.safeZone,
					...((parsedGuides.safeZone as Record<string, unknown>) || {}),
					visibleKinds: {
						...defaultUi.guides.safeZone.visibleKinds,
						...((((parsedGuides.safeZone as Record<string, unknown>)?.visibleKinds as Record<string, unknown>) || {})),
					},
				},
				customOverlay: {
					...defaultUi.guides.customOverlay,
					...((parsedGuides.customOverlay as Record<string, unknown>) || {}),
				},
			};

			return {
				...createEmptyProject(),
				...parsed,
				fonts: normalizePersistedFonts(
					parsed.fonts as Array<Partial<FontData> & { family?: string }>
				),
				rootSequenceId: rootSeqId,
				uploads,
				clips: validClips,
				mediaAssets: validMediaAssets,
				ui: { ...defaultUi, ...(parsedUi as object), guides: mergedGuides },
				globalGrading: parsed.globalGrading || { enabled: false, params: {} },
				masterVolume: typeof parsed.masterVolume === "number" && Number.isFinite(parsed.masterVolume) ? parsed.masterVolume : 1,
				compactFonts: undefined,
			} as Project;
		}
		return (() => {
			console.error("[Editor] Stored project has an unexpected shape; keeping it untouched and starting empty");
			preserveUnreadableProject();
			return createEmptyProject();
		})();
	} catch (e) {
		console.error("[Editor] Failed to load project; stored data is preserved", e);
		preserveUnreadableProject();
		return createEmptyProject();
	}
}
