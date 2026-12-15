// Split module entry point (mechanical restructure — public API unchanged).
﻿/**
 * engine/selectors.ts — FIXED
 *
 * REVIEW FIXES:
 *   - Removed selectClipAsTrackItem, selectTrackItemsMap, selectTrackItemIds.
 *     These were legacy compatibility helpers that encouraged old-model reads
 *     to survive in the main selector API.
 *   - They have been moved to engine/migration-adapter.ts which is explicitly
 *     marked for deletion once the last consumer (player, timeline) is migrated.
 *   - This file now contains ONLY pure engine selectors. No ITrackItem shapes.
 *   - Added null/undefined safety for SSR
 *
 * USAGE:
 *   import { selectActiveClip, selectOrderedTracks } from "../engine/selectors";
 *   const clip = useEngineSelector(selectActiveClip);
 */

// Safe array getter
// ─── Lumetri Color Effect Selectors ───────────────────────────────────────────────
export {
	selectAllClips,
	selectClipsMap,
	selectActiveClip,
	selectClipAtPlayhead,
	selectSelectedClips,
	selectAudibleVolumeTargets,
	isSelfAudioMuted,
	selectClipsAtPlayhead,
	selectClipById,
	selectTrackClips,
	selectOrderedTracks,
	selectTrackById,
	selectTrackForClip,
	selectTimelineGroups,
	selectTracksByGroup,
	selectPairedAudioTrack,
	selectTrackMatrix,
	selectSequenceTracks,
	selectRootSequence,
	selectDuration,
	selectContentEndMs,
	selectFps,
	selectCanvasSize,
	selectTimebase,
	selectPixelAspect,
	selectSelection,
	selectPlayheadTime,
	selectZoom,
	selectScroll,
	selectIsSingleSelection,
	selectHasSelection,
	selectClipCount,
	selectIsEmpty,
	selectNaturalEndMs,
	selectTransitions,
	selectTransitionForClips,
	selectTransitionsForClip,
} from "./part_01";
export type { TrackGroup } from "./part_01";
export {
	selectTransitionAtTime,
	selectSelectedTransition,
	shallowArrayEqual,
	shallowObjectEqual,
	selectLayoutState,
	selectCropState,
	selectDownloadState,
	selectFolderState,
	selectUploads,
	selectFolders,
	selectMediaAssets,
	selectShowUploadModal,
	selectFonts,
	selectCompactFonts,
	selectKeyframesByClip,
	selectClipKeyframes,
	selectSceneMoveableRef,
	selectBackground,
	selectViewTimeline,
	selectTimelineMarkers,
	selectMarkerById,
	selectMarkersInRange,
	selectMarkerTimes,
	selectLumetriParams,
	selectLumetriModule,
	selectHasLumetriEffect,
	selectActiveRotoscopeSubject,
	selectRotoscopePanelOpen,
	selectRotoscopePanelPosition,
	selectSendTextBehindRotoscopeSubject,
	selectRotoscopeSubjectTrack,
	selectRotoscopeSourceTrack,
	selectTrackAboveRotoscopeSubject,
	selectAudioGraphPanelOpen,
	selectMonitoredAudioClip,
} from "./part_02";
