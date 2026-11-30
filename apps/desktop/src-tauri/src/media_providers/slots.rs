use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use octavius_core::model::Project;
use super::*;

/// Every distinct `details.src` in the project that a frame provider is needed
/// for. Deduplicated because one source may back many clips.
pub(crate) fn required_sources(project: &Project) -> HashSet<String> {
    project
        .clips
        .values()
        .filter(|clip| needs_frame_provider(&clip.clip_type))
        .filter_map(|clip| clip.details.get("src").and_then(|v| v.as_str()))
        .filter(|src| !src.trim().is_empty())
        .map(|src| src.to_string())
        .collect()
}

/// One source's worth of decoder-cursor allocation: the clips that may share a
/// single cursor, and the opaque id of that cursor.
pub(crate) struct ProviderSlot {
    /// The canonical source the clips reference (asset identity).
    pub(crate) src: String,
    /// Opaque cursor id. Deterministic per `(src, slot index)` and never a
    /// filesystem path — the cursor is opened from `src`, never from this.
    pub(crate) token: String,
    /// The `provider_key` of every clip this cursor answers for.
    pub(crate) keys: Vec<String>,
    /// The ids of the clips in this slot. The project-scoped resolution is
    /// per CLIP (each clip names its own asset), so the slot needs to know
    /// whose media it is about to open.
    pub(crate) clip_ids: Vec<String>,
    /// The first cursor for a source also answers the plain-`src` key, so
    /// lookups that predate the key migration keep resolving.
    pub(crate) primary: bool,
}

/// The clips that need a decoder cursor, expressed as NEUTRAL candidates.
///
/// The CONFLICT RULE itself lives in [`ner_evaluation::cursor_slots`] — one
/// implementation, shared with the export runtime, so the two cannot drift.
/// This function only adapts the shell's project model to it.
fn cursor_candidates(project: &Project) -> Vec<ner_evaluation::cursor_slots::CursorCandidate> {
    project
        .clips
        .values()
        .filter(|clip| needs_frame_provider(&clip.clip_type))
        .filter_map(|clip| {
            let src = clip.details.get("src").and_then(|v| v.as_str())?.trim();
            if src.is_empty() {
                return None;
            }
            Some(ner_evaluation::cursor_slots::CursorCandidate::new(
                src,
                clip.id.clone(),
                clip.display.from,
                clip.display.to,
            ))
        })
        .collect()
}

/// The clip pairs joined by a transition.
///
/// A transition keeps both clips live across the overlap window even when
/// their display ranges only touch, so the two must never share a cursor.
fn transition_pairs(project: &Project) -> Vec<(String, String)> {
    project
        .transitions
        .values()
        .filter_map(|t| {
            t.incoming_clip_id
                .as_deref()
                .map(|incoming| (t.outgoing_clip_id.clone(), incoming.to_string()))
        })
        .collect()
}

/// Decide how many physical decoder cursors each source needs.
///
/// Identity (`provider_key`, one per clip) is separate from allocation: two
/// clips that share a source may share one cursor *unless* they can be live at
/// the same instant and request different positions, or a transition joins
/// them.
///
/// The rule is [`ner_evaluation::cursor_slots::allocate_cursor_slots`] —
/// SHARED with the export runtime, so the desktop preview and the export
/// cannot disagree about which clips may share a cursor. That matters
/// because a disagreement is not a performance difference: it is one preview
/// serving a cursor-shared frame that the export renders correctly.
///
/// Conflict groups are coloured greedily in a deterministic order (`display.from`
/// then `id`), so an unchanged project always yields the same slots and cursors
/// are reused rather than reopened.
pub(crate) fn allocate_provider_slots(project: &Project) -> Vec<ProviderSlot> {
    ner_evaluation::cursor_slots::allocate_cursor_slots(
        &cursor_candidates(project),
        &transition_pairs(project),
    )
    .into_iter()
    .map(|slot| ProviderSlot {
        src: slot.src,
        token: slot.token,
        keys: slot.keys,
        clip_ids: slot.clip_ids,
        primary: slot.primary,
    })
    .collect()
}

/// Public version of `required_sources` for callers that want to compute the
/// snapshot identity without paying the open cost. Used by
/// [`crate::preview_pipeline::build_snapshot`] to derive a render-relevant
/// diff key.
pub fn required_sources_pub(project: &Project) -> Vec<String> {
    let set = required_sources(project);
    let mut v: Vec<String> = set.into_iter().collect();
    v.sort();
    v
}

/// The ONLY video decoder for the program-monitor `FrameProvider` path.
///
/// There is deliberately no FFmpeg fallback and no environment toggle: a
/// GStreamer init/plugin/decode failure must surface as a typed
/// `AssetResolutionError::GStreamerUnavailable` and a `preview_diag` record,
/// never as silently decoded FFmpeg pixels. FFmpeg is still used elsewhere
/// (export, audio, metadata probing, image fallback) — it is simply not a
/// video decoder in this path.
fn open_gstreamer_video(path: &Path, timeout: Duration) -> Result<Provider, String> {
    ner_decoder::GStreamerVideoProvider::open_blocking_with_timeout(path, timeout)
        .map(|provider| Arc::new(provider) as Provider)
        .map_err(|error| format!("{error:#}"))
}

/// Production entry point. FFmpeg is not a video fallback: the injected probe
/// exists only so a test can prove it is never called.
pub(crate) fn open_provider_with_timeout(
    path: &Path,
    timeout: Duration,
    clip_id: &str,
    decode_config: ner_decoder::PreviewDecodeConfig,
) -> Result<Provider, AssetResolutionError> {
    open_provider_with_timeout_with_openers(
        path,
        timeout,
        clip_id,
        decode_config,
        open_gstreamer_video,
        |_, _| {
            unreachable!("FFmpeg is not a video decoder in the preview path")
        },
    )
}

/// Injectable core for the GStreamer-exclusive seam.
///
/// `ffmpeg_probe` is deliberately never called. A test supplies a closure that
/// counts calls; production supplies a closure that panics. That makes any
/// future reintroduction of an FFmpeg video fallback fail loudly and gives a
/// regression test a direct proof of the invariant.
#[allow(clippy::too_many_arguments)]
pub(crate) fn open_provider_with_timeout_with_openers<G, F>(
    path: &Path,
    timeout: Duration,
    clip_id: &str,
    decode_config: ner_decoder::PreviewDecodeConfig,
    open_gstreamer: G,
    _ffmpeg_probe: F,
) -> Result<Provider, AssetResolutionError>
where
    G: FnOnce(&Path, Duration) -> Result<Provider, String>,
    F: FnOnce(&Path, Duration) -> Result<Provider, String>,
{
    let (class, detected_by) = ner_decoder::class_for_path_or_content(path);
    let detection_note = match detected_by {
        ner_decoder::DetectionSource::Extension => " (detected from file name)",
        ner_decoder::DetectionSource::Magic => " (detected from file content)",
        ner_decoder::DetectionSource::Fallback => " (format assumed from media default)",
    };
    let name = redacted_name(path);

    let opened: Result<Provider, String> = match class {
        // Still pictures use the in-process image crate (with its own image
        // format fallback). This is not video decoding.
        ner_decoder::MediaClass::Image => ner_decoder::ImageProvider::open(path)
            .map(|provider| Arc::new(provider) as Provider)
            .map_err(|error| format!("{error:#}")),
        // Every video-capable class goes to GStreamer only. A failure is a
        // typed decoder error, recorded in preview diagnostics, never a
        // fallback to FFmpeg.
        _ => match open_gstreamer(path, timeout) {
            Ok(provider) => Ok(provider),
            Err(error) => {
                let reason = scrub_path(
                    &format!(
                        "cannot open {name} as {}{detection_note}: {error}",
                        class.as_str()
                    ),
                    path,
                );
                crate::preview_diag::diag().record_gstreamer_failure(
                    "open",
                    clip_id,
                    &name,
                    reason.clone(),
                );
                return Err(AssetResolutionError::GStreamerUnavailable {
                    clip_id: clip_id.to_string(),
                    path: name,
                    reason,
                });
            }
        },
    };

    opened
        .map(|provider| {
            provider.set_decode_config(decode_config);
            provider
        })
        .map_err(|error| AssetResolutionError::MediaOpenFailed {
            clip_id: clip_id.to_string(),
            path: name,
            reason: scrub_path(&error, path),
        })
}

/// Replace every occurrence of a path in a message with the path's file NAME.
///
/// A decoder error quotes the file it failed on, and that file lives under the
/// user's directory tree. The NAME is enough to identify it.
fn scrub_path(message: &str, path: &Path) -> String {
    let full = path.to_string_lossy().to_string();
    if full.is_empty() {
        return message.to_string();
    }
    message.replace(full.as_str(), &redacted_name(path))
}

