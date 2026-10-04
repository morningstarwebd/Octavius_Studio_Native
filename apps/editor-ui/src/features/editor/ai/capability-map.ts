/**
 * Editor Capability Parity Map — SINGLE SOURCE OF TRUTH.
 *
 * Canonical inventory of every meaningful state-changing (and read-only)
 * operation a human user can perform in the editor, mapped to the engine
 * command that backs it, the AI tool that exposes it, and the approval
 * policy / slash alias for it.
 *
 * Derived consumers (all read from here "where practical"):
 *   - approval-policy.ts  -> APPROVAL_REQUIRED_TOOLS (from `approval: true`)
 *   - tool descriptions   -> `description`
 *   - slash-commands.ts    -> command table (from `slash`)
 *   - docs / audit        -> this file
 *
 * The engine remains the source of truth for *behavior*; this map is the
 * source of truth for *coverage*. No capability is invented by the AI — every
 * `engineApi` points at a real command in src/features/editor/engine.
 *
 * status legend:
 *   implemented -> tool exists and works
 *   partial     -> tool exists but missing params/coverage
 *   bug         -> tool exists but behaves incorrectly vs the UI/engine
 *   missing     -> no tool yet (to be implemented)
 *   ui-only     -> a user action that is explicitly NOT exposed to the agent
 *                  (pure navigation, disabled in UI, or non-state-changing)
 */

export type CapabilityCategory =
  | "read"
  | "transport"
  | "clip"
  | "track"
  | "caption"
  | "text"
  | "effect"
  | "transition"
  | "marker"
  | "media"
  | "selection"
  | "view"
  | "project"
  | "sequence"
  | "keyframe"
  | "grading"
  | "render"
  | "motion"
  | "help"
  | "research"
  | "agent";

export type ResolverKind = "clip" | "track" | "upload" | "marker" | "caption" | "none";

export type CapabilityStatus = "implemented" | "partial" | "bug" | "missing" | "ui-only";

export interface Capability {
  /** Must match the AI tool name when a tool exists. */
  id: string;
  category: CapabilityCategory;
  label: string;
  description: string;
  /** Real engine command(s) in src/features/editor/engine. */
  engineApi: string;
  resolver: ResolverKind;
  destructive: boolean;
  /** Implies the tool is gated by APPROVAL_REQUIRED_TOOLS. */
  approval: boolean;
  /** Slash alias (without leading "/"), or null if no alias. */
  slash: string | null;
  /** Resolvable from a natural-language reference (clip/track/upload name, etc.). */
  nl: boolean;
  /** Tool verifies the outcome against engine state after executing. */
  verify: boolean;
  /** Executes as a single undoable editor operation. */
  undo: boolean;
  status: CapabilityStatus;
  note?: string;
}

export const CAPABILITIES: Capability[] = [
  // ── READ-ONLY (agent-readable context) ──────────────────────────────────────
  { id: "get_project_summary", category: "read", label: "Read project", description: "Summarize tracks, clips, selection, playhead, folders.", engineApi: "selectors", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: false, undo: false, status: "implemented" },
  { id: "get_media_assets", category: "read", label: "Read media", description: "List uploaded media assets and folders.", engineApi: "selectors", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: false, undo: false, status: "implemented" },
  { id: "search_clips", category: "read", label: "Search clips", description: "Find clips by name/text across the timeline.", engineApi: "selectors", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: false, undo: false, status: "implemented" },
  { id: "get_clip", category: "read", label: "Read clip", description: "Inspect one clip's properties.", engineApi: "selectors", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: false, undo: false, status: "implemented" },
  { id: "get_track", category: "read", label: "Read track", description: "Inspect one track.", engineApi: "selectors", resolver: "track", destructive: false, approval: false, slash: null, nl: true, verify: false, undo: false, status: "implemented" },
  { id: "get_available_effects", category: "read", label: "List effects", description: "List the enabled video effects and their parameters.", engineApi: "VIDEO_EFFECTS", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: false, undo: false, status: "implemented" },
  { id: "list_markers", category: "read", label: "List markers", description: "List timeline markers.", engineApi: "selectors", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: false, undo: false, status: "implemented" },
  { id: "list_transitions", category: "read", label: "List transitions", description: "List the 104 available transitions and their parameters.", engineApi: "VIDEO_TRANSITIONS", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: false, undo: false, status: "implemented" },

  // ── TRANSPORT / PLAYBACK ─────────────────────────────────────────────────────
  { id: "play", category: "transport", label: "Play", description: "Start timeline playback.", engineApi: "setPlaying(true) + player.play()", resolver: "none", destructive: false, approval: false, slash: "play", nl: false, verify: true, undo: false, status: "implemented" },
  { id: "pause", category: "transport", label: "Pause", description: "Pause timeline playback.", engineApi: "setPlaying(false) + player.pause()", resolver: "none", destructive: false, approval: false, slash: "pause", nl: false, verify: true, undo: false, status: "implemented" },
  { id: "stop", category: "transport", label: "Stop", description: "Stop playback and return playhead to 0.", engineApi: "setPlaying(false) + setPlayhead(0) + native seek", resolver: "none", destructive: false, approval: false, slash: "stop", nl: false, verify: true, undo: false, status: "implemented" },
  { id: "loop", category: "transport", label: "Loop region", description: "Set work-area in/out points for looping.", engineApi: "setMarkIn / setMarkOut", resolver: "none", destructive: false, approval: false, slash: "loop", nl: true, verify: true, undo: false, status: "implemented" },
  { id: "step_frame", category: "transport", label: "Step frame", description: "Move playhead by one frame (±).", engineApi: "setPlayhead(±frame) + native seek", resolver: "none", destructive: false, approval: false, slash: "step", nl: false, verify: true, undo: false, status: "implemented" },
  { id: "set_playhead", category: "transport", label: "Seek", description: "Move the playhead to a time.", engineApi: "setPlayhead + native seek", resolver: "none", destructive: false, approval: false, slash: "go", nl: true, verify: true, undo: false, status: "implemented" },
  { id: "undo", category: "transport", label: "Undo", description: "Undo the last editor action.", engineApi: "engineStore.undo()", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: false, undo: false, status: "implemented" },
  { id: "redo", category: "transport", label: "Redo", description: "Redo the last undone action.", engineApi: "engineStore.redo()", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: false, undo: false, status: "implemented" },
  { id: "set_zoom", category: "view", label: "Zoom timeline", description: "Set timeline zoom level (or fit).", engineApi: "setZoom", resolver: "none", destructive: false, approval: false, slash: "zoom", nl: false, verify: true, undo: false, status: "implemented" },
  { id: "set_scroll", category: "view", label: "Scroll timeline", description: "Pan the timeline view.", engineApi: "setScroll", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: true, undo: false, status: "implemented" },

  // ── CLIP OPERATIONS ─────────────────────────────────────────────────────────
  { id: "add_to_timeline", category: "clip", label: "Add to timeline", description: "Add a media asset to the timeline.", engineApi: "addClip / addFileToTimeline", resolver: "upload", destructive: false, approval: false, slash: "add", nl: true, verify: true, undo: true, status: "implemented" },
  { id: "trim_clip", category: "clip", label: "Trim", description: "Trim a clip's display/source in or out (linked companions synced).", engineApi: "trimClip (+ linked sync)", resolver: "clip", destructive: false, approval: false, slash: "trim", nl: true, verify: true, undo: true, status: "implemented" },
  { id: "split_clip", category: "clip", label: "Split", description: "Split a clip at a time.", engineApi: "splitClip", resolver: "clip", destructive: false, approval: false, slash: "split", nl: true, verify: true, undo: true, status: "implemented" },
  { id: "move_clip", category: "clip", label: "Move", description: "Move a clip to a time/track.", engineApi: "moveClip", resolver: "clip", destructive: false, approval: false, slash: "move", nl: true, verify: true, undo: true, status: "implemented" },
  { id: "delete_clip", category: "clip", label: "Delete clip", description: "Delete one or many clips (resolves collections).", engineApi: "deleteClips", resolver: "clip", destructive: true, approval: true, slash: "delete", nl: true, verify: true, undo: true, status: "implemented" },
  { id: "duplicate_clip", category: "clip", label: "Duplicate", description: "Clone a clip onto a new lane.", engineApi: "cloneClip", resolver: "clip", destructive: false, approval: false, slash: "duplicate", nl: true, verify: true, undo: true, status: "implemented" },
  { id: "ripple_delete", category: "clip", label: "Ripple delete", description: "Delete clip and shift later clips left to close the gap (single undo).", engineApi: "deleteClips + moveClip (batched)", resolver: "clip", destructive: true, approval: true, slash: "ripple", nl: true, verify: true, undo: true, status: "implemented" },
  { id: "merge_clips", category: "clip", label: "Merge clips", description: "Merge two adjacent same-track clips (validated: same track/type, adjacent, no effects on video/audio).", engineApi: "mergeClips", resolver: "clip", destructive: true, approval: true, slash: "merge", nl: true, verify: true, undo: true, status: "implemented", note: "Lossy flatten (effects stripped)." },
  { id: "unmerge_clip", category: "clip", label: "Unmerge clip", description: "Expand a merged clip back to children.", engineApi: "unmergeClip", resolver: "clip", destructive: false, approval: false, slash: "unmerge", nl: true, verify: true, undo: true, status: "implemented" },
  { id: "toggle_clip_enabled", category: "clip", label: "Enable/disable clip", description: "Toggle a clip's enabled flag across its whole link group.", engineApi: "updateDetails({enabled}) + getLinkedClipIds", resolver: "clip", destructive: false, approval: false, slash: "enable", nl: true, verify: true, undo: true, status: "implemented" },
  { id: "set_clip_label", category: "clip", label: "Set clip label", description: "Set a clip's label color.", engineApi: "setClipLabel", resolver: "clip", destructive: false, approval: false, slash: "label", nl: true, verify: true, undo: true, status: "implemented" },
  { id: "rename_clip", category: "clip", label: "Rename clip", description: "Rename a clip.", engineApi: "updateClipProperties({name})", resolver: "clip", destructive: false, approval: false, slash: "rename", nl: true, verify: true, undo: true, status: "implemented" },
  { id: "update_clip_properties", category: "clip", label: "Edit clip properties", description: "Transform/audio/adjustments: position, scale, rotation, opacity, volume, speed, flip, crop, anchor, blur/brightness/contrast/saturation, timeRemap.", engineApi: "updateTransform / updateDetails / setVolume / setPlaybackRate", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented", note: "Units normalized at the tool boundary: opacity 0-1|0-100 auto, volume 0-2 -> percent, playbackRate 0.1-4." },
  { id: "copy_clip_attributes", category: "clip", label: "Copy attributes", description: "Copy a clip's effects (+ optional transform) to the agent clipboard.", engineApi: "selectors (read)", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: false, undo: false, status: "implemented" },
  { id: "paste_clip_attributes", category: "clip", label: "Paste attributes", description: "Paste copied effects onto a clip (append or replace).", engineApi: "applyEffect / removeEffect (batched)", resolver: "clip", destructive: true, approval: true, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "link_clips", category: "clip", label: "Link clips", description: "Link clips so they move together.", engineApi: "linkClips", resolver: "clip", destructive: false, approval: false, slash: "link", nl: true, verify: true, undo: true, status: "implemented" },
  { id: "unlink_clips", category: "clip", label: "Unlink clips", description: "Unlink previously linked clips.", engineApi: "unlinkClips", resolver: "clip", destructive: false, approval: false, slash: "unlink", nl: true, verify: true, undo: true, status: "implemented" },
  { id: "analyze_silence", category: "clip", label: "Analyze silence", description: "Detect silent regions in a clip.", engineApi: "silence detection", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: false, undo: false, status: "implemented" },
  { id: "remove_silence", category: "clip", label: "Remove silence", description: "Ripple-delete detected silence regions (single undo).", engineApi: "silence detection + applyAutoCutSilence (batched)", resolver: "clip", destructive: true, approval: true, slash: "silence", nl: true, verify: true, undo: true, status: "implemented" },
  { id: "transcribe_media", category: "clip", label: "Transcribe", description: "Auto-generate captions via the caption backend (hosted or local).", engineApi: "transcribe service", resolver: "upload", destructive: false, approval: true, slash: "captions", nl: true, verify: true, undo: true, status: "implemented", note: "Requires a running caption backend (CAPTION_BACKEND_URL or local spawn); friendly error when unreachable." },

  // ── TRACK OPERATIONS ────────────────────────────────────────────────────────
  { id: "add_track", category: "track", label: "Add track", description: "Add a video/audio/subtitle track (auto V2/A2 naming, always correct order).", engineApi: "addTrack / createTrack", resolver: "track", destructive: false, approval: false, slash: "track", nl: true, verify: true, undo: true, status: "implemented" },
  { id: "add_tracks", category: "track", label: "Add tracks (batch)", description: "Add several tracks at once, optionally after an anchor track.", engineApi: "addTrack (batched)", resolver: "track", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "delete_track", category: "track", label: "Delete track", description: "Delete a track and its clips.", engineApi: "removeTrack", resolver: "track", destructive: true, approval: true, slash: "track", nl: true, verify: true, undo: true, status: "implemented" },
  { id: "insert_track", category: "track", label: "Insert track", description: "Insert a track above/below another (preserves custom names).", engineApi: "addTrack + updateTrack (group renumber)", resolver: "track", destructive: false, approval: false, slash: "track", nl: true, verify: true, undo: true, status: "implemented" },
  { id: "reorder_track", category: "track", label: "Reorder track", description: "Move a track to a new position (auto-names renumbered, custom names kept).", engineApi: "updateTrack({order})", resolver: "track", destructive: false, approval: false, slash: "track", nl: true, verify: true, undo: true, status: "implemented" },
  { id: "update_track", category: "track", label: "Edit track", description: "Mute/lock/hide/rename a track.", engineApi: "updateTrack", resolver: "track", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },

  // ── CAPTIONS (manual + backend) ─────────────────────────────────────────────
  { id: "add_caption", category: "caption", label: "Add caption", description: "Add a caption clip on the subtitle (S) track; auto-create S1 if missing.", engineApi: "addClip(type:'caption')", resolver: "caption", destructive: false, approval: false, slash: "caption", nl: true, verify: true, undo: true, status: "implemented" },
  { id: "update_caption", category: "caption", label: "Edit caption", description: "Set caption text/styling (mirrors subtitle-edit-panel).", engineApi: "updateDetails / updateTransform", resolver: "caption", destructive: false, approval: false, slash: "caption", nl: true, verify: true, undo: true, status: "implemented" },

  // ── TEXT ────────────────────────────────────────────────────────────────────
  { id: "add_text", category: "text", label: "Add text", description: "Add a text clip on a text (T) track.", engineApi: "addClip(type:'text')", resolver: "none", destructive: false, approval: false, slash: "text", nl: false, verify: true, undo: true, status: "implemented" },
  { id: "update_text", category: "text", label: "Edit text", description: "Edit text content and styling (font, size, color, align, weight, spacing, lineHeight, gradient, background, stroke, shadow, glow, animation via details).", engineApi: "updateDetails / updateTransform", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },

  // ── EFFECTS ─────────────────────────────────────────────────────────────────
  { id: "apply_effect", category: "effect", label: "Apply effect", description: "Apply one of the enabled video effects with its real parameters.", engineApi: "applyEffect", resolver: "clip", destructive: false, approval: false, slash: "effect", nl: true, verify: true, undo: true, status: "implemented" },
  { id: "remove_effect", category: "effect", label: "Remove effect", description: "Remove an effect from a clip.", engineApi: "removeEffect", resolver: "clip", destructive: true, approval: true, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "update_effect", category: "effect", label: "Edit effect", description: "Update an effect's parameters (easing/intensity/etc.).", engineApi: "updateEffectParams", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },

  // ── TRANSITIONS ─────────────────────────────────────────────────────────────
  { id: "apply_transition", category: "transition", label: "Apply transition", description: "Apply one of 104 transitions with durationMs/alignment/easing/placement/reverse/params between clips.", engineApi: "applyTransition", resolver: "clip", destructive: false, approval: false, slash: "transition", nl: true, verify: true, undo: true, status: "implemented" },
  { id: "update_transition", category: "transition", label: "Edit transition", description: "Change transition duration/alignment/easing/placement/reverse/params.", engineApi: "updateTransition", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: true, undo: true, status: "implemented" },
  { id: "remove_transition", category: "transition", label: "Remove transition", description: "Remove a transition.", engineApi: "removeTransition", resolver: "none", destructive: true, approval: true, slash: null, nl: false, verify: true, undo: true, status: "implemented" },

  // ── MARKERS ─────────────────────────────────────────────────────────────────
  { id: "add_marker", category: "marker", label: "Add marker", description: "Add a timeline marker at a time.", engineApi: "addMarker", resolver: "marker", destructive: false, approval: false, slash: "marker", nl: true, verify: true, undo: true, status: "implemented" },
  { id: "update_marker", category: "marker", label: "Edit marker", description: "Edit a marker's time/label/color.", engineApi: "updateMarker", resolver: "marker", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "goto_next_marker", category: "marker", label: "Next marker", description: "Move the playhead to the next marker.", engineApi: "setPlayhead", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: true, undo: false, status: "implemented" },
  { id: "goto_previous_marker", category: "marker", label: "Previous marker", description: "Move the playhead to the previous marker.", engineApi: "setPlayhead", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: true, undo: false, status: "implemented" },
  { id: "remove_marker", category: "marker", label: "Remove marker", description: "Remove a timeline marker.", engineApi: "removeMarker", resolver: "marker", destructive: true, approval: true, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "clear_markers", category: "marker", label: "Clear markers", description: "Remove all timeline markers.", engineApi: "clearMarkers", resolver: "none", destructive: true, approval: true, slash: null, nl: false, verify: true, undo: true, status: "implemented" },

  // ── KEYFRAMES ───────────────────────────────────────────────────────────────
  { id: "set_keyframe", category: "keyframe", label: "Set keyframe", description: "Add/update a keyframe for an animatable clip property OR an applied-effect parameter (clip-local time, playhead default; per-side interpolation + bezier handles).", engineApi: "setKeyframeTrack (keyframe-engine addKeyframe)", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "update_keyframe", category: "keyframe", label: "Update keyframe", description: "Change one existing keyframe's value, interpolation or bezier handles.", engineApi: "keyframe-engine updateKeyframeValue/Interpolation/Handle", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "copy_keyframes", category: "keyframe", label: "Copy keyframes", description: "Copy a property's keyframe track to the agent clipboard.", engineApi: "keyframe-engine copyKeyframes", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: false, status: "implemented" },
  { id: "paste_keyframes", category: "keyframe", label: "Paste keyframes", description: "Paste copied keyframes onto a clip + property with an optional time offset.", engineApi: "keyframe-engine pasteKeyframes", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "remove_keyframe", category: "keyframe", label: "Remove keyframe", description: "Remove one keyframe by time or the whole property track.", engineApi: "setKeyframeTrack / removeKeyframeTrack", resolver: "clip", destructive: true, approval: true, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "get_keyframes", category: "keyframe", label: "Read keyframes", description: "Inspect a clip's keyframe tracks.", engineApi: "selectors", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: false, undo: false, status: "implemented" },
  { id: "clear_clip_keyframes", category: "keyframe", label: "Clear clip keyframes", description: "Remove all keyframe tracks from a clip.", engineApi: "clearKeyframesForClip", resolver: "clip", destructive: true, approval: true, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "list_keyframable_properties", category: "keyframe", label: "List keyframable properties", description: "List built-in animatable properties AND (with clipId) the keyframable params of the clip's applied effects.", engineApi: "property-registry + appliedEffects controls", resolver: "clip", destructive: false, approval: false, slash: null, nl: false, verify: false, undo: false, status: "implemented" },

  // ── AUDIO DSP (production library exposure) ────────────────────────────────
  { id: "get_audio_effect_catalog", category: "effect", label: "Audio effect catalog", description: "List every production audio DSP effect with real parameters.", engineApi: "AUDIO_EFFECTS registry", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: false, undo: false, status: "implemented" },
  { id: "apply_audio_effect", category: "effect", label: "Apply audio effect", description: "Apply audio DSP (compressor, EQ, limiter, NR, reverb, pitch, LUFS...) to an audio/video clip.", engineApi: "applyEffect (audio kind)", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "update_audio_effect", category: "effect", label: "Update audio effect", description: "Update an applied audio effect's parameters.", engineApi: "updateEffectParams", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "remove_audio_effect", category: "effect", label: "Remove audio effect", description: "Remove an applied audio effect.", engineApi: "removeEffect", resolver: "clip", destructive: true, approval: true, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "list_audio_effects", category: "effect", label: "List applied audio effects", description: "List audio DSP effects on a clip.", engineApi: "selectors", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: false, undo: false, status: "implemented" },
  { id: "set_audio_fades", category: "effect", label: "Audio fades", description: "Set/remove audio fade-in/out (ms) — honored by preview and export renderers.", engineApi: "updateDetails({fadeInMs,fadeOutMs})", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "duck_audio_under_clips", category: "effect", label: "Duck audio", description: "Keyframe music volume down under speech spans (auto-detects voice/music tracks) and back up between them.", engineApi: "setKeyframeTrack(volume) batched", resolver: "track", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "reset_audio_ducking", category: "effect", label: "Reset ducking", description: "Remove volume keyframes from a music track's clips.", engineApi: "removeKeyframeTrack batched", resolver: "track", destructive: true, approval: true, slash: null, nl: true, verify: true, undo: true, status: "implemented" },

  // ── MASKS (opacity-mask system; rotoscope excluded by design) ──────────────
  { id: "add_mask", category: "effect", label: "Add mask", description: "Add an ellipse/rect mask to a clip (geometry in frame percent; feather/opacity/expansion/invert).", engineApi: "updateDetails({masks})", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "update_mask", category: "effect", label: "Update mask", description: "Update a mask's geometry or properties.", engineApi: "updateDetails({masks})", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "remove_mask", category: "effect", label: "Remove mask", description: "Remove a mask from a clip.", engineApi: "updateDetails({masks})", resolver: "clip", destructive: true, approval: true, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "list_masks", category: "effect", label: "List masks", description: "List a clip's masks.", engineApi: "selectors", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: false, undo: false, status: "implemented" },

  // ── STYLE / COMPOSITING ────────────────────────────────────────────────────
  { id: "set_blend_mode", category: "effect", label: "Set blend mode", description: "Set a clip's blend/compositing mode (27 Premiere-style modes).", engineApi: "updateDetails({blendMode})", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "get_blend_mode", category: "effect", label: "Get blend mode", description: "Read a clip's current blend mode.", engineApi: "selectors", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: false, undo: false, status: "implemented" },
  { id: "set_global_grading", category: "grading", label: "Global grading", description: "Apply a project-wide grading layer over all clips.", engineApi: "setGlobalGrading", resolver: "none", destructive: false, approval: true, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "get_global_grading", category: "grading", label: "Read global grading", description: "Read the project-wide grading layer.", engineApi: "selectors", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: false, undo: false, status: "implemented" },
  { id: "toggle_effect", category: "effect", label: "Toggle any effect", description: "Enable/disable ANY applied effect (video, audio, Lumetri) without removing it.", engineApi: "toggleEffect", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },

  // ── SPEED ──────────────────────────────────────────────────────────────────
  { id: "set_speed_ramp", category: "clip", label: "Speed ramp", description: "Create a speed ramp (slow-mo / speed-up sections) via keyframed timeRemap; steps or smooth mode.", engineApi: "setKeyframeTrack(timeRemap)", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },

  // ── TEXT/CAPTION ANIMATION ─────────────────────────────────────────────────
  { id: "apply_text_animation", category: "text", label: "Apply text animation", description: "Apply the gallery word animation system to a text/caption clip (slide/pop/zoom/typewriter/spin/flip/rotation).", engineApi: "updateDetails({animations,...})", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "set_text_animation_tuning", category: "text", label: "Tune text animation", description: "Tune impactIntensity, motionVariability, animatedWordIndices.", engineApi: "updateDetails", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "clear_text_animation", category: "text", label: "Clear text animation", description: "Remove a text/caption clip's animation.", engineApi: "updateDetails({animations:null})", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "list_text_animations", category: "text", label: "List text animations", description: "List the animation gallery catalog.", engineApi: "ANIMATIONS registry", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: false, undo: false, status: "implemented" },

  // ── AGENT META ─────────────────────────────────────────────────────────────
  { id: "undo_agent_task", category: "project", label: "Undo agent task", description: "Revert the agent's last completed request as ONE logical operation.", engineApi: "agent-task transaction history", resolver: "none", destructive: true, approval: true, slash: "undo-agent", nl: false, verify: true, undo: false, status: "implemented" },
  { id: "redo_agent_task", category: "project", label: "Redo agent task", description: "Re-apply the last un-done agent task.", engineApi: "agent-task transaction history", resolver: "none", destructive: false, approval: true, slash: "redo-agent", nl: false, verify: true, undo: false, status: "implemented" },
  { id: "get_agent_usage", category: "read", label: "Agent usage", description: "Report session agent usage (runs, steps, tokens).", engineApi: "usage ledger", resolver: "none", destructive: false, approval: false, slash: "usage", nl: false, verify: false, undo: false, status: "implemented" },
  { id: "get_context", category: "read", label: "Inspect agent context", description: "Show the agent's live project digest and its token cost.", engineApi: "context digest", resolver: "none", destructive: false, approval: false, slash: "context", nl: false, verify: false, undo: false, status: "implemented" },

  // ── COLOR GRADING (Lumetri) ─────────────────────────────────────────────────
  { id: "apply_color_grading", category: "grading", label: "Apply grading", description: "Apply Lumetri color grading to a clip.", engineApi: "applyEffect('lumetri-color')", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "update_color_grading", category: "grading", label: "Update grading", description: "Change one grading parameter via dotted path (e.g. basicCorrection.exposure).", engineApi: "updateEffectParams", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "reset_color_grading", category: "grading", label: "Reset grading", description: "Reset the clip's grade to neutral.", engineApi: "resetLumetriEffect", resolver: "clip", destructive: true, approval: true, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "toggle_color_grading", category: "grading", label: "Bypass grading", description: "Bypass/re-enable the grade without deleting.", engineApi: "toggleEffect", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "remove_color_grading", category: "grading", label: "Remove grading", description: "Delete the grade from the clip.", engineApi: "removeEffect", resolver: "clip", destructive: true, approval: true, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "get_color_grading", category: "grading", label: "Read grading", description: "Read the clip's current grading parameters.", engineApi: "selectors", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: false, undo: false, status: "implemented" },
  { id: "set_rgb_curve", category: "grading", label: "Set RGB curve", description: "Set an RGB curve channel (master/red/green/blue) from control points.", engineApi: "updateEffectParams (curves.rgbCurves)", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "set_hue_sat_curve", category: "grading", label: "Set hue/sat curve", description: "Set a hue-vs-sat/hue/luma curve from control points.", engineApi: "updateEffectParams (curves.hueSatCurves)", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "set_hsl_secondary", category: "grading", label: "HSL secondary", description: "Isolate a color range (hue/sat/luma) and apply a targeted correction.", engineApi: "updateEffectParams (hslSecondary)", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "set_vignette", category: "grading", label: "Vignette", description: "Apply a vignette (amount/midpoint/roundness/feather/invert).", engineApi: "updateEffectParams (vignette)", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "reset_color_grading_module", category: "grading", label: "Reset grading module", description: "Reset ONE Lumetri module to neutral, keeping the rest of the grade.", engineApi: "resetLumetriModuleCommand", resolver: "clip", destructive: true, approval: true, slash: null, nl: true, verify: true, undo: true, status: "implemented" },

  // ── VISUAL VERIFICATION (vision-conditional; never mandatory) ───────────────
  { id: "inspect_frame", category: "read", label: "Inspect frame", description: "Capture the rendered preview at a time and show it to a vision-capable model.", engineApi: "frame capture (native delivered frame)", resolver: "none", destructive: false, approval: true, slash: "inspect", nl: true, verify: false, undo: false, status: "implemented", note: "Requires a vision-capable model; degrades with an explicit message otherwise." },
  { id: "get_vision_status", category: "read", label: "Vision status", description: "Report whether the current model supports vision and any pending frames.", engineApi: "model-capabilities registry", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: false, undo: false, status: "implemented" },

  // ── SKILLS / MODES ──────────────────────────────────────────────────────────
  { id: "create_skill", category: "help", label: "Create skill", description: "Save a reusable instruction pack (personal editing style) from the conversation.", engineApi: "skills-store", resolver: "none", destructive: false, approval: true, slash: "skill", nl: true, verify: true, undo: false, status: "implemented" },
  { id: "list_skills", category: "help", label: "List skills", description: "List skills + modes and which are active.", engineApi: "skills-store", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: false, undo: false, status: "implemented" },
  { id: "activate_skill", category: "help", label: "Activate skill/mode", description: "Activate/deactivate a skill or switch the working mode.", engineApi: "skills-store", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: false, status: "implemented" },

  // ── SEQUENCE SETTINGS ───────────────────────────────────────────────────────
  { id: "set_canvas_size", category: "sequence", label: "Canvas size", description: "Change sequence resolution.", engineApi: "setCanvas", resolver: "none", destructive: false, approval: true, slash: null, nl: true, verify: true, undo: false, status: "implemented" },
  { id: "set_fps", category: "sequence", label: "Frame rate", description: "Change sequence fps.", engineApi: "setFps", resolver: "none", destructive: false, approval: true, slash: null, nl: true, verify: true, undo: false, status: "implemented" },
  { id: "set_background", category: "sequence", label: "Background", description: "Set canvas background color/image.", engineApi: "setBackground", resolver: "none", destructive: false, approval: true, slash: null, nl: true, verify: true, undo: false, status: "implemented" },
  { id: "set_timeline_playback_rate", category: "sequence", label: "Preview speed", description: "Change preview playback speed.", engineApi: "setTimelinePlaybackRate", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: false, status: "implemented" },

  // ── MOTION GRAPHICS ─────────────────────────────────────────────────────────
  { id: "list_motion_presets", category: "motion", label: "List motion presets", description: "List available motion graphics presets.", engineApi: "motionGraphicPresets registry", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: false, undo: false, status: "implemented" },
  { id: "add_motion_preset", category: "motion", label: "Insert motion preset", description: "Insert a motion graphics preset clip onto a video track.", engineApi: "addClip(type:'motion-graphic')", resolver: "none", destructive: false, approval: true, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "update_motion_preset_params", category: "motion", label: "Edit motion preset", description: "Change a preset clip's custom parameters.", engineApi: "updateDetails({customProps})", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },

  // ── RENDER MANAGEMENT ───────────────────────────────────────────────────────
  { id: "mark_clip_rendered", category: "render", label: "Pre-render clip", description: "Wire a clip to the segment cache (V2) for smooth playback.", engineApi: "applySegmentCache", resolver: "clip", destructive: false, approval: true, slash: null, nl: true, verify: true, undo: false, status: "implemented" },
  { id: "invalidate_clip_render", category: "render", label: "Invalidate cache", description: "Drop a clip's render cache so it renders live again.", engineApi: "invalidateSegmentCache", resolver: "clip", destructive: false, approval: true, slash: null, nl: true, verify: true, undo: false, status: "implemented" },

  // ── MEDIA PANEL ─────────────────────────────────────────────────────────────
  { id: "import_media", category: "media", label: "Import media", description: "Open the file picker and import assets.", engineApi: "addUpload / addMediaAsset", resolver: "none", destructive: false, approval: true, slash: "import", nl: false, verify: true, undo: false, status: "implemented" },
  { id: "remove_media", category: "media", label: "Remove media", description: "Delete a media asset.", engineApi: "removeUpload", resolver: "upload", destructive: true, approval: true, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "create_folder", category: "media", label: "Create folder", description: "Create a media folder.", engineApi: "addFolder", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: true, undo: true, status: "implemented" },
  { id: "rename_folder", category: "media", label: "Rename folder", description: "Rename a media folder.", engineApi: "renameFolder", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: true, undo: true, status: "implemented" },
  { id: "move_media_to_folder", category: "media", label: "Move media", description: "Move assets into a folder (bulk-capable).", engineApi: "moveFileToFolder", resolver: "upload", destructive: false, approval: true, slash: "organize", nl: true, verify: true, undo: true, status: "implemented" },
  { id: "delete_folder", category: "media", label: "Delete folder", description: "Delete a media folder.", engineApi: "removeFolder", resolver: "none", destructive: true, approval: true, slash: null, nl: false, verify: true, undo: true, status: "implemented" },
  { id: "rename_asset", category: "media", label: "Rename asset", description: "Rename a media asset.", engineApi: "updateUpload", resolver: "upload", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: true, status: "implemented" },

  // ── SELECTION ───────────────────────────────────────────────────────────────
  { id: "select_clip", category: "selection", label: "Select", description: "Select a clip (or clear with no id).", engineApi: "selectClip / setSelection", resolver: "clip", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: false, status: "implemented" },
  { id: "select_all", category: "selection", label: "Select all", description: "Select every clip on the timeline.", engineApi: "setSelection(allClipIds)", resolver: "none", destructive: false, approval: false, slash: "select-all", nl: false, verify: true, undo: false, status: "implemented" },
  { id: "select_track", category: "selection", label: "Select track", description: "Select all clips on a track.", engineApi: "setSelection(track.clipIds)", resolver: "track", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: false, status: "implemented" },

  // ── PROJECT ─────────────────────────────────────────────────────────────────
  { id: "export_video", category: "project", label: "Export", description: "Render the project to an MP4.", engineApi: "startExport (export-bridge)", resolver: "none", destructive: false, approval: true, slash: "export", nl: false, verify: true, undo: false, status: "implemented" },
  { id: "export_connector_package", category: "project", label: "NLE interchange export", description: "Open the Premiere/Resolve connector export flow.", engineApi: "ConnectorExportModal (navbar event)", resolver: "none", destructive: false, approval: true, slash: null, nl: true, verify: false, undo: false, status: "implemented" },
  { id: "set_export_quality", category: "project", label: "Export via native runtime", description: "Start the MP4 export via the native Rust runtime.", engineApi: "startExport({backend})", resolver: "none", destructive: false, approval: true, slash: null, nl: false, verify: true, undo: false, status: "implemented" },
  { id: "save_project", category: "project", label: "Save", description: "Save project (auto-save to localStorage).", engineApi: "localStorage autosave", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: false, undo: false, status: "ui-only", note: "Auto-saves. Excluded from agent to avoid surprising writes." },
  { id: "new_project", category: "project", label: "New project", description: "Start a new project.", engineApi: "—", resolver: "none", destructive: true, approval: false, slash: null, nl: false, verify: false, undo: false, status: "ui-only", note: "Disabled in UI menu. Excluded (destructive + no confirmation flow)." },
  { id: "open_project", category: "project", label: "Open project", description: "Open a saved project.", engineApi: "—", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: false, undo: false, status: "ui-only", note: "Disabled in UI menu. Excluded." },

  // ── TEACHING / HELP ─────────────────────────────────────────────────────────
  { id: "explain_editor", category: "help", label: "Explain editor", description: "Teach a beginner what a concept is, how to use it, and where it lives in the UI.", engineApi: "help-knowledge index", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: false, undo: false, status: "implemented" },

  { id: "browser_open", category: "research", label: "Open browser", description: "Open the visible real browser session.", engineApi: "octavius_browser_open", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: false, status: "implemented" },
  { id: "browser_close", category: "research", label: "Close browser", description: "Close the browser session without closing the editor.", engineApi: "octavius_browser_close", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: false, status: "implemented" },
  { id: "browser_navigate", category: "research", label: "Navigate browser", description: "Navigate the visible browser to public HTTPS.", engineApi: "octavius_browser_command", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: false, status: "implemented" },
  { id: "browser_back", category: "research", label: "Browser back", description: "Go back in the visible browser.", engineApi: "octavius_browser_command", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: false, status: "implemented" },
  { id: "browser_forward", category: "research", label: "Browser forward", description: "Go forward in the visible browser.", engineApi: "octavius_browser_command", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: false, status: "implemented" },
  { id: "browser_reload", category: "research", label: "Reload browser", description: "Reload the current browser page.", engineApi: "octavius_browser_command", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: false, status: "implemented" },
  { id: "browser_observe", category: "research", label: "Observe browser", description: "Read compact current page state and semantic elements.", engineApi: "octavius_browser_command", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: false, undo: false, status: "implemented" },
  { id: "browser_click", category: "research", label: "Click browser element", description: "Click a current semantic element reference.", engineApi: "octavius_browser_command", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: false, status: "implemented" },
  { id: "browser_type", category: "research", label: "Type in browser", description: "Type into a current text field reference.", engineApi: "octavius_browser_command", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: false, status: "implemented" },
  { id: "browser_press", category: "research", label: "Press browser key", description: "Send an allowlisted key to the visible browser.", engineApi: "octavius_browser_command", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: false, status: "implemented" },
  { id: "browser_scroll", category: "research", label: "Scroll browser", description: "Scroll the visible page.", engineApi: "octavius_browser_command", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: false, status: "implemented" },
  { id: "browser_take_control", category: "research", label: "Take browser control", description: "Pause agent input for user interaction.", engineApi: "octavius_browser_command", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: false, status: "implemented" },
  { id: "browser_resume", category: "research", label: "Resume browser control", description: "Resume after a fresh observation.", engineApi: "octavius_browser_command", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: false, status: "implemented" },
  { id: "browser_wait", category: "research", label: "Wait for browser", description: "Wait briefly for a bounded page transition.", engineApi: "browser runtime", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: false, undo: false, status: "implemented" },
  { id: "browser_switch_tab", category: "research", label: "Switch browser tab", description: "Switch to a tab in the same session.", engineApi: "octavius_browser_command", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: false, status: "implemented" },
  { id: "browser_close_tab", category: "research", label: "Close browser tab", description: "Close a tab in the same session.", engineApi: "octavius_browser_command", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: false, status: "implemented" },
  { id: "browser_pause", category: "research", label: "Pause browser", description: "Pause browser actions while preserving the session.", engineApi: "octavius_browser_command", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: false, status: "implemented" },
  { id: "browser_stop", category: "research", label: "Stop browser action", description: "Cancel the current browser action without closing it.", engineApi: "octavius_browser_stop", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: false, status: "implemented" },
  { id: "browser_new_tab", category: "research", label: "New browser tab", description: "Create a tab in the same browser session.", engineApi: "octavius_browser_command", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: false, status: "implemented" },
  { id: "browser_authorize_action", category: "research", label: "Authorize browser action", description: "Create a one-time native capability token.", engineApi: "octavius_browser_authorize", resolver: "none", destructive: false, approval: true, slash: null, nl: true, verify: true, undo: false, status: "implemented" },
  { id: "browser_download", category: "research", label: "Download browser file", description: "Request a real download into controlled staging.", engineApi: "octavius_browser_command", resolver: "none", destructive: false, approval: true, slash: null, nl: true, verify: true, undo: false, status: "implemented" },
  { id: "browser_import", category: "research", label: "Import browser download", description: "Import a staged download into Media.", engineApi: "octavius_browser_import_download", resolver: "none", destructive: false, approval: true, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "browser_add_to_timeline", category: "research", label: "Add browser download to timeline", description: "Import and place a staged download through native drop semantics.", engineApi: "octavius_browser_add_to_timeline", resolver: "none", destructive: false, approval: true, slash: null, nl: true, verify: true, undo: true, status: "implemented" },
  { id: "browser_runtime_version", category: "research", label: "Browser runtime version", description: "Report the installed WebView2 Runtime version without creating anything; the discriminator for a dead browser.", engineApi: "octavius_browser_host_runtime_version", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: false, undo: false, status: "implemented" },
  { id: "browser_research_start", category: "research", label: "Start browser research", description: "Deterministic research opening: research tab, engine home, visible search, results + ledger. First call of any browser-first research run.", engineApi: "octavius_browser_research_start", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: false, status: "implemented" },
  { id: "browser_research_expand", category: "research", label: "Expand browser research", description: "Open the next discovered lead in a persistent tab until 10 distinct domains are inspected.", engineApi: "octavius_browser_research_expand", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: false, status: "implemented" },
  { id: "browser_research_status", category: "research", label: "Research progress", description: "Re-read a research task's measured coverage and candidates.", engineApi: "octavius_browser_research_status", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: false, undo: false, status: "implemented" },
  { id: "browser_research_takeover", category: "research", label: "Research takeover", description: "Hand an auth wall to the human keeping the tab, session and research task.", engineApi: "octavius_browser_research_takeover", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: true, undo: false, status: "implemented" },
  { id: "research_extract", category: "research", label: "Extract structured web data", description: "Progressive L3 structured extraction from an explicit URL. Local and free: owned Chromium reads the page, a dependency-free DOM parse shapes it to the requested fields. No model call, no network request, no API key. 5 calls/run.", engineApi: "octavius_research_extract", resolver: "none", destructive: false, approval: false, slash: "extract", nl: true, verify: true, undo: false, status: "implemented" },
  { id: "web_search", category: "research", label: "Web search", description: "Browser-grounded web search via owned Chromium (DDG primary + Bing fallback, no API key); returns compact SearchCards to a dedicated panel.", engineApi: "octavius_web_search", resolver: "none", destructive: false, approval: false, slash: "search", nl: true, verify: true, undo: false, status: "implemented" },

  // ── MEDIA SEARCH (Pexels-first, session BYOK, visual workspace) ──────────────
  { id: "search_media", category: "research", label: "Media search", description: "Search stock media (Pexels) from natural language; streams to a visual browser with skeletons → thumbnails → previews.", engineApi: "octavius_media_search (native) · /api/media-search (web dev only)", resolver: "none", destructive: false, approval: false, slash: "footage", nl: true, verify: false, undo: false, status: "implemented" },
  { id: "get_media_details", category: "research", label: "Media details", description: "Get normalized details for a media search result by ref.", engineApi: "media-search-store", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: false, undo: false, status: "implemented" },
  { id: "preview_media", category: "research", label: "Preview media", description: "Check preview capability and return preview URL status for a media result.", engineApi: "media-search-store + HEAD probe", resolver: "none", destructive: false, approval: false, slash: null, nl: true, verify: false, undo: false, status: "implemented" },
  { id: "download_and_import", category: "research", label: "Download & import media", description: "Download a media search result by ref and import into the project (native save when available, OPFS + reference). Approval required.", engineApi: "/api/research/download + handleFileUpload (+ File System Access)", resolver: "none", destructive: false, approval: true, slash: null, nl: true, verify: true, undo: false, status: "implemented" },



  // ── BROWSER (34 tools, C28–C33) ── Agent X drives a real, owned Chromium: one
  // session shared with the human, structural perception only (AX + DOM + geometry),
  // no screenshots and no second browser. `browser_upload` reads the local
  // filesystem, so it alone carries `approval: true`.

  // ── BROWSER, added in C28–C33 ── These 11 join the 23 above to make the
  // 34-tool surface. All act through `octavius_browser_act` on a ref the
  // agent got from `browser_perceive`; `browser_upload` is the only one with
  // `approval: true`, because it is the only one that reads the filesystem.
	{ id: "browser_perceive", category: "research", label: "Perceive page", description: "Read the page as a structured model (AX + DOM + geometry). The only source of element refs; no screenshots, ever.", engineApi: "octavius_browser_act", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: false, undo: false, status: "implemented" },
	{ id: "browser_double_click", category: "research", label: "Double-click browser element", description: "Double-click a current semantic element reference.", engineApi: "octavius_browser_act", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: true, undo: false, status: "implemented" },
	{ id: "browser_hover", category: "research", label: "Hover browser element", description: "Move the pointer over an element without clicking it.", engineApi: "octavius_browser_act", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: false, undo: false, status: "implemented" },
	{ id: "browser_select", category: "research", label: "Select dropdown option", description: "Choose an option in a dropdown by ref.", engineApi: "octavius_browser_act", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: true, undo: false, status: "implemented" },
	{ id: "browser_check", category: "research", label: "Tick browser checkbox", description: "Tick or untick a checkbox or switch by ref. The runtime verifies the control actually flipped.", engineApi: "octavius_browser_act", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: true, undo: false, status: "implemented" },
	{ id: "browser_radio", category: "research", label: "Select browser radio", description: "Select a radio button by ref. Exactly one radio in the group must end up selected.", engineApi: "octavius_browser_act", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: true, undo: false, status: "implemented" },
	{ id: "browser_set_slider", category: "research", label: "Set browser slider", description: "Move a slider to a value by ref; the value is snapped to its step.", engineApi: "octavius_browser_act", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: true, undo: false, status: "implemented" },
	{ id: "browser_set_date", category: "research", label: "Set browser date field", description: "Set a date field by ref and read it back to confirm.", engineApi: "octavius_browser_act", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: true, undo: false, status: "implemented" },
	{ id: "browser_drag", category: "research", label: "Drag browser element", description: "Drag one element onto another by ref, verified at the drop point.", engineApi: "octavius_browser_act", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: true, undo: false, status: "implemented" },
	{ id: "browser_upload", category: "research", label: "Upload file", description: "Attach a local file to a file input by ref. Reads the local filesystem, so it is the one browser tool that needs approval.", engineApi: "octavius_browser_act", resolver: "none", destructive: false, approval: true, slash: null, nl: false, verify: true, undo: false, status: "implemented" },
	{ id: "browser_keyboard", category: "research", label: "Send browser keystroke", description: "Send a key chord to the focused element without a ref.", engineApi: "octavius_browser_act", resolver: "none", destructive: false, approval: false, slash: null, nl: false, verify: false, undo: false, status: "implemented" },
];

// ── Derived helpers (single source of truth) ──────────────────────────────────

export const CAPABILITY_BY_ID: Record<string, Capability> = Object.fromEntries(
  CAPABILITIES.map((c) => [c.id, c]),
);

/** Tools that require explicit user approval before executing. */
export const APPROVAL_CAPABILITY_IDS: string[] = CAPABILITIES.filter((c) => c.approval).map((c) => c.id);

/** Slash aliases actually wired (non-null). */
export const SLASH_CAPABILITIES: Capability[] = CAPABILITIES.filter((c) => c.slash);

export function getCapability(id: string): Capability | undefined {
  return CAPABILITY_BY_ID[id];
}

export function capabilitiesByCategory(category: CapabilityCategory): Capability[] {
  return CAPABILITIES.filter((c) => c.category === category);
}

export function missingCapabilities(): Capability[] {
  return CAPABILITIES.filter((c) => c.status === "missing");
}

export function brokenCapabilities(): Capability[] {
  return CAPABILITIES.filter((c) => c.status === "bug" || c.status === "partial");
}
