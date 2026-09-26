/**
 * upload-store - Pure React implementation
 * Uses engine store for state, no Zustand
 */

import { useCallback } from "react";
import { extractAudioOnly } from "@/features/editor/utils/media-extraction";
import {
  engineStore,
  createTrack,
  getTrackGroup,
  nanoid,
  type Clip,
  type EditorCommand,
  type UploadedFile,
  type ProjectFolder,
} from "@/features/editor/engine/engine-core";
import {
  addTrack,
  addClip,
  selectClip,
  setCanvas,
  setFps,
  addUpload as addUploadCmd,
  updateUpload as updateUploadCmd,
  removeUpload as removeUploadCmd,
  clearUploads as clearUploadsCmd,
  addFolder as addFolderCmd,
  removeFolder as removeFolderCmd,
  renameFolder as renameFolderCmd,
  moveFileToFolder as moveFileToFolderCmd,
  addMediaAsset as addMediaAssetCmd,
  setUploadModal,
  linkClips,
} from "@/features/editor/engine/commands";
import { selectSequenceTracks, selectTracksByGroup, selectPairedAudioTrack } from "@/features/editor/engine/selectors";
import {
  dispatchEditorCommand,
  dispatchEditorCommands,
} from "@/features/editor/bridge/dispatch-facade";
import { useUploads, useFolders, useMediaAssets, useShowUploadModal } from "@/features/editor/engine";
import { importPipeline } from "@/features/editor/media/pipeline/import-pipeline";
import { importEventBus, type ImportPersistFinishedEvent } from "@/features/editor/media/events";
import { assetResolver } from "@/features/editor/media/storage/asset-resolver";
import { isNativeShell } from "@/features/editor/bridge/native-event-bridge";
import { nativeFileUrl, preferredMediaSrc } from "@/features/editor/bridge/native-asset-url";
import { driveNativeTransport } from "@/features/editor/player/native-transport-driver";
import { driveNativeAudio } from "@/features/editor/player/native-audio-driver";
import { refreshNativePreviewNow } from "@/features/editor/player/native-preview-scrub";
import { getNativeTransport } from "@/features/editor/player/native-transport";

export function useUploadStore() {
  const uploads = useUploads();
  const folders = useFolders();
  const mediaAssets = useMediaAssets();
  const showUploadModal = useShowUploadModal();

  return {
    uploads,
    folders,
    mediaAssets,
    showUploadModal,
  };
}

export function useUploadStoreWithActions() {
  const uploads = useUploads();
  const folders = useFolders();
  const mediaAssets = useMediaAssets();
  const showUploadModal = useShowUploadModal();

  const addUpload = useCallback((upload: UploadedFile) => {
    engineStore.dispatch(addUploadCmd(upload));
  }, []);

  const addFolder = useCallback((folder: ProjectFolder) => {
    engineStore.dispatch(addFolderCmd(folder));
  }, []);

  const removeFolderAction = useCallback((id: string) => {
    engineStore.dispatch(removeFolderCmd(id));
  }, []);

  const renameFolderAction = useCallback((id: string, name: string) => {
    engineStore.dispatch(renameFolderCmd(id, name));
  }, []);

  const moveFileToFolderAction = useCallback((fileId: string, folderId: string | null) => {
    engineStore.dispatch(moveFileToFolderCmd(fileId, folderId));
  }, []);

  const addMediaAssetAction = useCallback((asset: import("@/features/editor/engine/engine-core").MediaAsset) => {
    engineStore.dispatch(addMediaAssetCmd(asset));
  }, []);

  const removeUploadAction = useCallback((id: string) => {
    engineStore.dispatch(removeUploadCmd(id));
  }, []);

  const clearUploadsAction = useCallback(() => {
    engineStore.dispatch(clearUploadsCmd());
  }, []);

  const setShowUploadModalAction = useCallback((show: boolean) => {
    engineStore.dispatch(setUploadModal(show));
  }, []);

  return {
    uploads,
    folders,
    mediaAssets,
    showUploadModal,
    addUpload,
    addFolder,
    removeFolder: removeFolderAction,
    renameFolder: renameFolderAction,
    moveFileToFolder: moveFileToFolderAction,
    addMediaAsset: addMediaAssetAction,
    removeUpload: removeUploadAction,
    clearUploads: clearUploadsAction,
    setShowUploadModal: setShowUploadModalAction,
  };
}

// Track type validation for file types
const FILE_TYPE_TO_TRACK_GROUP: Record<string, "video" | "audio" | "text" | "subtitle"> = {
  video: "video",
  image: "video",
  audio: "audio",
  text: "text",
  caption: "subtitle",
  adjustment: "video",
  colormatte: "video",
  overlay: "video",
  shape: "video",
  transition: "video",
};

export function getTrackGroupForFileType(fileType: string): "video" | "audio" | "text" | "subtitle" {
  return FILE_TYPE_TO_TRACK_GROUP[fileType] || "video";
}

export function validateFileTypeForTrack(fileType: string, trackGroup: string): { valid: boolean; error: string | null } {
  const requiredGroup = getTrackGroupForFileType(fileType);
  
  if (trackGroup !== requiredGroup) {
    const trackGroupLabel = trackGroup === "video" ? "Video" : trackGroup === "audio" ? "Audio" : trackGroup === "text" ? "Text" : "Subtitle";
    const fileGroupLabel = requiredGroup === "video" ? "Video/Image" : requiredGroup === "audio" ? "Audio" : requiredGroup === "text" ? "Text" : "Caption";
    
    return {
      valid: false,
      error: `${fileGroupLabel} clips cannot be moved to ${trackGroupLabel} tracks`,
    };
  }
  
  return { valid: true, error: null };
}

export { type UploadedFile, type ProjectFolder };

export interface MediaInsertionRange {
  sourceInMs?: number;
  sourceOutMs?: number;
}

export interface ResolvedInsertionRange {
  sourceInMs: number;
  sourceOutMs: number;
  durationMs: number;
}

export function resolveMediaInsertionRange(totalDurationMs: number, range?: MediaInsertionRange): ResolvedInsertionRange {
  const safeTotal = Number.isFinite(totalDurationMs) && totalDurationMs > 0 ? totalDurationMs : 0;
  const rawIn = range?.sourceInMs;
  const rawOut = range?.sourceOutMs;
  const sourceInMs =
    rawIn !== undefined && Number.isFinite(rawIn)
      ? Math.min(Math.max(rawIn, 0), safeTotal)
      : 0;
  const sourceOutMs =
    rawOut !== undefined && Number.isFinite(rawOut)
      ? Math.min(Math.max(rawOut, sourceInMs), safeTotal)
      : safeTotal;
  if (rawIn === 0 && rawOut === 0) {
    return { sourceInMs: 0, sourceOutMs: safeTotal, durationMs: safeTotal };
  }
  return { sourceInMs, sourceOutMs, durationMs: sourceOutMs - sourceInMs };
}

// ── Centralized sanitization — invariant: no clip with NaN/Infinity/negative display may enter state ──
function sanitizePositiveFiniteDuration(raw: unknown): number {
  const n = typeof raw === "number" ? raw : Number(raw);
  return Number.isFinite(n) && n > 0 ? n : 5;
}
function sanitizeFiniteNumber(raw: unknown, fallback: number): number {
  const n = typeof raw === "number" ? raw : Number(raw);
  return Number.isFinite(n) ? n : fallback;
}
function finiteDisplayToValues(clips: Record<string, Clip | undefined>): number[] {
  return Object.values(clips)
    .map((c) => c?.display?.to)
    .filter((v): v is number => typeof v === "number" && Number.isFinite(v));
}

// ── Extracted-audio companion: the blob the native resolver cannot open ──

/**
 * Point an extracted-audio clip at project-owned NATIVE storage.
 *
 * `extractAudioOnly` re-encodes the audio into a brand-new `blob:`. The native
 * resolver cannot open a `blob:` URL, and the companion clip is the only audio
 * in the timeline (the video clip is muted on purpose), so leaving it as a blob
 * makes the whole project silent while every other symptom looks healthy.
 *
 * Streams the extracted bytes through the same ingest path as the original
 * upload and returns the asset-protocol URL PLUS the ingested file's native
 * identity. The caller must write BOTH into the companion clip:
 *
 * - `details.src` = the asset URL (what the webview/waveform loads);
 * - `details.nativePath` = the absolute stored path (what
 *   `octavius_media::resolve_clip_media` prefers — no URL decoding, no asset
 *   scope, no dependence on the webview's authorization).
 *
 * Falls back to the blob URL with no native identity when there is no shell
 * or the ingest fails — the browser build genuinely needs the blob, and a
 * failed native ingest must not lose the extracted audio.
 */
async function adoptExtractedAudioUrl(extracted: {
  url: string;
  file: File;
}): Promise<{ url: string; nativePath: string | null; assetId: string | null }> {
  if (!isNativeShell())
    return { url: extracted.url, nativePath: null, assetId: null };
  try {
    const { streamFileToNativeStorage } = await import(
      "@/features/editor/bridge/native-ingest"
    );
    const fileName = extracted.file.name || "extracted-audio.m4a";
    const imported = await streamFileToNativeStorage(extracted.file, fileName);
    if (!imported.path)
      return { url: extracted.url, nativePath: null, assetId: null };
    return {
      url: nativeFileUrl(imported.path),
      nativePath: imported.path,
      assetId: imported.id,
    };
  } catch (error) {
    console.error(
      "[audio-split] native ingest of extracted audio failed; the companion clip " +
        "stays a blob and native playback will be silent",
      error,
    );
    return { url: extracted.url, nativePath: null, assetId: null };
  }
}

// ── Dead blob detection — blob URLs die on reload; ?? cannot detect a dead string ──
async function isBlobUrlAlive(url: string): Promise<boolean> {
  if (!url.startsWith("blob:")) return true;
  const controller = new AbortController();
  const timeout = window.setTimeout(() => controller.abort(), 3000);
  try {
    const res = await fetch(url, { signal: controller.signal });
    if (res.body) {
      try { await res.body.cancel(); } catch { /* ignore */ }
    }
    return res.ok;
  } catch {
    return false;
  } finally {
    window.clearTimeout(timeout);
  }
}

/**
 * Resolve a playable source URL for an upload.
 * - If objectUrl is a live blob or a non-blob URL (https, asset://), use it.
 * - If the blob is dead, recover via assetRef (OPFS) and patch the store so the fix sticks.
 * - Returns null when no playable source can be recovered. Never throws.
 */
export async function resolvePlayableSource(upload: UploadedFile): Promise<string | null> {
  if (upload.objectUrl) {
    let alive = true;
    try {
      const isBlob = upload.objectUrl.startsWith("blob:");
      alive = isBlob ? await isBlobUrlAlive(upload.objectUrl) : true;
    } catch { alive = false; }
    if (alive) return upload.objectUrl;
  }
  if (upload.assetRef) {
    try {
      const resolved = await assetResolver.createObjectUrl(upload.assetRef);
      if (resolved) {
        try { engineStore.dispatch(updateUploadCmd(upload.id, { objectUrl: resolved })); } catch { /* ignore */ }
        return resolved;
      }
    } catch { /* OPFS error — treat as unrecoverable */ }
  }
  if (upload.objectUrl && !upload.objectUrl.startsWith("blob:")) return upload.objectUrl;
  return null;
}

export async function addFileToTimeline(
  upload: UploadedFile,
  targetTrackId?: string,
  dropTimeMs?: number,
  range?: MediaInsertionRange
): Promise<{ success: boolean; error: string | null; clipId?: string }> {
  // Normalize ingestion fields at the boundary — covers Pexels, research-download, and direct imports
  const safeUpload: UploadedFile = {
    ...upload,
    duration: sanitizePositiveFiniteDuration((upload as any).duration),
    fps: sanitizeFiniteNumber((upload as any).fps, 30),
    width: sanitizeFiniteNumber((upload as any).width, 1920),
    height: sanitizeFiniteNumber((upload as any).height, 1080),
  } as UploadedFile;
  // Use the sanitized copy for the rest of the pipeline
  upload = safeUpload;
  console.log("[addFileToTimeline] upload:", upload.fileName, "type:", upload.type, "targetTrackId:", targetTrackId?.slice(0,6), "dropTimeMs:", dropTimeMs);

  // Resolve playable source before placing: dead blob URLs (after reload) must recover via assetRef.
  // Native-preview fixation: when the upload carries a native reference,
  // the asset-protocol URL wins over any blob URL — it is the only `src`
  // value `octavius_media::resolve_media_source` can decode, so both the
  // TS clip (`details.src`) and the Rust mirror receive it. A bare `blob:`
  // src would make the native renderer skip the clip (black monitor) while
  // the web player still shows video.
  const nativeSrc = preferredMediaSrc({ nativePath: upload.nativePath, objectUrl: upload.objectUrl });
  const needsPlayableSource = upload.type === "video" || upload.type === "image" || upload.type === "audio";
  let playableSrc: string | null = nativeSrc || upload.objectUrl || null;
  if (needsPlayableSource) {
    if (nativeSrc) {
      playableSrc = nativeSrc;
      if (nativeSrc !== upload.objectUrl) {
        upload = { ...upload, objectUrl: nativeSrc } as UploadedFile;
      }
    } else {
      const resolved = await resolvePlayableSource(upload);
      if (!resolved) {
        return { success: false, error: "Media file missing — please re-import." };
      }
      playableSrc = resolved;
      // Keep the sanitized upload in sync so details/metadata use the recovered URL
      if (resolved !== upload.objectUrl) {
        upload = { ...upload, objectUrl: resolved } as UploadedFile;
      }
    }
  }

  const state = engineStore.getState();
  
  // Check if this is the FIRST clip - if so, set project settings
  const existingClips = Object.keys(state.clips || {}).length;
  const rootSeqId = state.rootSequenceId;
  const sequence = rootSeqId ? state.sequences[rootSeqId] : null;
  
  if (existingClips === 0 && upload.type === "video") {
    // First video sets PROJECT settings (canvas size and fps)
    const projectWidth = upload.width || 1920;
    const projectHeight = upload.height || 1080;
    const projectFps = upload.fps || 30;
    
    // Set canvas to match first video's resolution
    if (projectWidth && projectHeight) {
      dispatchEditorCommand(setCanvas(projectWidth, projectHeight));
    }
    // Set FPS to match first video
    if (projectFps) {
      dispatchEditorCommand(setFps(projectFps));
    }
  }
  
  const sourceDurationSec = sanitizePositiveFiniteDuration(upload.duration);
  const sourceRange = resolveMediaInsertionRange(sourceDurationSec * 1000, range);
  const durationSec = sourceRange.durationMs / 1000;
  const durationMs = sourceRange.durationMs;
  const playheadTime = state.ui?.playheadTime ?? 0;

  type ClipType = Clip["type"];
  const clipType: ClipType =
    upload.type === "audio"
      ? "audio"
      : upload.type === "image"
      ? "image"
      : upload.type === "adjustment"
      ? "adjustment"
      : upload.type === "colormatte"
      ? "colormatte"
      : "video";

  type TrackType = "video" | "audio" | "text" | "caption" | "overlay";
  
  let trackType: TrackType;
  let trackGroup: "video" | "audio" | "text" | "subtitle";
  
  // Enforce strict track assignment based on file type
  if (upload.type === "audio") {
    // Audio MUST go to audio track only
    trackType = "audio";
    trackGroup = "audio";
  } else if (upload.type === "image") {
    // Image goes to video track (for display)
    trackType = "video";
    trackGroup = "video";
  } else if (upload.type === "video") {
    // Video MUST go to video track only
    trackType = "video";
    trackGroup = "video";
  } else if (upload.type === "adjustment" || upload.type === "colormatte") {
    // Adjustment layer and color matte go to video track
    trackType = "video";
    trackGroup = "video";
  } else {
    // Default to video track for unknown types
    trackType = "video";
    trackGroup = "video";
  }
  
  // If a specific target track is provided, use it directly
  let targetTrack: ReturnType<typeof createTrack> | undefined;
  let startMs = 0;
  
  if (targetTrackId) {
    // Use the specified track
    targetTrack = state.tracks[targetTrackId];
    if (!targetTrack) {
      return { success: false, error: "Target track not found" };
    }

    // VALIDATE: Check if file type is allowed on this track
    const trackGroup = getTrackGroup(targetTrack);
    const uploadType = upload.type || "video";
    const validation = validateFileTypeForTrack(uploadType, trackGroup);
    if (!validation.valid) {
      return { success: false, error: validation.error };
    }

    // Get existing clips on this track
    const trackClips = Object.values(state.clips).filter(
      c => c && c.trackId === targetTrackId
    ) as Clip[];

    if (dropTimeMs !== undefined) {
      // Place at the exact drop position, clamped to available gaps
      const sortedClips = trackClips
        .slice()
        .sort((a, b) => a.display.from - b.display.from);

      let placed = false;
      for (let i = 0; i < sortedClips.length; i++) {
        const clip = sortedClips[i];
        // Check gap before this clip
        const gapStart = i === 0 ? 0 : sortedClips[i - 1].display.to;
        const gapEnd = clip.display.from;
        if (dropTimeMs >= gapStart && dropTimeMs + durationMs <= gapEnd) {
          startMs = dropTimeMs;
          placed = true;
          break;
        }
      }
      if (!placed) {
        // Check gap after last clip
        const lastClip = sortedClips[sortedClips.length - 1];
        if (lastClip && dropTimeMs >= lastClip.display.to) {
          startMs = dropTimeMs;
        } else if (lastClip && dropTimeMs < sortedClips[0].display.from) {
          // Drop is before all clips — place at drop position
          startMs = dropTimeMs;
        } else {
          // No gap big enough — place after last clip
          startMs = lastClip ? lastClip.display.to : 0;
        }
      }
    } else if (trackClips.length > 0) {
      // No drop position provided — append to end (fallback for + button)
      // Guard: ignore poisoned clips with non-finite display.to
      const finiteEnds = trackClips.map(c => c.display.to).filter((v): v is number => Number.isFinite(v));
      startMs = finiteEnds.length > 0 ? Math.max(...finiteEnds) : 0;
    }
  }
  
  // Get tracks from the correct group (only if no specific target)
  let existingTracks: ReturnType<typeof createTrack>[] = [];
  if (!targetTrack) {
    existingTracks = selectTracksByGroup(trackGroup)(state);
  }
  
  const trackNumber = !targetTrack ? existingTracks.length + 1 : 1;
  const prefix = trackGroup === "video" ? "V" : trackGroup === "audio" ? "A" : trackGroup === "text" ? "T" : "S";
  const trackName = !targetTrack ? `${prefix}${trackNumber}` : targetTrack.name;
  
  let track: ReturnType<typeof createTrack> | undefined;
  // Whether the lane below is brand new (vs. an existing lane we appended to).
  // New lanes must travel to Rust together with the clip in ONE ordered batch —
  // two un-awaited mirrors can arrive out of order and Rust's reducer declines
  // ADD_CLIP whose track does not exist yet (the "clip shows but native preview
  // is black" divergence). See dispatch-facade:dispatchEditorCommands.
  let createdNewTrack = false;
  
  if (targetTrack) {
    // Use provided track
    track = targetTrack;
  } else if (existingTracks.length > 0) {
    // Find the empty track or the one with lowest end time
    let bestTrack = existingTracks[0];
    let maxEndMs = 0;
    
    for (const t of existingTracks) {
      const trackClips = Object.values(state.clips).filter(
        c => c && c.trackId === t.id
      );
      if (trackClips.length > 0) {
        const finiteEnds = trackClips.map(c => c.display.to).filter((v): v is number => Number.isFinite(v));
        const lastEnd = finiteEnds.length > 0 ? Math.max(...finiteEnds) : 0;
        if (lastEnd > maxEndMs) {
          maxEndMs = lastEnd;
          bestTrack = t;
        }
      } else if (maxEndMs === 0) {
        bestTrack = t;
      }
    }
    
    track = bestTrack;
    const trackClips = Object.values(state.clips).filter(
      c => c && c.trackId === track!.id
    );
    if (trackClips.length > 0) {
      const finiteEnds = trackClips.map(c => c.display.to).filter((v): v is number => Number.isFinite(v));
      startMs = finiteEnds.length > 0 ? Math.max(...finiteEnds) : 0;
    } else {
      startMs = 0;
    }
  } else {
    // Create new track with proper name and order
    const newOrder = existingTracks.length;
    const newTrackName = `${prefix}${newOrder + 1}`;
    track = createTrack(trackType, {
      name: newTrackName,
      order: newOrder,
    });
    createdNewTrack = true;
    console.log("[addFileToTimeline] creating new track:", newTrackName, track.id.slice(0,6), "for", upload.fileName);
    startMs = 0;
  }

  // Final invariant: never insert non-finite display
  if (!Number.isFinite(startMs) || !Number.isFinite(durationMs) || durationMs <= 0) {
    return { success: false, error: "Invalid clip timing — please re-import the media." };
  }
  const finalFrom = startMs;
  const finalTo = startMs + durationMs;
  if (!Number.isFinite(finalFrom) || !Number.isFinite(finalTo) || finalTo <= finalFrom) {
    return { success: false, error: "Invalid clip timing — please re-import the media." };
  }

  const clipId = nanoid();
  const clip: Clip = {
    id: clipId,
    type: clipType,
    trackId: track.id,
    assetId: upload.id,
    name: upload.fileName,
    display: { from: finalFrom, to: finalTo },
    trim: { from: sourceRange.sourceInMs, to: sourceRange.sourceOutMs },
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
      src: playableSrc ?? upload.objectUrl,
      width: upload.width ?? 1920,
      height: upload.height ?? 1080,
      name: upload.fileName,
      volume: 100,
      playbackRate: 1,
      ...(upload.type === "audio" ? { audioSourceType: "standalone" as const } : {}),
      ...(upload.type === "colormatte" ? { color: upload.color } : {}),
    },
    appliedEffects: [],
    effectIds: [],
    keyframeIds: [],
    sourceFps: upload.fps,
    sourceDuration: sourceDurationSec,
    insertionIn: sourceRange.sourceInMs,
    insertionOut: sourceRange.sourceOutMs,
    metadata: {
      previewUrl: upload.type === "video" ? (playableSrc ?? upload.objectUrl) : undefined,
      duration: sourceDurationSec,
      width: upload.width,
      height: upload.height,
      fps: upload.fps,
    },
  };

  const nativeBatch: EditorCommand[] = [];
  if (createdNewTrack) nativeBatch.push(addTrack(track));
  nativeBatch.push(addClip(clip, track.id));
  await dispatchEditorCommands(nativeBatch);

  // Extend sequence duration when the new clip exceeds the current bounds.
  // Use skipHistory so the undo stack stays clean (LOAD_PROJECT is otherwise undoable).
  const freshState = engineStore.getState();
  const currentSeq = freshState.sequences[freshState.rootSequenceId];
  if (currentSeq) {
    const newEndMs = startMs + durationMs;
    if (newEndMs > currentSeq.duration) {
      const updatedSeq = { ...currentSeq, duration: newEndMs };
      void dispatchEditorCommand(
        {
          type: "LOAD_PROJECT",
          payload: {
            project: {
              ...freshState,
              sequences: {
                ...freshState.sequences,
                [freshState.rootSequenceId]: updatedSeq,
              },
            },
          },
        },
        { skipHistory: true },
      );
    }
  }

  void dispatchEditorCommand(selectClip(clipId));

  // Reveal the new clip: move playhead + preview to the clip's start so a
  // plus-button append that lands off-screen is immediately visible. This
  // was the core UX gap where "nothing happens" — the clip was at the track
  // end, the playhead stayed at the old position, and the preview showed
  // stale content.
  const seekTargetMs = finalFrom;
  void dispatchEditorCommand({ type: "SET_PLAYHEAD", payload: { timeMs: seekTargetMs } } as any);
  // Native parity: the reveal above only moves the web playhead. Drive the
  // native clock to the same position so the engine, audio, and paused
  // native preview follow the new clip instead of keeping stale truth.
  // While playing the live stream self-heals from the invalidated snapshot,
  // so only paused inserts need an explicit seek + refresh.
  if (getNativeTransport()?.playing !== true) {
    void driveNativeTransport({ type: "seek", timeMs: seekTargetMs });
    void driveNativeAudio({ type: "seek", timeMs: seekTargetMs });
    refreshNativePreviewNow();
  }

  return { success: true, error: null, clipId };
}

/**
 * Add a video to the timeline with proper audio extraction.
 * Creates a muted video clip on the video track and an extracted audio clip
 * on the audio track paired with that video track (Vn <-> An via pairedTrackId).
 * Extraction runs on ANY video track — not just V1.
 */
export async function addVideoWithAudioExtraction(
  upload: UploadedFile,
  targetTrackId?: string,
  dropTimeMs?: number,
  range?: MediaInsertionRange
): Promise<{
  success: boolean;
  error: string | null;
  videoClipId?: string | null;
  audioClipId?: string | null;
}> {
  // Normalize duration and resolve playable source before anything else.
  // Dead blob URLs (after reload/Fast Refresh) must be detected via fetch and
  // recovered through OPFS — the old ?? logic kept dead strings.
  const sourceDurationSec = sanitizePositiveFiniteDuration((upload as any).duration);
  const sourceRange = resolveMediaInsertionRange(sourceDurationSec * 1000, range);
  // Native-preview fixation: prefer the asset-protocol URL for native
  // uploads (see addFileToTimeline) so the video clip's `details.src`
  // stays Rust-resolvable.
  const sourceUrl =
    preferredMediaSrc({ nativePath: upload.nativePath, objectUrl: upload.objectUrl }) ||
    (await resolvePlayableSource(upload));

  console.log("[audio-split] Starting audio extraction for:", upload.fileName, "source:", sourceUrl ? sourceUrl.slice(0, 60) : "null");
  if (!sourceUrl) {
    return { success: false, error: "Media file missing — please re-import.", videoClipId: null, audioClipId: null };
  }
  // Keep upload in sync with the recovered URL for the downstream addFileToTimeline call
  const resolvedUpload: UploadedFile = sourceUrl !== upload.objectUrl ? ({ ...upload, objectUrl: sourceUrl } as UploadedFile) : upload;

  let extractedAudioUrl: string;
  let extractedAudioNativePath: string | null = null;
  let extractedAudioAssetId: string | null = null;
  try {
    const extraction = extractAudioOnly(sourceUrl, sourceRange.sourceInMs / 1000, sourceRange.sourceOutMs / 1000);
    // Watchdog: if metadata never loads / decode hangs, don't leave the + button dead forever.
    const timeoutMs = 25000;
    const extracted = await Promise.race([
      extraction,
      new Promise<never>((_, reject) => window.setTimeout(() => reject(new Error("Audio extraction timed out")), timeoutMs)),
    ]);
    // Phase 0 follow-up (the "imported video plays silent" defect): the
    // extraction re-encodes the audio into a FRESH blob, so this companion
    // clip's `src` is a `blob:` URL that the Rust resolver cannot open. The
    // video clip is deliberately muted (volume 0) with the audio living here,
    // so an unresolvable companion means the whole timeline is SILENT even
    // though the original upload was migrated correctly.
    //
    // Stream the extracted bytes into the same project-owned native storage the
    // original file went into, and point the clip at that — BOTH the
    // web-loadable asset URL (`details.src`) AND the absolute stored path
    // (`details.nativePath`, which the native resolver prefers and which never
    // depends on the asset protocol's authorization).
    const adopted = await adoptExtractedAudioUrl(extracted);
    extractedAudioUrl = adopted.url;
    extractedAudioNativePath = adopted.nativePath;
    extractedAudioAssetId = adopted.assetId;
    console.log("[audio-split] Audio extracted successfully:", extractedAudioUrl);
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    const isTimeout = msg.includes("timed out");
    console.warn(isTimeout ? "[audio-split] Audio extraction timed out, adding video without audio split" : "[audio-split] Audio extraction failed, adding video without audio split:", err);
    const r = await addFileToTimeline(resolvedUpload, targetTrackId, dropTimeMs, range);
    return { success: r.success, error: r.error, videoClipId: r.clipId ?? null };
  }

  // Step 1: Add the video clip (muted, since audio is extracted) — use the resolved upload so details.src is playable
  const result = await addFileToTimeline(resolvedUpload, targetTrackId, dropTimeMs, range);
  if (!result.success) return result;

  // Step 2: Mute the video clip (addFileToTimeline sets volume: 100).
  // Use the exact clip that was just created — never a "most recently added"
  // heuristic, which can pick an unrelated existing clip (e.g. an older clip
  // later on V1) and route the audio to the wrong track.
  const freshState = engineStore.getState();
  const videoClip = result.clipId
    ? (freshState.clips[result.clipId] as Clip | undefined)
    : undefined;
  if (videoClip) {
    void dispatchEditorCommand({
      type: "UPDATE_CLIP",
      payload: { clipId: videoClip.id, details: { volume: 0 } },
    });
  }

  // Step 3: Resolve (or create) the audio track paired with the video track.
  // Pairing is via stable track identity (pairedTrackId), never track names.
  const videoTrackId = videoClip?.trackId ?? targetTrackId;
  const audioTrack = ensurePairedAudioTrack(freshState, videoTrackId);

  // Step 4: Create the audio clip with the extracted audio blob
  const videoStartMs = videoClip?.display.from ?? 0;
  const videoEndMs = videoClip?.display.to ?? videoStartMs + sourceRange.durationMs;

  const audioClipId = nanoid();
  const audioClip: Clip = {
    id: audioClipId,
    type: "audio",
    trackId: audioTrack.id,
    // The companion's media is the INGESTED wav, not the video upload: pointing
    // `assetId` at the video row would attribute the wrong asset to this clip.
    assetId: extractedAudioAssetId ?? upload.id,
    name: upload.fileName,
    display: { from: videoStartMs, to: videoEndMs },
    trim: { from: sourceRange.sourceInMs, to: sourceRange.sourceOutMs },
    sourceDuration: sourceDurationSec,
    insertionIn: sourceRange.sourceInMs,
    insertionOut: sourceRange.sourceOutMs,
    transform: {
      x: 0, y: 0, scaleX: 1, scaleY: 1,
      rotate: 0, opacity: 1, flipX: false, flipY: false,
      anchorX: 0.5, anchorY: 0.5,
    },
    details: {
      src: extractedAudioUrl,
      // Native identity for `octavius_media::resolve_clip_media` (preferred
      // over `src`, immune to asset-protocol scope/authorization failures).
      // Absent in the browser build and when native ingest failed — the
      // resolver then falls back to `src` exactly as before.
      ...(extractedAudioNativePath ? { nativePath: extractedAudioNativePath } : {}),
      width: 0, height: 0,
      name: upload.fileName,
      volume: 100,
      playbackRate: 1,
      audioSourceType: "extracted",
    },
    appliedEffects: [],
    effectIds: [],
    keyframeIds: [],
    metadata: {
      duration: sourceDurationSec,
    },
  };

  void dispatchEditorCommand(addClip(audioClip, audioTrack.id));

  // Step 5: Link the video clip to its audio companion via linkGroupId
  if (videoClip) {
    void dispatchEditorCommand(linkClips([videoClip.id, audioClipId]));
  }

  // Step 6: Select both clips
  if (videoClip) {
    void dispatchEditorCommand({
      type: "SET_SELECTION",
      payload: { clipIds: [videoClip.id, audioClipId] },
    });
  }

  return { success: true, error: null, videoClipId: videoClip?.id ?? null, audioClipId };
}

export interface MediaDropPlacement {
  upload: UploadedFile;
  targetTrackId?: string;
  dropTimeMs?: number;
  range?: MediaInsertionRange;
}

export async function placeMediaDrop({
  upload,
  targetTrackId,
  dropTimeMs,
  range,
}: MediaDropPlacement): Promise<{ success: boolean; error: string | null }> {
  const existingUploads = engineStore.getState().uploads || [];
  if (!existingUploads.find((candidate) => candidate.id === upload.id)) {
    void dispatchEditorCommand(addUploadCmd(upload));
  }
  return upload.type === "video"
    ? addVideoWithAudioExtraction(upload, targetTrackId, dropTimeMs, range)
    : addFileToTimeline(upload, targetTrackId, dropTimeMs, range);
}

/**
 * Resolve the audio track paired with a video track by stable identity
 * (Track.pairedTrackId), creating it when missing. Never derives pairing
 * from track names. The new audio track mirrors the video track's order and
 * sets pairedTrackId on both sides so the pairing persists.
 */
function ensurePairedAudioTrack(
  state: ReturnType<typeof engineStore.getState>,
  videoTrackId?: string
): ReturnType<typeof createTrack> {
  console.log("[ensurePairedAudioTrack] videoTrackId:", videoTrackId?.slice(0,6), "videoTrack:", videoTrackId ? state.tracks[videoTrackId]?.name : "-", "audioTracks:", selectTracksByGroup("audio")(state).map(t=>`${t.name}:${t.pairedTrackId?.slice(0,4) ?? '-'}`).join(", "));
  const existing = videoTrackId ? selectPairedAudioTrack(state, videoTrackId) : null;
  if (existing) {
    console.log("[ensurePairedAudioTrack] reuse paired:", existing.name);
    return existing;
  }

  const audioTracks = selectTracksByGroup("audio")(state);
  const videoTrack = videoTrackId ? state.tracks[videoTrackId] : undefined;

  // Naming: V2 -> A2, etc. If video track has parseable number, try to reuse
  // an existing unpaired audio track with the same number first (e.g. a
  // manually created A2 that hasn't been paired yet). This prevents creating
  // A3 when A2 already exists but is unpaired.
  const videoNum = videoTrack?.name?.match(/^V(\d+)$/i);
  const baseNumber = videoNum ? Number(videoNum[1]) : audioTracks.length + 1;
  if (videoNum) {
    const candidateName = `A${baseNumber}`;
    const existingByName = audioTracks.find((t) => t.name === candidateName && !t.pairedTrackId);
    if (existingByName) {
      if (videoTrack) {
        void dispatchEditorCommand({
          type: "UPDATE_TRACK",
          payload: { trackId: videoTrack.id, pairedTrackId: existingByName.id },
        });
      }
      void dispatchEditorCommand({
        type: "UPDATE_TRACK",
        payload: { trackId: existingByName.id, pairedTrackId: videoTrackId },
      });
      return existingByName;
    }
  }

  const takenNames = new Set(audioTracks.map((t) => t.name));
  let trackNumber = baseNumber;
  while (takenNames.has(`A${trackNumber}`)) trackNumber++;

  // Order new audio track after the last audio track (max + 1) to keep
  // audio lanes contiguous. Don't mirror video order — audio group is
  // ordered independently.
  const maxAudioOrder = audioTracks.reduce((m, t) => Math.max(m, t.order ?? 0), -1);
  const order = maxAudioOrder + 1;

  const newAudioTrack = createTrack("audio", {
    name: `A${trackNumber}`,
    order,
  });
  console.log("[ensurePairedAudioTrack] creating new audio track:", newAudioTrack.name, newAudioTrack.id.slice(0,6), "paired to video", videoTrack?.name);
  void dispatchEditorCommand(addTrack(newAudioTrack));

  // Pair both directions by stable identity.
  if (videoTrack) {
    void dispatchEditorCommand({
      type: "UPDATE_TRACK",
      payload: { trackId: videoTrack.id, pairedTrackId: newAudioTrack.id },
    });
  }
  void dispatchEditorCommand({
    type: "UPDATE_TRACK",
    payload: { trackId: newAudioTrack.id, pairedTrackId: videoTrackId },
  });

  return newAudioTrack;
}

export interface UploadReport {
  uploaded: UploadedFile[];
  failed: Array<{ name: string; reason: string }>;
  summary: { requested: number; uploaded: number; failed: number };
}

export async function handleFileUpload(files: File[]): Promise<UploadReport> {
  const uploaded: UploadedFile[] = [];
  const failed: Array<{ name: string; reason: string }> = [];

  // Subscribe to persist-finished events to update upload status async
  const unsubscribe = importEventBus.on("import:persist-finished", (event: ImportPersistFinishedEvent) => {
    // `persistStatus` is project state, so it goes through the facade. It is
    // low frequency (a status transition, not a 0-100 progress tick), so the
    // native leg is not a per-frame cost.
    void dispatchEditorCommand(updateUploadCmd(event.fileId, {
      persistStatus: event.status,
    }));
  });

  try {
    for (const file of files) {
      try {
        const result = await importPipeline.importFile({ file });

        // Phase 0 default ingest (shell): the pipeline's blob row is only the
        // fallback identity. Stream the bytes into project-owned native
        // storage and let the native URL win — it is the only `src` the Rust
        // resolver can decode. A native failure keeps the blob row (the web
        // player still shows it) but is reported loudly, never swallowed.
        let nativeStoredPath: string | undefined;
        let nativeSizeBytes: number | undefined;
        // The native import is what registers the media row in the authoritative
        // store, so its id is the one identity both stores must agree on.
        // Adopting it here (instead of keeping the pipeline's local id) is what
        // stops the file existing twice in the media library — once as the
        // pipeline blob row and once as the native row — which used to show up
        // as a duplicate entry until the next reload re-hydrated from native.
        let nativeAssetId: string | undefined;
        if (isNativeShell()) {
          try {
            const { streamFileToNativeStorage } = await import(
              "@/features/editor/bridge/native-ingest"
            );
            const imported = await streamFileToNativeStorage(file, file.name);
            nativeStoredPath = imported.path;
            nativeSizeBytes = imported.size_bytes ?? undefined;
            nativeAssetId = imported.id;
          } catch (nativeError) {
            console.error("[upload] native ingest failed, keeping blob row", nativeError);
          }
        }
        // One id for the media asset and its upload row, always.
        const assetId = nativeAssetId ?? result.assetId;
        const runtimeObjectUrl =
          nativeStoredPath !== undefined ? nativeFileUrl(nativeStoredPath) : result.runtimeUrl;

        // Extract metadata from the normalized probe result
        const videoStream = result.probe.streams.find((s) => s.kind === "video");
        const durationMs = result.probe.durationMs?.value ?? 0;
        const fps = result.probe.frameRate?.value ?? (videoStream as { frameRate?: { value?: number } } | undefined)?.frameRate?.value;

        // Dispatch MediaAsset. Through the facade: this row is project state,
        // so it has to land in the authoritative store, not only the local
        // mirror (a local-only dispatch here left the media library empty after
        // a reload).
        void dispatchEditorCommand(addMediaAssetCmd({
          id: assetId,
          name: result.fileName,
          kind: result.kind as "video" | "image" | "audio",
          duration: durationMs > 0 ? durationMs / 1000 : undefined,
          width: videoStream && "width" in videoStream ? videoStream.width : undefined,
          height: videoStream && "height" in videoStream ? videoStream.height : undefined,
          fps,
          probe: result.probe,
          persistStatus: result.assetRef ? "pending" : "skipped",
          assetRef: result.assetRef,
          decodeStrategy: result.plan.strategy,
        }));

        // Dispatch UploadedFile
        const upload: UploadedFile = {
          id: assetId,
          fileName: result.fileName,
          filePath: `local/${Date.now()}_${result.fileName}`,
          fileSize: nativeSizeBytes ?? result.fileSize,
          contentType: file.type,
          type: result.kind as "video" | "image" | "audio",
          objectUrl: runtimeObjectUrl,
          nativePath: nativeStoredPath ?? undefined,
          file,
          status: "completed",
          progress: 100,
          createdAt: Date.now(),
          duration: durationMs > 0 ? durationMs / 1000 : undefined,
          width: videoStream && "width" in videoStream ? videoStream.width : undefined,
          height: videoStream && "height" in videoStream ? videoStream.height : undefined,
          fps,
          probe: result.probe,
          persistStatus: result.assetRef ? "pending" : "skipped",
          assetRef: result.assetRef,
          decodeStrategy: result.plan.strategy,
        };

        void dispatchEditorCommand(addUploadCmd(upload));
        uploaded.push(upload);
      } catch (error) {
        // Isolate per-file failures: one bad file must not abort the batch.
        failed.push({
          name: file.name,
          reason: error instanceof Error ? error.message : String(error),
        });
      }
    }
  } finally {
    unsubscribe();
  }

  return {
    uploaded,
    failed,
    summary: { requested: files.length, uploaded: uploaded.length, failed: failed.length },
  };
}

