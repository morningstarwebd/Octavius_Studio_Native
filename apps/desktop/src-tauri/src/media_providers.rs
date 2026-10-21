//! Native preview media providers — the missing half of `render_monitor`.
//!
//! THE DEFECT THIS FIXES
//! ---------------------
//! `octavius_playback::scene::render_monitor` renders with an **empty**
//! provider map:
//!
//! ```text
//! let providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
//! render_monitor_with_providers(project, time_ms, w, h, &providers)
//! ```
//!
//! `ner_renderer` looks a media clip's pixels up in that map — by the clip's
//! OWN `provider_key` first, and by the bare `src` only as a fallback — and
//! **skips the clip when neither key is present** — by design, so a missing
//! decoder never turns into invented pixels. The consequence was that every
//! media clip rasterized transparent, so turning Native Preview on produced a
//! black program monitor for *any* clip, native-imported or not. The renderer
//! was never broken; it was never given anything to render.
//!
//! WHAT THIS OWNS
//! --------------
//! One cache: opaque provider key -> live `FrameProvider`. The key is derived
//! per clip (`ner_evaluation::provider_key_for`), so two clips that share one
//! source can hold independent decoder cursors — see [`allocate_provider_slots`].
//! It
//!
//! * collects the sources the current project actually needs,
//! * resolves each through `octavius_media::resolve_media_source` (the single
//!   interpretation of `details.src` — see that module) **and** through the
//!   PROJECT-SCOPED asset resolution below (a clip's media must belong to the
//!   project being edited),
//! * opens the provider **outside any store lock** (Lock 4: opening a provider
//!   spawns ffmpeg, which must never happen while the project is locked),
//! * remembers failures so a broken file is attempted once, not once per frame,
//! * evicts providers for sources the project no longer references, so the
//!   cache tracks the live project instead of growing forever.
//!
//! A source that cannot be resolved is reported and then skipped. That is the
//! documented degraded path (Lock 7): the clip renders transparent and the
//! failure is logged with the reason, never silently substituted.
//!
//! PROJECT SCOPE
//! -------------
//! Resolving a clip's media by PATH STRING alone is not enough: a clip whose
//! stored `nativePath` points into ANOTHER project's assets directory was
//! happily opened, which is how a waveform came to show another project's
//! audio (or to go silent while the mixer played a different file). Every
//! source is therefore resolved *inside the active project* first — through
//! the clip's asset identity when it has one, and otherwise through a path
//! that must be contained in the project's own assets directory. A source
//! that belongs to another project is REFUSED with a typed error, never
//! substituted.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use octavius_core::model::{Clip, ClipType, MediaAsset, Project};
use parking_lot::Mutex;

/// A live decoder for one media source.
type Provider = Arc<dyn ner_decoder::FrameProvider>;

/// Backstop budget for the legacy unbounded [`MediaProviderCache::snapshot`]
/// shape (scrub path). Generous on purpose: per-source ffmpeg timeouts bound
/// each open, this only caps pathological many-source projects.
const SNAPSHOT_FALLBACK_BUDGET: Duration = Duration::from_secs(60);

/// Outcome of a deadline-bounded provider snapshot.
///
/// `providers` is the map the renderer consumes. `timed_out_sources` names
/// sources never attempted because the deadline expired first — the caller
/// must surface them (log + skipped-media reporting) since they are absent
/// from both the provider map and the failure map by design.
pub struct MediaSnapshot {
    providers: HashMap<String, Provider>,
    timed_out: Vec<String>,
}

impl MediaSnapshot {
    pub(crate) fn providers(self) -> HashMap<String, Provider> {
        self.providers
    }

    pub(crate) fn timed_out_sources(&self) -> &[String] {
        &self.timed_out
    }
}

/// Which `ClipType`s can actually *consume* a frame provider.
///
/// This mirrors `ner_evaluation::clip_eval` exactly, which builds a `MediaRef`
/// (and therefore reads `details.src`) **only** for `Video` and `Image`:
///
/// ```text
/// let media = if clip.clip_type == SnapshotClipType::Video
///     || clip.clip_type == SnapshotClipType::Image { ... }
/// ```
///
/// It is deliberately NOT a superset. `Shape` and `ColorMatte` are rasterized
/// procedurally (`render_shape` / `colormatte_color`) and never look a provider
/// up, so asking for one would spawn ffmpeg for a clip that cannot use the
/// result — and, worse, would log a scary "source unavailable" failure and
/// cache it, for a clip that was never broken. Audio is likewise absent: the
/// audio path owns its own decoding via `ner_audio`.
fn needs_frame_provider(clip_type: &ClipType) -> bool {
    matches!(clip_type, ClipType::Video | ClipType::Image)
}

/// Cache of live frame providers, keyed by the clip's `details.src`.
pub struct MediaProviderCache {
    /// Base for relative `src` references. Absolute sources ignore it.
    /// Interior-mutable so the shell can repoint it at the active project's
    /// asset directory without rebuilding the provider cache.
    assets_dir: Mutex<PathBuf>,
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    /// Physical decoder cursors, keyed by an opaque slot token — never a file
    /// path. One cursor may back several `provider_key`s (see `routes`).
    cursors: HashMap<String, Provider>,
    /// `provider_key` (and, per source, the plain-`src` compatibility alias) ->
    /// the slot token naming the cursor that answers it.
    routes: HashMap<String, String>,
    /// Sources that failed to open, with the reason. Retrying these every frame
    /// would spawn ffmpeg ~30 times a second for a file that is simply broken.
    /// Keyed by `src` because a broken file breaks every clip that references it.
    failed: HashMap<String, String>,
    /// The relative-src base each base-dependent cursor was opened against
    /// ([`octavius_media::src_resolved_against_assets_dir`]). A cursor for
    /// `assetsB: clip.mp4` opened while project A owned the active assets dir
    /// would otherwise survive a project switch and keep serving project A's
    /// pixels for project B's clip — the relative-src aliasing defect. Absent
    /// for base-independent sources: their file does not depend on the base.
    token_base: HashMap<String, PathBuf>,
    /// The base each base-dependent failure was recorded against, by `src`.
    /// A failure under project A's base does not condemn the same-named file
    /// under project B's base.
    failure_base: HashMap<String, PathBuf>,
}

impl MediaProviderCache {
    pub fn new(assets_dir: PathBuf) -> Self {
        Self {
            assets_dir: Mutex::new(assets_dir),
            inner: Mutex::new(Inner::default()),
        }
    }

    /// Repoint the relative-`src` base at the active project's asset
    /// directory. Absolute and URL sources are keyed by `src` verbatim and
    /// are unaffected; base-dependent sources ([`octavius_media::src_resolved_against_assets_dir`])
    /// are rebuilt by the NEXT snapshot, because a relative `src` now names a
    /// different file under a different project — reusing the old cursor
    /// would serve the previous project's pixels for this project's clip.
    pub fn set_assets_dir(&self, assets_dir: PathBuf) {
        *self.assets_dir.lock() = assets_dir;
    }

    /// The current relative-`src` base (diagnostics/tests).
    pub fn assets_dir(&self) -> PathBuf {
        self.assets_dir.lock().clone()
    }

    /// Resolve every source the project needs and return the provider map to
    /// hand to `render_monitor_with_providers`.
    ///
    /// MUST be called with the store lock **released** (Lock 4): the first call
    /// for a new source spawns ffmpeg. The caller passes an already-cloned
    /// project for the same reason.
    ///
    /// Backstopped by [`SNAPSHOT_FALLBACK_BUDGET`]: no caller of the
    /// unbounded shape can wait indefinitely. Prefer
    /// [`MediaProviderCache::snapshot_with_deadline`] with the caller's own
    /// deadline wherever one exists (the streaming snapshot path always has
    /// one).
    pub fn snapshot(&self, project: &Project) -> HashMap<String, Provider> {
        self.snapshot_with_deadline(project, Instant::now() + SNAPSHOT_FALLBACK_BUDGET)
            .providers
    }

    /// Deadline-bounded provider snapshot.
    ///
    /// Before each source the remaining budget is checked; a source reached
    /// after the deadline is recorded in [`MediaSnapshot::timed_out_sources`]
    /// and never attempted, so one bad source cannot stall the whole preview.
    /// Each attempted open receives only the *remaining* budget
    /// (`deadline.saturating_duration_since(now)`), so no single ffmpeg
    /// invocation outlives the snapshot deadline.
    ///
    /// Sources skipped by the deadline are NOT recorded as failed: the
    /// deadline is transient, and poisoning the failure map would blacken the
    /// clip until the project changes. Genuinely failing opens (including
    /// ffmpeg timeouts, whose child is already killed) are recorded as failed
    /// exactly like before.
    #[must_use = "timed-out sources must be surfaced (log + skipped_sources), never dropped silently"]
    pub fn snapshot_with_deadline(&self, project: &Project, deadline: Instant) -> MediaSnapshot {
        let slots = allocate_provider_slots(project);
        let needed_srcs = required_sources(project);

        // Every key that must resolve to a cursor after this snapshot: each
        // clip's `provider_key`, plus the plain-`src` alias for each source's
        // primary cursor (so lookups that predate the key migration still work).
        let mut needed_routes: HashSet<String> =
            slots.iter().flat_map(|s| s.keys.iter().cloned()).collect();
        for slot in &slots {
            if slot.primary {
                needed_routes.insert(slot.src.clone());
            }
        }
        let needed_cursors: HashSet<String> = slots.iter().map(|s| s.token.clone()).collect();

        // Phase 1 — drop cursors, routes and failure records for anything the
        // project no longer references. Bounded memory, and a re-imported file is
        // retried instead of being shadowed by a stale failure.
        {
            let mut inner = self.inner.lock();
            // A dropped cursor is a DROPPED DECODER: its `Drop` kills the
            // ffmpeg child and joins the reader thread. That must not happen
            // while the cache mutex is held — a process teardown under a lock
            // can block every other consumer of the cache for as long as the
            // OS takes to reap the child. The handles are moved OUT and
            // dropped after the lock is released.
            let mut retired: Vec<Provider> = Vec::new();
            inner.cursors.retain(|token, provider| {
                if needed_cursors.contains(token) {
                    true
                } else {
                    retired.push(provider.clone());
                    false
                }
            });
            // A route is only usable if the cursor it names is STILL LIVE.
            // Pruning on the key alone kept routes pointing at cursors that
            // had just been dropped, and the flat map then silently dropped
            // that key — a clip whose provider had just been re-allocated
            // would lose its decoder and render transparent.
            let live_cursors: HashSet<String> = inner.cursors.keys().cloned().collect();
            inner
                .routes
                .retain(|key, token| needed_routes.contains(key) && live_cursors.contains(token));
            inner.failed.retain(|src, _| needed_srcs.contains(src));
            // Retire the handles outside the lock (see above).
            drop(inner);
            drop(retired);
        }

        // Phase 2 — open whatever is missing. Done one cursor at a time so a
        // slow or hanging decoder cannot stall the whole preview: each open is
        // independent and failures are isolated. Slots are already ordered
        // deterministically by [`allocate_provider_slots`], which makes
        // multi-source timeout behavior reproducible.
        let mut timed_out = Vec::new();
        let current_base = self.assets_dir();
        let project_is_stable_base = |src: &str| !octavius_media::src_resolved_against_assets_dir(src);
        for slot in &slots {
            // PROJECT SCOPE — resolve the source INSIDE the active project
            // before anything is reused or opened. A clip whose media belongs
            // to another project is refused HERE, loudly, and never served
            // from this project's cache.
            let source = resolve_slot_source(project, slot, &current_base);
            let resolved = match &source {
                SlotSource::Resolved { path, project_scoped } => {
                    Some((path.clone(), *project_scoped))
                }
                SlotSource::Failed(_) => None,
            };
            // A source resolved through the project's own asset records
            // depends on the ACTIVE PROJECT, not only on the `src` string, so
            // its cursor must be rebuilt when the project changes — exactly
            // like a base-dependent relative `src`.
            let base_dependent = !project_is_stable_base(&slot.src)
                || resolved.as_ref().is_some_and(|(_, scoped)| *scoped);
            if resolved.is_some() {
                // Phase 2a — is there already a cursor this slot can reuse? A
                // KEEP decision must consider the base the cursor was opened
                // against: a base-dependent source opened under a previous
                // project's assets dir names a different file under the current
                // project (the relative-src aliasing defect), so it is dropped
                // and rebuilt below. Absolute/URL sources skip this check.
                {
                    let mut inner = self.inner.lock();
                    if inner.cursors.contains_key(&slot.token) {
                        let base_current = match inner.token_base.get(&slot.token) {
                            Some(bound) if base_dependent => *bound == current_base,
                            Some(_) | None => true,
                        };
                        if base_current || !base_dependent {
                            // Reused: RE-BIND the slot's keys.
                            //
                            // The slot's MEMBERSHIP can change between
                            // snapshots without the token changing: a clip
                            // that stopped overlapping another joins this
                            // slot, and the clip that left it now belongs
                            // elsewhere. A key left pointing at its old token
                            // would resolve to a cursor this project no
                            // longer justifies — or to one that was dropped,
                            // leaving the clip with no decoder at all.
                            for key in &slot.keys {
                                inner.routes.insert(key.clone(), slot.token.clone());
                            }
                            if slot.primary || !inner.routes.contains_key(&slot.src) {
                                inner.routes.insert(slot.src.clone(), slot.token.clone());
                            }
                            continue;
                        }
                        // Wrong-project cursor: remove it and every route bound
                        // to it, so the rebuild below re-binds the keys instead
                        // of silently serving the previous project's file.
                        //
                        // The handle is moved OUT of the map and dropped AFTER
                        // the lock is released: dropping a decoder kills a
                        // process and joins a thread, and that must never
                        // happen under the cache mutex.
                        let retired = inner.cursors.remove(&slot.token);
                        inner.token_base.remove(&slot.token);
                        inner.routes.retain(|_, tok| tok != &slot.token);
                        drop(inner);
                        drop(retired);
                    }
                }
                // A broken file is broken for every clip that references it: one
                // failure record covers all of this source's slots — but only for
                // the same base. A failure recorded under project A's assets dir
                // must not poison the same-named file under project B's.
                {
                    let mut inner = self.inner.lock();
                    if inner.failed.contains_key(&slot.src) {
                        let failure_current = match inner.failure_base.get(&slot.src) {
                            Some(bound) if base_dependent => *bound == current_base,
                            Some(_) | None => true,
                        };
                        if failure_current || !base_dependent {
                            continue;
                        }
                        // Failed under a different project's base: retry here.
                        inner.failed.remove(&slot.src);
                        inner.failure_base.remove(&slot.src);
                    }
                }
            }
            if Instant::now() >= deadline {
                if !timed_out.contains(&slot.src) {
                    timed_out.push(slot.src.clone());
                }
                continue;
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            let path = match resolved {
                Some((path, _)) => path,
                None => {
                    // The source does not belong to this project (or names no
                    // file at all). Record it ONCE and drop any cursor that was
                    // serving it: a foreign file must never keep a live
                    // decoder, and the reason must name the project, the clip
                    // and the asset.
                    let error = match source {
                        SlotSource::Failed(error) => error,
                        SlotSource::Resolved { .. } => {
                            unreachable!("a resolved source takes the other arm")
                        }
                    };
                    let reason = error.to_string();
                    tracing::warn!(
                        target: "native_preview",
                        src = slot.src.as_str(),
                        reason = reason.as_str(),
                        "media source is outside the active project",
                    );
                    let mut inner = self.inner.lock();
                    inner.cursors.remove(&slot.token);
                    inner.token_base.remove(&slot.token);
                    inner.routes.retain(|_, tok| tok != &slot.token);
                    inner.failed.insert(slot.src.clone(), reason);
                    if base_dependent {
                        inner
                            .failure_base
                            .insert(slot.src.clone(), current_base.clone());
                    } else {
                        inner.failure_base.remove(&slot.src);
                    }
                    continue;
                }
            };
            let clip_id = slot.clip_ids.first().cloned().unwrap_or_default();
            match open_provider_with_timeout(&path, remaining, &clip_id) {
                Ok(provider) => {
                    let mut inner = self.inner.lock();
                    inner.cursors.insert(slot.token.clone(), provider);
                    if base_dependent {
                        inner
                            .token_base
                            .insert(slot.token.clone(), current_base.clone());
                    } else {
                        inner.token_base.remove(&slot.token);
                    }
                    for key in &slot.keys {
                        inner.routes.insert(key.clone(), slot.token.clone());
                    }
                    if slot.primary || !inner.routes.contains_key(&slot.src) {
                        // The plain-`src` alias answers the lookups that predate
                        // the key migration. It must point at a cursor that
                        // actually opened, so a REFUSED source never inherits
                        // the alias of a sibling slot.
                        inner.routes.insert(slot.src.clone(), slot.token.clone());
                    }
                }
                Err(error) => {
                    // Loud, once per source (Lock 7): a clip that cannot decode
                    // must be attributable, not just black. The typed error
                    // carries the clip, the asset and the project, and its
                    // Display is what the failure map records.
                    let reason = error.to_string();
                    tracing::warn!(
                        target: "native_preview",
                        src = slot.src.as_str(),
                        reason = reason.as_str(),
                        "media source unavailable",
                    );
                    let mut inner = self.inner.lock();
                    inner.failed.insert(slot.src.clone(), reason);
                    if base_dependent {
                        inner
                            .failure_base
                            .insert(slot.src.clone(), current_base.clone());
                    } else {
                        inner.failure_base.remove(&slot.src);
                    }
                }
            }
        }

        let providers = self.build_provider_map();
        MediaSnapshot {
            providers,
            timed_out,
        }
    }

    /// Project the internal `routes -> cursors` indirection into the flat map
    /// the renderer consumes.
    fn build_provider_map(&self) -> HashMap<String, Provider> {
        let inner = self.inner.lock();
        inner
            .routes
            .iter()
            .filter_map(|(key, token)| inner.cursors.get(token).map(|p| (key.clone(), p.clone())))
            .collect()
    }

    /// How many PHYSICAL decoder cursors are live (not the number of keys).
    /// Diagnostics/tests.
    pub fn provider_count(&self) -> usize {
        self.inner.lock().cursors.len()
    }

    /// How many sources are recorded as failing. Diagnostics/tests.
    pub fn failed_count(&self) -> usize {
        self.inner.lock().failed.len()
    }

    /// The recorded failure reason for a source, if any. Diagnostics/tests.
    pub fn failure_reason(&self, src: &str) -> Option<String> {
        self.inner.lock().failed.get(src).cloned()
    }

    /// The sources the CURRENT project needs but that could not be decoded,
    /// sorted for a stable wire order.
    ///
    /// This is what lets a rendered frame say "I painted, but these clips are
    /// missing from me". Without it the diagnostic surface reports the frame as
    /// fully native, which is literally true (a native frame WAS produced) and
    /// actively misleading: the clip the user is looking for was skipped, so the
    /// monitor is black and the readout says `native`. That is a false green
    /// inside the very tool meant to detect false greens.
    ///
    /// Reads the failure map, which `snapshot` prunes to the live project — so a
    /// source that was removed, or a file that has since become decodable and
    /// been re-snapshotted, does not linger here.
    pub fn unresolved_sources(&self) -> Vec<String> {
        let mut out: Vec<String> = self.inner.lock().failed.keys().cloned().collect();
        out.sort();
        out
    }
}

/// Every distinct `details.src` in the project that a frame provider is needed
/// for. Deduplicated because one source may back many clips.
fn required_sources(project: &Project) -> HashSet<String> {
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
struct ProviderSlot {
    /// The canonical source the clips reference (asset identity).
    src: String,
    /// Opaque cursor id. Deterministic per `(src, slot index)` and never a
    /// filesystem path — the cursor is opened from `src`, never from this.
    token: String,
    /// The `provider_key` of every clip this cursor answers for.
    keys: Vec<String>,
    /// The ids of the clips in this slot. The project-scoped resolution is
    /// per CLIP (each clip names its own asset), so the slot needs to know
    /// whose media it is about to open.
    clip_ids: Vec<String>,
    /// The first cursor for a source also answers the plain-`src` key, so
    /// lookups that predate the key migration keep resolving.
    primary: bool,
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
fn allocate_provider_slots(project: &Project) -> Vec<ProviderSlot> {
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

/// Whether new video sources open as `StreamingVideoProvider` (persistent
/// ffmpeg pipe) instead of `VideoProvider` (per-frame spawn).
///
/// Defaults to ON: the streaming provider falls back to single-frame decode
/// per request on any stream trouble, so it degrades rather than breaks. Set
/// `OCTAVIUS_STREAMING_DECODE=0|false|no|off` to force the legacy path (e.g.
/// for a file the persistent child mishandles).
fn streaming_decode_enabled() -> bool {
    std::env::var("OCTAVIUS_STREAMING_DECODE")
        .map(|v| {
            !matches!(
                v.to_ascii_lowercase().as_str(),
                "0" | "false" | "no" | "off"
            )
        })
        .unwrap_or(true)
}

/// Open a decoder for one source, choosing by the file that `src` names,
/// with a caller-supplied ffmpeg budget.
///
/// The file is ALREADY resolved — and already checked against the active
/// project — by [`resolve_slot_source`]. This function only opens it, and
/// reports a failure as the typed [`AssetResolutionError`]: an open that
/// cannot happen must still say WHICH clip, WHICH file and WHY.
///
/// Only the video arm consumes `timeout` (image opens are local disk decodes
/// with no child process). The video probe is clamped to `timeout`, so this
/// open can never outlive the snapshot's remaining budget.
fn open_provider_with_timeout(
    path: &Path,
    timeout: Duration,
    clip_id: &str,
) -> Result<Provider, AssetResolutionError> {
    // The extension decides only WHICH decoder to try first. It is never a
    // permission gate, and there is deliberately no rejection arm: an
    // unrecognised name falls through to the magic-byte sniffer, and whatever
    // that decides is handed to ffmpeg, which probes the content itself. That
    // is what makes every container ffmpeg reads editable here — `ts`, `mts`,
    // `m2ts`, `mxf`, `flv`, `f4v`, `wmv`, `asf`, `vob`, `ogv`, `dv`, `dif`,
    // `3gp`, `3g2`, `divx`, `y4m` — instead of the nineteen extensions the old
    // `match ext` list allowed.
    let (class, detected_by) = ner_decoder::class_for_path_or_content(path);

    match class {
        // A still picture. `ImageProvider` runs the in-process `image` crate
        // first and falls back to ffmpeg, which is what makes AVIF, HEIC, JPEG
        // XL, PSD/PSB, EXR, Radiance HDR, DDS, QOI, PCX and TGA editable rather
        // than merely recognised.
        ner_decoder::MediaClass::Image => ner_decoder::ImageProvider::open(path)
            .map(|p| Arc::new(p) as Provider)
            .map_err(|e| format!("{e:#}")),
        // Everything else that can produce pixels. ffmpeg opens all of it, and
        // a format it cannot read surfaces as ffmpeg's own error message
        // instead of a hardcoded "unsupported media extension".
        _ => {
            if streaming_decode_enabled() {
                ner_decoder::StreamingVideoProvider::open_blocking_with_timeout(path, timeout)
                    .map(|p| Arc::new(p) as Provider)
                    .map_err(|e| format!("{e:#}"))
            } else {
                ner_decoder::VideoProvider::open_blocking_with_timeout(path, timeout)
                    .map(|p| Arc::new(p) as Provider)
                    .map_err(|e| format!("{e:#}"))
            }
        }
    }
    .map_err(|err| {
        AssetResolutionError::MediaOpenFailed {
            clip_id: clip_id.to_string(),
            path: redacted_name(path),
            reason: format!(
                "cannot open {} as {}{}: {}",
                redacted_name(path),
                class.as_str(),
                match detected_by {
                    ner_decoder::DetectionSource::Extension => " (detected from file name)",
                    ner_decoder::DetectionSource::Magic => " (detected from file content)",
                    ner_decoder::DetectionSource::Fallback => {
                        " (format assumed from media default)"
                    }
                },
                // ffmpeg's own message quotes the file it choked on, so the
                // full user path is scrubbed out of it here too: the error
                // text is a log line.
                scrub_path(&err.to_string(), path),
            ),
        }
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

// ---------------------------------------------------------------------------
// Project-scoped asset resolution
// ---------------------------------------------------------------------------

/// Why a clip's media could not be resolved INSIDE the project being edited.
///
/// A file on disk is only meaningful RELATIVE TO A PROJECT: two projects can
/// hold the same physical media under different asset records, and a clip
/// whose stored path points into ANOTHER project's assets directory must
/// never be opened as if it were this project's media. That mistake is what
/// made a waveform show another project's audio — or go silent while the
/// mixer played a different file.
///
/// These errors are the EXPLICIT refusal that replaces the old silent
/// behaviour. Every variant carries the clip id, the asset id and the project
/// id, so a refusal is attributable instead of merely "black".
///
/// The `path` / `assets_dir` fields carry a NAME, never a full absolute path:
/// an error message is a log line, and a log line must not carry a user's
/// directory tree.
#[derive(Debug, thiserror::Error)]
pub enum AssetResolutionError {
    /// The clip names an asset this project does not know.
    #[error(
        "clip {clip_id} references asset {asset_id}, which is not registered in project {project_id}"
    )]
    AssetNotFoundInProject {
        clip_id: String,
        asset_id: String,
        project_id: String,
    },
    /// The asset's file is not inside this project's assets directory.
    #[error(
        "clip {clip_id} references asset {asset_id}, whose file {path} is outside project {project_id}'s assets dir"
    )]
    AssetPathMismatch {
        clip_id: String,
        asset_id: String,
        project_id: String,
        /// The file NAME only — never the full user path.
        path: String,
        /// The assets dir's NAME only — never the full user path.
        assets_dir: String,
    },
    /// The clip's asset reference names no file: the clip carries no
    /// reference at all, or the record it names stores no path.
    #[error("clip {clip_id} has no asset reference (project {project_id})")]
    MissingAssetReference { clip_id: String, project_id: String },
    /// The reference names no readable file.
    #[error("clip {clip_id} references {reference}, which does not name a readable file")]
    SourceNotReadable {
        clip_id: String,
        /// The reference, redacted: an absolute path becomes its file NAME.
        reference: String,
    },
    /// The file IS in scope, but it could not be opened as media.
    #[error("clip {clip_id} references {path}, which could not be opened as media: {reason}")]
    MediaOpenFailed {
        clip_id: String,
        /// The file NAME only — never the full user path.
        path: String,
        reason: String,
    },
}

/// The asset id reported for a clip that names no asset at all.
const NO_ASSET_ID: &str = "unregistered";

/// The clip id reported when no clip in the project owns the reference.
const NO_CLIP_ID: &str = "unknown";

/// The file NAME of a path — the redacted form used in error text.
///
/// A full absolute path is a user's directory tree; an error message is a log
/// line, so only the name travels.
fn redacted_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "<unnamed>".to_string())
}

/// The redacted form of a media reference.
///
/// An absolute path becomes its file NAME (a user path must not travel in an
/// error message), while a URL or a bare file name keeps its shape: a
/// `blob:` reference is exactly the diagnostic that matters, and it names no
/// directory.
fn redacted_reference(reference: &str) -> String {
    let trimmed = reference.trim();
    let path = Path::new(trimmed);
    if path.is_absolute() {
        redacted_name(path)
    } else {
        trimmed.to_string()
    }
}

/// The asset identity a clip carries: its `assetId`, or the content-addressed
/// `assetRef` in its details.
fn clip_asset_reference(clip: &Clip) -> Option<String> {
    clip.asset_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or_else(|| {
            clip.details
                .get("assetRef")
                .and_then(|value| value.as_str())
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string)
        })
}

/// The absolute path a clip stored for its media, if it carries one.
fn clip_native_path(clip: &Clip) -> Option<&str> {
    clip.details
        .get("nativePath")
        .and_then(|value| value.as_str())
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

/// The project's OWN record for an asset id (or content-addressed ref).
///
/// "Registered for THIS project" is the whole scope check: the record lives
/// in the project being edited, so its file belongs to that project.
fn registered_asset<'a>(project: &'a Project, reference: &str) -> Option<&'a MediaAsset> {
    project.media_assets.iter().find(|asset| {
        asset.id == reference
            || asset
                .asset_ref
                .as_deref()
                .map(str::trim)
                .is_some_and(|value| value == reference)
    })
}

/// Resolve one clip's media to a real file INSIDE the project being edited.
///
/// The order IS the scope rule:
///
/// 1. **The clip's asset identity wins.** A clip that names an asset is
///    resolved through THIS project's record for that asset, and that record
///    must exist: a clip whose asset id belongs to another project is refused
///    ([`AssetResolutionError::AssetNotFoundInProject`]), never resolved
///    through whatever path the clip happens to carry.
/// 2. **The stored path is the fallback**, and only for a clip that names no
///    asset. That path must live inside the project's assets directory
///    ([`AssetResolutionError::AssetPathMismatch`]) — a path pointing into
///    another project is refused, never opened and never silently replaced by
///    a same-named file.
/// 3. **A clip with no project asset at all** keeps the historical
///    interpretation: its `src` is resolved by the shared resolver
///    ([`octavius_media::resolve_media_source`]), which knows the asset-protocol
///    round trip. Such a clip carries no project identity, so there is no
///    project scope to check.
pub fn resolve_clip_asset_in_project(
    project: &Project,
    clip: &Clip,
    assets_dir: &Path,
) -> Result<PathBuf, AssetResolutionError> {
    let project_id = project.id.as_str();
    let reference = clip_asset_reference(clip);

    if let Some(reference) = reference.as_deref() {
        let asset = match registered_asset(project, reference) {
            Some(asset) => asset,
            None => {
                // The registry lost this row — a restore that dropped it, a
                // re-import under a new id, a project swap — but the clip's
                // OWN stored path may still name a file this project owns.
                //
                // The project scope is a CONTAINMENT check, not a
                // referential-integrity check: a path that canonicalises
                // inside the assets dir IS this project's file, whoever
                // registered it. So a clip whose asset record went missing
                // can still be served from its own path instead of being
                // bricked forever with a "clip not shown" frame.
                //
                // The cross-project guarantee is untouched: a path that
                // escapes the assets dir is still refused, exactly as above.
                if let Some(path) = project_owned_fallback_path(clip, assets_dir) {
                    // A REPAIR IS A PERSISTENT CONDITION, not an event. The
                    // clip keeps naming an id the project does not have
                    // until the project is edited, so reporting it on every
                    // render request floods the terminal (two clips × thirty
                    // requests a second) and buries the lines that matter.
                    // One line a minute per clip is the honest report; the
                    // repair itself still runs every time.
                    if !repair_reported_recently(project_id, clip.id.as_str(), reference) {
                        tracing::warn!(
                            target: "native_preview",
                            clip_id = clip.id.as_str(),
                            asset_id = reference,
                            reason = "the media asset record is missing; resolved through the clip's project-owned path",
                            "clip media asset record missing",
                        );
                    }
                    return Ok(path);
                }
                return Err(AssetResolutionError::AssetNotFoundInProject {
                    clip_id: clip.id.clone(),
                    asset_id: reference.to_string(),
                    project_id: project_id.to_string(),
                });
            }
        };
        if let Some(native_path) = asset
            .native_path
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            // The record is this project's own registration, so its file IS
            // this project's file. No path substitution happens here: the
            // record is the authority, not the clip's stale absolute path.
            //
            // A stored path is absolute. A relative one could only be
            // resolved against the process working directory — exactly the
            // "resolve against the wrong base" failure the project scope
            // exists to prevent — so it is refused rather than guessed at.
            if !Path::new(native_path).is_absolute() {
                return Err(AssetResolutionError::AssetPathMismatch {
                    clip_id: clip.id.clone(),
                    asset_id: reference.to_string(),
                    project_id: project_id.to_string(),
                    path: redacted_name(Path::new(native_path)),
                    assets_dir: redacted_name(assets_dir),
                });
            }
            return Ok(PathBuf::from(native_path));
        }
        // The record names no file (a web-authored asset carries no native
        // path). The clip's own stored path is then the only reference, and
        // it is containment-checked like any other.
    }

    if let Some(native_path) = clip_native_path(clip) {
        // A path that names NO file is a different problem from a path that
        // names a file in ANOTHER project, and the two must not be reported
        // as one.
        if !Path::new(native_path).is_file() {
            return Err(AssetResolutionError::SourceNotReadable {
                clip_id: clip.id.clone(),
                reference: redacted_name(Path::new(native_path)),
            });
        }
        // `contain_native_asset` canonicalizes and requires the file to live
        // inside the project's assets dir. A path that escapes is refused.
        return octavius_media::contain_native_asset(native_path, assets_dir).map_err(|_| {
            AssetResolutionError::AssetPathMismatch {
                clip_id: clip.id.clone(),
                asset_id: reference.unwrap_or_else(|| NO_ASSET_ID.to_string()),
                project_id: project_id.to_string(),
                path: redacted_name(Path::new(native_path)),
                assets_dir: redacted_name(assets_dir),
            }
        });
    }

    // No project asset identity and no stored path: the `src` is the only
    // reference, and it is resolved exactly as it always was.
    let src = clip
        .details
        .get("src")
        .and_then(|value| value.as_str())
        .map(str::trim)
        .unwrap_or_default();
    if src.is_empty() {
        return Err(AssetResolutionError::MissingAssetReference {
            clip_id: clip.id.clone(),
            project_id: project_id.to_string(),
        });
    }
    octavius_media::resolve_media_source(src, assets_dir).ok_or_else(|| {
        AssetResolutionError::SourceNotReadable {
            clip_id: clip.id.clone(),
            reference: redacted_reference(src),
        }
    })
}

/// True when this clip's missing media-asset record was already reported
/// within the last minute.
///
/// The repair path is taken on every render request, so an unconditional
/// `warn!` turns one stale registry entry into a log flood. The report is
/// rate-limited PER (project, clip, asset) rather than suppressed forever,
/// so a clip that is fixed and then broken again still says so.
fn repair_reported_recently(project_id: &str, clip_id: &str, asset_id: &str) -> bool {
    /// How long one report stands in for the same condition.
    const REPORT_INTERVAL: Duration = Duration::from_secs(60);
    static REPORTED: std::sync::OnceLock<Mutex<HashMap<String, Instant>>> =
        std::sync::OnceLock::new();
    let reported = REPORTED.get_or_init(|| Mutex::new(HashMap::new()));
    let key = format!("{project_id}|{clip_id}|{asset_id}");
    let now = Instant::now();
    let mut reported = reported.lock();
    if let Some(last) = reported.get(&key) {
        if now.duration_since(*last) < REPORT_INTERVAL {
            return true;
        }
    }
    reported.insert(key, now);
    if reported.len() > 256 {
        reported.retain(|_, at| now.duration_since(*at) < REPORT_INTERVAL);
    }
    false
}

/// The clip's OWN stored reference, when it names a file THIS project owns.
///
/// This is the repair path for a clip whose asset *record* is gone but whose
/// *file* is still here:
///
/// 1. `details.nativePath` — containment-checked against the assets dir, so
///    only a file this project owns is accepted.
/// 2. `details.src` — resolved through the shared resolver and THEN
///    containment-checked, because the resolver happily answers for an
///    absolute path outside the project.
///
/// Both answers must canonicalise INSIDE the assets dir. A file outside it is
/// not this project's file, and the cross-project refusal stands.
fn project_owned_fallback_path(clip: &Clip, assets_dir: &Path) -> Option<PathBuf> {
    if let Some(native_path) = clip_native_path(clip) {
        if let Ok(path) = octavius_media::contain_native_asset(native_path, assets_dir) {
            return Some(path);
        }
    }
    let src = clip
        .details
        .get("src")
        .and_then(|value| value.as_str())
        .map(str::trim)
        .unwrap_or_default();
    if src.is_empty() {
        return None;
    }
    let candidate = octavius_media::resolve_media_source(src, assets_dir)?;
    let base = assets_dir.canonicalize().ok()?;
    let resolved = candidate.canonicalize().ok()?;
    if resolved.starts_with(&base) {
        Some(resolved)
    } else {
        None
    }
}

/// How a slot's source resolves inside the active project.
enum SlotSource {
    /// The file to open.
    Resolved {
        path: PathBuf,
        /// True when the answer came from the project's own asset records (or
        /// from a path contained in the project's assets dir), so it depends on
        /// the ACTIVE PROJECT and not only on the `src` string.
        project_scoped: bool,
    },
    /// The source does not belong to this project, or names no file.
    Failed(AssetResolutionError),
}

/// Resolve one slot's source inside the active project.
///
/// A slot groups the clips that share one `src`, but the project-scoped answer
/// is per CLIP: a clip that names a project asset is resolved through that
/// project's record, and a clip that only stores a path is resolved through a
/// path contained in the project's assets dir. The first clip that carries
/// such an identity decides the slot; a slot whose clips carry none keeps the
/// historical `src` interpretation.
fn resolve_slot_source(
    project: &Project,
    slot: &ProviderSlot,
    assets_dir: &Path,
) -> SlotSource {
    for clip_id in &slot.clip_ids {
        let Some(clip) = project.clips.get(clip_id) else {
            continue;
        };
        if clip_asset_reference(clip).is_none() && clip_native_path(clip).is_none() {
            continue;
        }
        return match resolve_clip_asset_in_project(project, clip, assets_dir) {
            Ok(path) => SlotSource::Resolved {
                path,
                project_scoped: true,
            },
            Err(error) => SlotSource::Failed(error),
        };
    }

    for clip_id in &slot.clip_ids {
        let Some(clip) = project.clips.get(clip_id) else {
            continue;
        };
        return match resolve_clip_asset_in_project(project, clip, assets_dir) {
            Ok(path) => SlotSource::Resolved {
                path,
                project_scoped: false,
            },
            Err(error) => SlotSource::Failed(error),
        };
    }

    SlotSource::Failed(AssetResolutionError::MissingAssetReference {
        clip_id: slot.clip_ids.first().cloned().unwrap_or_default(),
        project_id: project.id.clone(),
    })
}

/// Resolve a stored native path for a waveform read INSIDE the active project.
///
/// The webview asks for one clip's audio by the `nativePath` the clip stores.
/// That path must name a file in THIS project's assets directory.
///
/// The old behaviour silently substituted "the same file NAME inside the
/// current assets dir" when the stored path pointed into another project.
/// That substitution is the defect: it makes a waveform show (or omit) audio
/// for a file the mixer is not playing. It is gone — the refusal is explicit
/// and names the clip, the asset and the project.
pub fn resolve_waveform_asset_path(
    project: &Project,
    native_path: &str,
    assets_dir: &Path,
) -> Result<PathBuf, AssetResolutionError> {
    let (clip_id, asset_id) = waveform_owners(project, native_path);
    // A path that names NO file is a different problem from a path that names
    // a file in ANOTHER project, and the two must not be reported as one.
    if !Path::new(native_path.trim()).is_file() {
        return Err(AssetResolutionError::SourceNotReadable {
            clip_id,
            reference: redacted_name(Path::new(native_path.trim())),
        });
    }
    octavius_media::contain_native_asset(native_path, assets_dir).map_err(|_| {
        AssetResolutionError::AssetPathMismatch {
            clip_id,
            asset_id,
            project_id: project.id.clone(),
            path: redacted_name(Path::new(native_path.trim())),
            assets_dir: redacted_name(assets_dir),
        }
    })
}

/// The clip and the asset that own a stored native path, for diagnostics.
fn waveform_owners(project: &Project, native_path: &str) -> (String, String) {
    let wanted = native_path.trim();
    let asset_id = project
        .media_assets
        .iter()
        .find(|asset| {
            asset
                .native_path
                .as_deref()
                .map(str::trim)
                .is_some_and(|path| path == wanted)
        })
        .map(|asset| asset.id.clone())
        .unwrap_or_else(|| NO_ASSET_ID.to_string());
    let clip_id = project
        .clips
        .values()
        .find(|clip| clip_native_path(clip) == Some(wanted))
        .map(|clip| clip.id.clone())
        .unwrap_or_else(|| NO_CLIP_ID.to_string());
    (clip_id, asset_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use octavius_core::model::{
        Clip, Transition, TransitionAlignment, TransitionEasing, TransitionHandles,
        TransitionPlacement,
    };

    /// The committed H.264/AAC fixture the parity harness also uses: 2.0s,
    /// 320x240, 30fps, 60 frames, with a moving mid-grey pattern (mean luma
    /// ~125, and ~11% of pixels change between 100ms and 1500ms). Chosen because
    /// it is *decodable* and *distinguishable from black* — a black or static
    /// fixture could not tell "the provider reached the renderer" from "nothing
    /// was rendered", which is exactly the bug these tests pin.
    const FIXTURE_W: u32 = 320;
    const FIXTURE_H: u32 = 240;
    const FIXTURE_MS: f64 = 2000.0;
    const FIXTURE_FPS: f64 = 30.0;
    /// The name the project references. The cache's assets dir is the fixture's
    /// own directory, so the `src` is just the file name — the same shape a
    /// native import produces.
    const VIDEO_SRC: &str = "clip.mp4";

    /// The fixture, resolved from this crate's manifest dir so the test does not
    /// depend on the process CWD.
    fn video_fixture() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../verify/parity/media/clip.mp4")
    }

    /// ffmpeg is a HARD precondition for verifying the native preview's video
    /// path, and this fails loudly rather than skipping.
    ///
    /// A silent skip would be the worst outcome: on a machine without ffmpeg the
    /// native video preview cannot work at all (`VideoProvider::open_blocking`
    /// fails, the cache records a failure, the clip renders transparent), so a
    /// "pass" here would record a false green for a path that was never
    /// exercised — the exact failure mode this project has already been bitten
    /// by.
    ///
    /// Takes the resolution RESULT rather than calling the resolver itself so the
    /// failure branch is reachable from a test. It cannot be reached by clearing
    /// `PATH`: `resolve_tool` also searches `C:\ffmpeg\<version>\bin` (it recurses
    /// one level into each well-known root) and the WinGet / Chocolatey / Scoop
    /// shim directories, so a machine that has ffmpeg installed cannot hide it
    /// from the resolver. An untestable guard is indistinguishable from no guard,
    /// hence the injection.
    fn assert_ffmpeg_present(found: Option<String>) {
        if found.is_none() {
            panic!(
                "ffmpeg is required to verify the native preview's VIDEO path. \
                 Install ffmpeg on PATH, or point OCTAVIUS_FFMPEG at the binary. \
                 This test deliberately FAILS instead of skipping, so that a machine \
                 without ffmpeg cannot report a green native video preview."
            );
        }
    }

    /// The precondition, as the video tests use it.
    fn require_ffmpeg() {
        assert_ffmpeg_present(ner_decoder::find_ffmpeg().ok());
    }

    /// Pin the "fail loudly, never skip" rule itself, in both directions.
    #[test]
    #[should_panic(expected = "ffmpeg is required")]
    fn a_missing_ffmpeg_fails_loudly_instead_of_skipping() {
        assert_ffmpeg_present(None);
    }

    /// The negative control: a present ffmpeg must NOT trip the guard. Without
    /// this, the test above would still pass if `assert_ffmpeg_present` panicked
    /// unconditionally.
    #[test]
    fn a_present_ffmpeg_does_not_panic() {
        assert_ffmpeg_present(Some("ffmpeg".to_string()));
    }

    /// Open the fixture through the cache, asserting it really opened. Returns
    /// the providers plus the project, so each test can render from them.
    fn open_fixture() -> (Project, HashMap<String, Provider>) {
        require_ffmpeg();
        let fixture = video_fixture();
        assert!(
            fixture.is_file(),
            "video fixture missing: {} — it is committed at verify/parity/media/clip.mp4",
            fixture.display()
        );

        let dir = fixture
            .parent()
            .expect("fixture has a parent dir")
            .to_path_buf();
        let project = media_project_with_src(VIDEO_SRC, "video", FIXTURE_W, FIXTURE_H);
        let cache = MediaProviderCache::new(dir);
        let providers = cache.snapshot(&project);

        let key = ner_evaluation::provider_key_for(VIDEO_SRC, "c1");
        assert!(
            providers.contains_key(&key),
            "the video's provider_key must resolve; recorded failure: {:?}",
            cache.failure_reason(VIDEO_SRC)
        );
        assert_eq!(cache.failed_count(), 0);

    (project, providers)
    }

    /// PROJECT SCOPE ↔ CURSOR IDENTITY: the same relative `src` in two
    /// projects names two different files, so after `set_assets_dir` the
    /// cache must rebuild base-dependent cursors — never keep serving the
    /// previous project's pixels for this project's clip, and never let a
    /// failure recorded under the previous base poison the new one.
    #[test]
    fn project_switch_rebuilds_relative_src_cursors_against_the_new_base() {
        require_ffmpeg();
        let fixture = video_fixture();
        let dir_a = fixture
            .parent()
            .expect("fixture has a parent dir")
            .to_path_buf();

        // Base B: the SAME relative name, undecodable content. If the stale
        // cursor survived the switch, the next snapshot would silently keep
        // resolving to A's file instead of surfacing B's broken one.
        let dir_b = std::env::temp_dir().join(format!(
            "octavius-scope-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir_b).expect("create project B assets dir");
        std::fs::write(dir_b.join(VIDEO_SRC), "not a real video file").expect("write decoy");

        let project = media_project_with_src(VIDEO_SRC, "video", FIXTURE_W, FIXTURE_H);
        let cache = MediaProviderCache::new(dir_a.clone());
        let providers_a = cache.snapshot(&project);
        let key = ner_evaluation::provider_key_for(VIDEO_SRC, "c1");
        assert!(
            providers_a.contains_key(&key),
            "project A must open its own file; failure: {:?}",
            cache.failure_reason(VIDEO_SRC)
        );

        // Switch scopes: the relative src now names project B's file.
        cache.set_assets_dir(dir_b.clone());
        let providers_b = cache.snapshot(&project);
        assert!(
            !providers_b.contains_key(&key),
            "a stale cursor must not survive the project switch"
        );
        assert_eq!(
            cache.failed_count(),
            1,
            "project B's decoy file must be the recorded failure"
        );
        assert!(
            cache.failure_reason(VIDEO_SRC).is_some(),
            "the failure must be attributable to the CURRENT base"
        );

        // And switch back: the failure was bound to B's base, so it must not
        // poison project A; the cursor reopens against A's directory.
        cache.set_assets_dir(dir_a);
        let providers_a2 = cache.snapshot(&project);
        assert!(
            providers_a2.contains_key(&key),
            "failed-under-B must not condemn the file under A; reason: {:?}",
            cache.failure_reason(VIDEO_SRC)
        );
        assert_eq!(cache.failed_count(), 0);

        std::fs::remove_dir_all(&dir_b).ok();
    }

    /// The absolute-path counterpart: a base-independent src names the same
    /// file under any project scope, so its cursor must survive a project
    /// switch without being rebuilt.
    #[test]
    fn base_independent_sources_survive_a_project_switch() {
        require_ffmpeg();
        let fixture = video_fixture();
        let abs_src = fixture.to_string_lossy().to_string();
        let project = media_project_with_src(&abs_src, "video", FIXTURE_W, FIXTURE_H);

        // Base A: an unrelated (typically nonexistent) directory; the src is
        // absolute, so the base is irrelevant.
        let cache = MediaProviderCache::new(std::env::temp_dir());
        let providers = cache.snapshot(&project);
        let key = ner_evaluation::provider_key_for(&abs_src, "c1");
        assert!(
            providers.contains_key(&key),
            "absolute src must open; failure: {:?}",
            cache.failure_reason(&abs_src)
        );
        let cursor_count_before = cache.provider_count();

        // Repoint the base: the absolute source must keep its cursor.
        cache.set_assets_dir(temp_dir_b_for_scope_test());
        let providers_b = cache.snapshot(&project);
        assert!(
            providers_b.contains_key(&key),
            "base-independent source must survive the switch"
        );
        assert_eq!(
            cache.provider_count(),
            cursor_count_before,
            "no rebuild for a source the base does not affect"
        );
    }

    /// An empty disposable assets dir for scope-switch tests.
    fn temp_dir_b_for_scope_test() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "octavius-scope-test-empty-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("create scope dir");
        std::fs::remove_dir_all(&dir).ok();
        dir
    }

    /// Track 1's reported defect was that a native-imported asset showed no
    /// usable metadata. For video that metadata comes from the provider, so pin
    /// all three values against the fixture's *real* ones — a zero or garbage
    /// duration is what made the clip unusable on the timeline.
    #[test]
    fn a_real_video_source_reports_its_own_dimensions_duration_and_fps() {
        let (_project, providers) = open_fixture();
        let provider = providers
            .get(&ner_evaluation::provider_key_for(VIDEO_SRC, "c1"))
            .expect("keyed by the clip's provider_key");

        assert_eq!(provider.dimensions(), (FIXTURE_W, FIXTURE_H));

        let duration = provider.duration_ms();
        assert!(
            (duration - FIXTURE_MS).abs() < 150.0,
            "duration must be the file's real ~{FIXTURE_MS}ms, got {duration:.1} — \
             a zero/absent duration is the 'no usable duration' import defect"
        );

        let fps = provider.fps();
        assert!(
            (fps - FIXTURE_FPS).abs() < 1.5,
            "fps must be the file's real ~{FIXTURE_FPS}, got {fps:.2}"
        );
    }

    /// STAGE 2 ↔ STAGE 3 CONTRACT: the probe's reported geometry must equal
    /// the decoder's output geometry for the same file.
    ///
    /// The probe reports *display* dimensions (rotation-compensated), and the
    /// decoder relies on ffmpeg's default autorotate to emit display-oriented
    /// pixels — no `-noautorotate` anywhere in the decode spawns, and none
    /// must be added. If either side drifts (probe reports coded dims, or a
    /// decode flag disables rotation), portrait footage renders sideways or
    /// stretched, and this is the test that names the seam.
    #[test]
    fn probe_geometry_matches_decoder_output_geometry() {
        require_ffmpeg();
        let fixture = video_fixture();
        assert!(
            fixture.is_file(),
            "video fixture missing: {}",
            fixture.display()
        );

        let probe = octavius_media::media_probe::probe_file(&fixture)
            .expect("the committed fixture must probe cleanly");
        let (_project, providers) = open_fixture();
        let provider = providers
            .get(&ner_evaluation::provider_key_for(VIDEO_SRC, "c1"))
            .expect("keyed by the clip's provider_key");

        assert_eq!(
            (probe.width, probe.height),
            (Some(FIXTURE_W), Some(FIXTURE_H)),
            "probe must report the display geometry"
        );
        assert_eq!(
            provider.dimensions(),
            (probe.width.unwrap(), probe.height.unwrap()),
            "decoder output dims must equal probe display dims — a mismatch \
             means rotation (or scaling) is applied on one side only"
        );
    }

    /// END-TO-END, for VIDEO: a video file on disk must reach the rendered frame.
    ///
    /// This is the decisive regression test for the black-program-monitor defect
    /// as the user actually hit it — with a *video* clip, not an image. Same
    /// shape as the image test: render the identical project twice, once with
    /// the provider cache and once with an empty map (the old
    /// `render_monitor` behaviour), and assert the pixels differ. If both
    /// renders ever come out identical, the provider has stopped reaching the
    /// renderer and this fails.
    #[test]
    fn a_real_video_file_reaches_the_rendered_frame() {
        let (project, providers) = open_fixture();

        let render = |map: &HashMap<String, Provider>| {
            octavius_playback::scene::render_monitor_with_providers(
                &project, 500.0, FIXTURE_W, FIXTURE_H, map,
            )
            .expect("render")
        };

        let rendered = render(&providers);
        let bare = render(&HashMap::new());

        assert_eq!((rendered.width, rendered.height), (FIXTURE_W, FIXTURE_H));
        assert_eq!(rendered.rgba.len(), (FIXTURE_W * FIXTURE_H * 4) as usize);

        let with = mean_luma(&rendered.rgba);
        let without = mean_luma(&bare.rgba);

        assert!(
            with > 60.0,
            "the decoded video must paint the frame (mean luma {with:.1}); a \
             near-zero value means the provider never reached the renderer"
        );
        assert!(
            without < 20.0,
            "the provider-less render must stay on the black background (mean \
             luma {without:.1}) — otherwise this test cannot detect the bug"
        );
        assert!(
            with > without + 40.0,
            "the two renders must differ: with={with:.1} without={without:.1}"
        );
    }

    /// A provider that ignored its time argument would return the same frame
    /// forever: playback would look frozen and every seek would land on frame 0.
    /// The fixture's content genuinely changes over its 2 seconds, so requiring
    /// the two renders to differ proves `get_frame(t)` honours `t`.
    #[test]
    fn a_video_provider_seeks_to_the_requested_time() {
        let (project, providers) = open_fixture();

        let render = |time_ms: f64| {
            octavius_playback::scene::render_monitor_with_providers(
                &project, time_ms, FIXTURE_W, FIXTURE_H, &providers,
            )
            .expect("render")
        };

        let early = render(100.0);
        let late = render(1500.0);

        // Count differing PIXELS, not mean brightness: the fixture's mean luma is
        // nearly constant (~125) across the whole clip while its content moves,
        // so a mean-based assertion would be blind to a frozen frame.
        let pixels = (FIXTURE_W * FIXTURE_H) as usize;
        let differing = early
            .rgba
            .chunks_exact(4)
            .zip(late.rgba.chunks_exact(4))
            .filter(|(a, b)| a.iter().zip(b.iter()).any(|(x, y)| x.abs_diff(*y) > 16))
            .count();

        assert!(
            differing * 100 >= pixels * 2,
            "frames at 100ms and 1500ms must differ: only {differing} of {pixels} \
             pixels changed. Identical frames mean get_frame ignored its time \
             argument and always returned the same frame — playback would appear \
             frozen and every seek would land on the first frame."
        );
    }

    /// Replicate Tauri's `convertFileSrc`, i.e. JS `encodeURIComponent` on the
    /// whole path: alphanumerics and `-_.!~*'()` survive, everything else
    /// becomes `%XX` of its UTF-8 byte. This is byte-for-byte what
    /// `nativeFileUrl` (`native-asset-url.ts`) writes into `details.src` on a
    /// native import, so the string built here is the real one.
    fn tauri_asset_url(path: &Path) -> String {
        let encoded: String = path
            .to_string_lossy()
            .bytes()
            .map(|b| {
                let c = b as char;
                if c.is_ascii_alphanumeric() || "-_.!~*'()".contains(c) {
                    c.to_string()
                } else {
                    format!("%{b:02X}")
                }
            })
            .collect();
        format!("http://asset.localhost/{encoded}")
    }

    /// THE M1 CHAIN, END TO END — the one seam that had no test at all.
    ///
    /// `octavius-media::source.rs` proves an asset-protocol URL decodes to its
    /// file. This module's other tests prove a *relative* `src` reaches the
    /// rendered frame. **Neither exercises what a native import actually writes
    /// into `details.src`** — `nativeFileUrl` produces
    /// `http://asset.localhost/<percent-encoded absolute path>` — so the whole
    /// M1 -> native-preview chain could be broken at exactly that seam while
    /// every existing test stayed green. That is the shape the user reported:
    /// "native import succeeded" and "the native renderer can use the imported
    /// asset" are different claims, and only the first was ever proven.
    ///
    /// The assets dir is deliberately a directory that does NOT hold the
    /// fixture: an absolute asset URL must resolve without it, and pointing it
    /// somewhere useless makes a relative-path fallback impossible, so a pass
    /// here cannot be an accident of the CWD.
    #[test]
    fn a_native_import_asset_url_reaches_the_rendered_frame() {
        require_ffmpeg();
        let fixture = video_fixture();
        assert!(
            fixture.is_file(),
            "video fixture missing: {}",
            fixture.display()
        );

        let src = tauri_asset_url(&fixture);
        let project = media_project_with_src(&src, "video", FIXTURE_W, FIXTURE_H);
        let cache = MediaProviderCache::new(PathBuf::from("Z:/not-the-assets-dir"));
        let providers = cache.snapshot(&project);

        let key = ner_evaluation::provider_key_for(&src, "c1");
        assert!(
            providers.contains_key(&key),
            "the natively-imported asset URL must open a provider. Recorded \
             failure: {:?}\nsrc = {src}",
            cache.failure_reason(&src)
        );
        assert!(
            cache.unresolved_sources().is_empty(),
            "a resolvable import must not be reported as missing media"
        );

        let rendered = octavius_playback::scene::render_monitor_with_providers(
            &project, 500.0, FIXTURE_W, FIXTURE_H, &providers,
        )
        .expect("render");

        let with = mean_luma(&rendered.rgba);
        assert!(
            with > 60.0,
            "the imported asset must paint the frame (mean luma {with:.1}). A \
             near-zero value means the asset URL resolved to nothing and the \
             monitor is black — the reported 'native import works but native \
             preview is black' defect."
        );

        // And it must be the SAME pixels as the plain-path form of the same
        // file: two interpretations of one `src` that disagree is the drift
        // `resolve_media_source` exists to prevent.
        let by_path =
            media_project_with_src(&fixture.to_string_lossy(), "video", FIXTURE_W, FIXTURE_H);
        let path_cache = MediaProviderCache::new(PathBuf::from("Z:/not-the-assets-dir"));
        let path_providers = path_cache.snapshot(&by_path);
        let by_path_rendered = octavius_playback::scene::render_monitor_with_providers(
            &by_path,
            500.0,
            FIXTURE_W,
            FIXTURE_H,
            &path_providers,
        )
        .expect("render");

        let differing = rendered
            .rgba
            .chunks_exact(4)
            .zip(by_path_rendered.rgba.chunks_exact(4))
            .filter(|(a, b)| a.iter().zip(b.iter()).any(|(x, y)| x.abs_diff(*y) > 8))
            .count();
        let pixels = (FIXTURE_W * FIXTURE_H) as usize;
        assert!(
            differing * 100 <= pixels * 2,
            "the asset URL and the plain path must resolve to the SAME file: \
             {differing} of {pixels} pixels differ, which means they decoded \
             different content"
        );
    }

    /// A clip fixture with an optional `src`. `clip_type` is the kebab-case
    /// serde tag (`"video"`, `"image"`, `"audio"`, …).
    fn clip_with_src(id: &str, clip_type: &str, src: Option<&str>) -> (String, Clip) {
        let mut value = serde_json::json!({
            "id": id,
            "type": clip_type,
            "trackId": "t1",
            "display": { "from": 0.0, "to": 1000.0 },
            "trim": { "from": 0.0, "to": 1000.0 },
        });
        if let Some(src) = src {
            value["details"] = serde_json::json!({ "src": src });
        }
        (
            id.to_string(),
            serde_json::from_value(value).expect("clip fixture"),
        )
    }

    fn project_with(clips: Vec<(String, Clip)>) -> Project {
        let mut p = octavius_core::model::create_empty_project("providers");
        p.clips = clips.into_iter().collect();
        p
    }

    /// THE PROVIDER MAP, NOT THE KEY GENERATOR.
    ///
    /// The allocator test above proves the SLOTS are right. This proves the
    /// MAP the renderer actually consumes is right: two clips that conflict
    /// must resolve to DIFFERENT provider instances, because a decoder that
    /// keeps a cursor can serve one source position at a time — sharing one
    /// moves each clip along, and the frame that gets published is the WRONG
    /// source timestamp.
    ///
    /// A correct key does not prove this. Only the map does.
    #[test]
    fn conflicting_same_source_clips_resolve_to_independent_providers() {
        require_ffmpeg();
        let fixture = video_fixture();
        let dir = fixture.parent().expect("fixture has a parent dir").to_path_buf();
        let cache = MediaProviderCache::new(dir);

        let project = project_with(vec![
            clip_at("a", "video", VIDEO_SRC, 0.0, 2000.0),
            clip_at("b", "video", VIDEO_SRC, 1000.0, 3000.0),
        ]);
        let providers = cache.snapshot(&project);
        assert_eq!(
            cache.failed_count(),
            0,
            "recorded failure: {:?}",
            cache.failure_reason(VIDEO_SRC)
        );

        let key_a = ner_evaluation::provider_key_for(VIDEO_SRC, "a");
        let key_b = ner_evaluation::provider_key_for(VIDEO_SRC, "b");
        let provider_a = providers
            .get(&key_a)
            .expect("clip a resolves by its own provider key");
        let provider_b = providers
            .get(&key_b)
            .expect("clip b resolves by its own provider key");
        assert!(
            !Arc::ptr_eq(provider_a, provider_b),
            "overlapping clips of one source must not share a decoder cursor"
        );
    }

    /// The inverse: clips that can NEVER be live together may share one
    /// cursor, and sharing is the cheaper, correct choice.
    #[test]
    fn non_overlapping_same_source_clips_share_one_provider() {
        require_ffmpeg();
        let fixture = video_fixture();
        let dir = fixture.parent().expect("fixture has a parent dir").to_path_buf();
        let cache = MediaProviderCache::new(dir);

        let project = project_with(vec![
            clip_at("a", "video", VIDEO_SRC, 0.0, 1000.0),
            clip_at("b", "video", VIDEO_SRC, 2000.0, 3000.0),
        ]);
        let providers = cache.snapshot(&project);
        assert_eq!(cache.failed_count(), 0);

        let key_a = ner_evaluation::provider_key_for(VIDEO_SRC, "a");
        let key_b = ner_evaluation::provider_key_for(VIDEO_SRC, "b");
        let provider_a = providers.get(&key_a).expect("clip a resolves");
        let provider_b = providers.get(&key_b).expect("clip b resolves");
        assert!(
            Arc::ptr_eq(provider_a, provider_b),
            "clips that are never live together may share one cursor"
        );
    }

    /// The dissolve shape: two clips of one source whose display ranges only
    /// TOUCH, joined by a transition. The transition keeps both live across
    /// the overlap window, so they must not share a cursor.
    #[test]
    fn a_transition_pair_resolves_to_independent_providers() {
        require_ffmpeg();
        let fixture = video_fixture();
        let dir = fixture.parent().expect("fixture has a parent dir").to_path_buf();
        let cache = MediaProviderCache::new(dir);

        let mut project = project_with(vec![
            clip_at("a", "video", VIDEO_SRC, 0.0, 1000.0),
            clip_at("b", "video", VIDEO_SRC, 1000.0, 2000.0),
        ]);
        project
            .transitions
            .insert("t1".to_string(), transition("a", "b"));
        let providers = cache.snapshot(&project);
        assert_eq!(cache.failed_count(), 0);

        let key_a = ner_evaluation::provider_key_for(VIDEO_SRC, "a");
        let key_b = ner_evaluation::provider_key_for(VIDEO_SRC, "b");
        let provider_a = providers.get(&key_a).expect("clip a resolves");
        let provider_b = providers.get(&key_b).expect("clip b resolves");
        assert!(
            !Arc::ptr_eq(provider_a, provider_b),
            "a transition keeps both clips concurrently live — they must not share a cursor"
        );
    }

    /// "One clip finishes while the other remains active": the remaining
    /// consumer RETAINS its provider.
    ///
    /// An unchanged project must hand back the SAME provider instances — a
    /// cursor reopened on every snapshot is a decoder restarted on every
    /// snapshot, and the frame it is decoding is the one being asked for.
    #[test]
    fn an_unchanged_project_reuses_its_cursors() {
        require_ffmpeg();
        let fixture = video_fixture();
        let dir = fixture.parent().expect("fixture has a parent dir").to_path_buf();
        let cache = MediaProviderCache::new(dir);

        let project = project_with(vec![
            clip_at("a", "video", VIDEO_SRC, 0.0, 2000.0),
            clip_at("b", "video", VIDEO_SRC, 1000.0, 3000.0),
        ]);
        let first = cache.snapshot(&project);
        let second = cache.snapshot(&project);
        assert_eq!(cache.failed_count(), 0);

        let key_a = ner_evaluation::provider_key_for(VIDEO_SRC, "a");
        let key_b = ner_evaluation::provider_key_for(VIDEO_SRC, "b");
        for key in [&key_a, &key_b] {
            let before = first.get(key).expect("resolves in the first snapshot");
            let after = second.get(key).expect("resolves in the second snapshot");
            assert!(
                Arc::ptr_eq(before, after),
                "the remaining consumer must retain its provider across snapshots"
            );
        }
    }

    /// The re-binding case: once the first clip stops overlapping the second,
    /// the two may share ONE cursor — and the map must re-bind BOTH keys to
    /// it. A stale binding would leave the second clip on a cursor that the
    /// project no longer justifies (or, worse, on the wrong one).
    #[test]
    fn a_clip_that_stops_overlapping_shares_the_remaining_consumer_s_cursor() {
        require_ffmpeg();
        let fixture = video_fixture();
        let dir = fixture.parent().expect("fixture has a parent dir").to_path_buf();
        let cache = MediaProviderCache::new(dir);

        let overlapping = project_with(vec![
            clip_at("a", "video", VIDEO_SRC, 0.0, 2000.0),
            clip_at("b", "video", VIDEO_SRC, 1000.0, 3000.0),
        ]);
        let first = cache.snapshot(&overlapping);
        let key_a = ner_evaluation::provider_key_for(VIDEO_SRC, "a");
        let key_b = ner_evaluation::provider_key_for(VIDEO_SRC, "b");
        assert!(!Arc::ptr_eq(
            first.get(&key_a).expect("a resolves"),
            first.get(&key_b).expect("b resolves"),
        ));

        // Clip "a" moves away: the two no longer conflict.
        let apart = project_with(vec![
            clip_at("a", "video", VIDEO_SRC, 0.0, 1000.0),
            clip_at("b", "video", VIDEO_SRC, 2000.0, 3000.0),
        ]);
        let second = cache.snapshot(&apart);
        let provider_a = second.get(&key_a).expect("a still resolves");
        let provider_b = second.get(&key_b).expect("b still resolves");
        assert!(
            Arc::ptr_eq(provider_a, provider_b),
            "once the clips no longer overlap they may share one cursor, and the map must re-bind both keys"
        );
    }

    /// A media clip fixture with an explicit `display` window.
    fn clip_at(id: &str, clip_type: &str, src: &str, from: f64, to: f64) -> (String, Clip) {
        let value = serde_json::json!({
            "id": id,
            "type": clip_type,
            "trackId": "t1",
            "display": { "from": from, "to": to },
            "trim": { "from": 0.0, "to": to - from },
            "details": { "src": src },
        });
        (
            id.to_string(),
            serde_json::from_value(value).expect("clip fixture"),
        )
    }

    fn transition(outgoing: &str, incoming: &str) -> Transition {
        Transition {
            id: "t1".to_string(),
            kind: "additive-dissolve".to_string(),
            outgoing_clip_id: outgoing.to_string(),
            incoming_clip_id: Some(incoming.to_string()),
            placement: TransitionPlacement::Between,
            duration_ms: 500.0,
            alignment: TransitionAlignment::Center,
            easing: TransitionEasing::Linear,
            params: HashMap::new(),
            reverse: false,
            handles: TransitionHandles {
                left_available_ms: 500.0,
                right_available_ms: 500.0,
                warning: false,
            },
        }
    }

    /// END-TO-END for a TWO-VIDEO DISSOLVE through the real provider cache.
    ///
    /// `transition_chain` proves blend pixels with synthetic solid-colour
    /// providers; this proves the runtime path the native preview actually
    /// uses: `MediaProviderCache::snapshot` must keep TWO independent cursors
    /// on the one fixture file live across the transition (the
    /// additive-dissolve defect was a single shared cursor whose reposition
    /// made the outgoing peek miss), ffmpeg must decode both, and the render
    /// must blend them. At the exact cut, linear easing means progress is
    /// precisely 0.5. MEASURED NATIVE BEHAVIOUR (2026-10-18): BETWEEN dissolves
    /// take the TWO-layer opacity path documented at `transition_eval.rs:561`
    /// (no Transition node; outgoing opacity (1-p) drawn under incoming
    /// opacity p), which over the black background composites to EXACTLY
    /// `M(p) = (1-p)^2*A + p*B` — at the cut that is `0.25*A + 0.5*B`, so the
    /// monitor loses a `p*(1-p)` energy share and dips ~25% darker mid-window
    /// (mean luma 127 → 94 → 125 across this fixture's window). The formula
    /// below pins that native product so any change to the blend math is a
    /// conscious one; whether the browser reference shares the dip could not
    /// be measured here (no browser in this environment) and remains an OPEN
    /// parity question.
    #[test]
    fn a_two_video_cross_dissolve_blends_both_decoded_sources_through_the_cache() {
        require_ffmpeg();
        let fixture = video_fixture();
        assert!(
            fixture.is_file(),
            "video fixture missing: {}",
            fixture.display()
        );
        let dir = fixture
            .parent()
            .expect("fixture has a parent dir")
            .to_path_buf();

        let project = two_clip_dissolve_project();
        let cache = MediaProviderCache::new(dir);
        let providers = cache.snapshot(&project);
        let key_a = ner_evaluation::provider_key_for(VIDEO_SRC, "a");
        let key_b = ner_evaluation::provider_key_for(VIDEO_SRC, "b");
        assert_eq!(
            cache.failed_count(),
            0,
            "no decode failures: {:?}",
            cache.unresolved_sources()
        );
        assert!(
            providers.contains_key(&key_a),
            "the outgoing cursor must resolve: {:?}",
            cache.failure_reason(VIDEO_SRC)
        );
        assert!(
            providers.contains_key(&key_b),
            "the incoming cursor must resolve independently — this is the \
             cursor the additive-dissolve defect starved: {:?}",
            cache.failure_reason(VIDEO_SRC)
        );

        let render = |p: &Project, t: f64| {
            octavius_playback::scene::render_monitor_with_providers(
                p, t, FIXTURE_W, FIXTURE_H, &providers,
            )
            .expect("render")
            .rgba
        };
        // Witness project: same clips, no transition — the pure source frames
        // the window composites. Shares the provider map (keys are per clip).
        let witness = {
            let mut w = project.clone();
            let id = w.transitions.values().next().expect("dissolve").id.clone();
            octavius_core::reducer::reduce(&mut w, octavius_core::commands::remove_transition(&id));
            w
        };

        let dev = |a: &[u8], b: &[u8]| -> f64 {
            a.iter()
                .zip(b.iter())
                .map(|(x, y)| (*x as f64 - *y as f64).abs())
                .sum::<f64>()
                / a.len() as f64
        };

        // Window boundaries: p=0 and p=1 must render the pure sources.
        let m0 = render(&project, 750.0);
        let w0 = render(&witness, 750.0);
        assert!(
            dev(&m0, &w0) < 0.5,
            "the window's first frame must be pure outgoing (dev={:.3})",
            dev(&m0, &w0)
        );
        let m1 = render(&project, 1250.0);
        let w1 = render(&witness, 1250.0);
        assert!(
            dev(&m1, &w1) < 0.5,
            "the window's last frame must be pure incoming (dev={:.3})",
            dev(&m1, &w1)
        );

        let wa = render(&witness, 999.0); // outgoing A, last frame before the cut
        let wb = render(&witness, 1000.0); // incoming B, first frame (media 1500)
        let m = render(&project, 1000.0); // mid-window: progress exactly 0.5

        let d = dev(&wa, &wb);
        assert!(
            d > 2.0,
            "the two witness frames must genuinely differ or this test cannot \
             tell a blend from one source (mean |A-B| = {d:.2})"
        );
        assert!(
            dev(&m, &wa) > d * 0.5 && dev(&m, &wb) > d * 0.5,
            "mid frame must replicate NEITHER source alone: |M-A|={:.2} \
             |M-B|={:.2} (spread {d:.2})",
            dev(&m, &wa),
            dev(&m, &wb)
        );

        // The two-layer opacity law itself: at p=0.5 over black the native
        // compositor must produce exactly M = 0.25*A + 0.5*B (measured note
        // above). A starved incoming cursor, a dropped outgoing layer, or a
        // switch to ideal equal-parts mixing would all move this number.
        // Colour channels only: both sources are opaque, but the composite's
        // stored α at p=0.5 is p+(1-p)^2 = 0.75, which the straight formula
        // would predict at 191 while the canvas keeps 255 — a constant 64-gap
        // on one channel of four that swamps the colour residual.
        let two_layer = m
            .chunks_exact(4)
            .zip(wa.chunks_exact(4))
            .zip(wb.chunks_exact(4))
            .map(|((mm, aa), bb)| {
                (0..3)
                    .map(|c| {
                        let pred = 0.25 * aa[c] as f64 + 0.5 * bb[c] as f64;
                        (mm[c] as f64 - pred).abs()
                    })
                    .sum::<f64>()
            })
            .sum::<f64>()
            / (wa.len() / 4 * 3) as f64;
        assert!(
            two_layer < 2.0,
            "mid frame must equal the two-layer opacity product 0.25*A + \
             0.5*B: mean colour |M - pred| = {two_layer:.3}"
        );

        // The blend must sweep toward B across the back half of the window.
        let d1000 = dev(&m, &wa);
        let d1125 = dev(&render(&project, 1125.0), &wa);
        let d1187 = dev(&render(&project, 1187.0), &wa);
        assert!(
            d1000 > d1125 + 2.0 && d1125 > d1187 + 2.0,
            "progression must move toward the incoming source: |M-a| at \
             1000/1125/1187 = {d1000:.2}/{d1125:.2}/{d1187:.2}"
        );

        // Outside the window the dissolve must not touch a single pixel.
        assert!(
            dev(&render(&witness, 500.0), &render(&project, 500.0)) < 2.0,
            "before the window: the dissolve leaves pure A alone"
        );
        assert!(
            dev(&render(&witness, 1600.0), &render(&project, 1600.0)) < 2.0,
            "after the window: the dissolve leaves pure B alone"
        );
    }

    /// PROVIDER ALLOCATION — the heart of the additive-dissolve defect.
    ///
    /// Two clips on ONE source may share a decoder cursor only when they can
    /// never be live together. The defect was a single cursor serving both the
    /// outgoing and incoming clips of a transition, so the incoming clip's
    /// `ensure_live_shared` repositioned the one cursor and the outgoing clip's
    /// peek missed. This pins that overlapping clips — and clips joined by a
    /// transition — receive independent cursors, while clips that never coexist
    /// still share one.
    #[test]
    fn same_source_clips_get_cursors_by_actual_positional_need() {
        // Non-overlapping clips on one source: one cursor is enough, and it is
        // the source's primary (it answers the plain-`src` key too).
        let project = project_with(vec![
            clip_at("a", "video", "shared.mp4", 0.0, 1000.0),
            clip_at("b", "video", "shared.mp4", 2000.0, 3000.0),
        ]);
        let slots = allocate_provider_slots(&project);
        assert_eq!(
            slots.len(),
            1,
            "clips that are never live together must share one cursor"
        );
        assert_eq!(slots[0].keys.len(), 2, "both clips route to that cursor");
        assert!(slots[0].primary, "the only cursor is the source's primary");
        assert!(slots[0]
            .keys
            .contains(&ner_evaluation::provider_key_for("shared.mp4", "a")));
        assert!(slots[0]
            .keys
            .contains(&ner_evaluation::provider_key_for("shared.mp4", "b")));

        // Overlapping clips on one source: independent cursors.
        let project = project_with(vec![
            clip_at("a", "video", "shared.mp4", 0.0, 2000.0),
            clip_at("b", "video", "shared.mp4", 1000.0, 3000.0),
        ]);
        let slots = allocate_provider_slots(&project);
        assert_eq!(
            slots.len(),
            2,
            "overlapping clips must never share a cursor"
        );
        assert!(slots[0].primary);
        assert!(!slots[1].primary, "only one cursor per source is primary");

        // Touching (adjacent) clips joined by a transition: independent cursors,
        // even though their display ranges only touch. This is the dissolve shape.
        let mut project = project_with(vec![
            clip_at("a", "video", "shared.mp4", 0.0, 1000.0),
            clip_at("b", "video", "shared.mp4", 1000.0, 2000.0),
        ]);
        project
            .transitions
            .insert("t1".to_string(), transition("a", "b"));
        let slots = allocate_provider_slots(&project);
        assert_eq!(
            slots.len(),
            2,
            "a transition keeps both clips concurrently live across the overlap"
        );
    }

    /// The cache must ask for exactly the sources the project references —
    /// video and image clips, deduplicated, with audio, text, shape and colour
    /// matte excluded (none of the latter can consume a provider).
    #[test]
    fn required_sources_selects_media_clips_only_and_deduplicates() {
        let project = project_with(vec![
            clip_with_src("v1", "video", Some("a.mp4")),
            clip_with_src("v2", "video", Some("a.mp4")),
            clip_with_src("i1", "image", Some("b.png")),
            clip_with_src("a1", "audio", Some("c.mp3")),
            clip_with_src("t1", "text", Some("ignored")),
            clip_with_src("v3", "video", None),
            clip_with_src("v4", "video", Some("   ")),
            // A `src` on a procedural clip must NOT be opened: the renderer
            // never looks a provider up for these, so opening one would spawn
            // ffmpeg and log a failure for a clip that was never broken.
            clip_with_src("s1", "shape", Some("not-a-file.svg")),
            clip_with_src("m1", "colormatte", Some("not-a-file.png")),
        ]);

        let mut sources: Vec<String> = required_sources(&project).into_iter().collect();
        sources.sort();
        assert_eq!(sources, vec!["a.mp4".to_string(), "b.png".to_string()]);
    }

    /// A source that cannot be resolved is recorded once and reported — never
    /// retried per frame, and never silently replaced.
    #[test]
    fn unresolvable_source_is_recorded_once_and_not_retried() {
        let cache = MediaProviderCache::new(PathBuf::from("."));
        let project = project_with(vec![clip_with_src("v1", "video", Some("gone.mp4"))]);

        let first = cache.snapshot(&project);
        assert!(
            first.is_empty(),
            "nothing to render for an unresolvable source"
        );
        assert_eq!(cache.failed_count(), 1);
        assert!(cache.failure_reason("gone.mp4").is_some());

        // Second call must not re-attempt (no second ffmpeg spawn).
        let second = cache.snapshot(&project);
        assert!(second.is_empty());
        assert_eq!(cache.failed_count(), 1);
    }

    /// A video file ffmpeg cannot probe (corrupt bytes, hung-transport
    /// stand-in) is recorded once and reported as skipped — the same
    /// `Err → failed map → unresolved_sources` path a probe/decode timeout
    /// takes. The frame renders without the clip instead of hanging the
    /// caller, and the failure is never retried per frame.
    #[test]
    fn corrupt_video_is_recorded_once_and_reported_skipped() {
        require_ffmpeg();
        let dir = std::env::temp_dir().join("octavius-preview-corrupt");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("bad.mp4"), b"not a video file at all").unwrap();

        let cache = MediaProviderCache::new(dir);
        let project = project_with(vec![clip_with_src("v1", "video", Some("bad.mp4"))]);

        let providers = cache.snapshot(&project);
        assert!(providers.is_empty(), "nothing decodable to provide");
        assert_eq!(cache.failed_count(), 1);
        assert!(cache.failure_reason("bad.mp4").is_some());
        assert_eq!(
            cache.unresolved_sources(),
            vec!["bad.mp4".to_string()],
            "the frame must be able to say which clip is missing from it"
        );

        // A second snapshot must reuse the recorded failure, not respawn ffmpeg.
        assert!(cache.snapshot(&project).is_empty());
        assert_eq!(cache.failed_count(), 1);
    }

    /// An expired snapshot deadline skips unattempted sources WITHOUT
    /// poisoning the failure map: the deadline is transient, so the next
    /// snapshot with a live budget retries the source normally.
    #[test]
    fn snapshot_with_expired_deadline_skips_without_poisoning_failures() {
        let cache = MediaProviderCache::new(PathBuf::from("."));
        let project = project_with(vec![clip_with_src("v1", "video", Some("gone.mp4"))]);

        // `Instant::now()` is already past by the time the loop checks it:
        // no open is ever attempted, so no ffmpeg spawns here at all.
        let outcome = cache.snapshot_with_deadline(&project, Instant::now());
        assert_eq!(outcome.timed_out_sources(), &["gone.mp4".to_string()]);
        assert_eq!(
            cache.failed_count(),
            0,
            "deadline-skipped sources must not be recorded as failed"
        );
        assert!(outcome.providers().is_empty());

        // A later snapshot with a live budget attempts the source for real
        // (and records the genuine resolution failure for THIS project).
        let retry = cache.snapshot(&project);
        assert!(retry.is_empty());
        assert_eq!(cache.failed_count(), 1);
    }

    /// The `blob:` case is the one that made the web-imported clip go black:
    /// it must be reported as unresolvable, not guessed at.
    #[test]
    fn blob_source_is_reported_as_unresolvable() {
        let cache = MediaProviderCache::new(PathBuf::from("."));
        let project = project_with(vec![clip_with_src(
            "v1",
            "video",
            Some("blob:http://localhost/abc"),
        )]);

        assert!(cache.snapshot(&project).is_empty());
        assert_eq!(cache.failed_count(), 1);
        assert!(cache
            .failure_reason("blob:http://localhost/abc")
            .expect("reason recorded")
            .contains("readable file"));
    }

    /// A rendered frame must be able to say WHICH clips are missing from it.
    ///
    /// `blob:` is the live case: the old web-import path produces it, Rust cannot
    /// resolve it, the monitor goes black — and without this the diagnostic would
    /// report the frame as plain `native`, because a native frame genuinely was
    /// produced. The user sees black and is told it worked.
    #[test]
    fn unresolved_sources_reports_what_the_frame_is_missing() {
        let dir = std::env::temp_dir().join("octavius-preview-unresolved");
        std::fs::create_dir_all(&dir).unwrap();
        write_png(&dir.join("ok.png"), 4, 4, [0, 255, 0, 255]);

        let cache = MediaProviderCache::new(dir);
        let project = project_with(vec![
            clip_with_src("v1", "video", Some("blob:http://localhost/abc")),
            clip_with_src("v2", "video", Some("gone.mp4")),
            clip_with_src("i1", "image", Some("ok.png")),
        ]);

        cache.snapshot(&project);

        // Sorted, and only what actually failed — the resolvable image must not
        // be listed, or the readout would cry wolf on a working project.
        assert_eq!(
            cache.unresolved_sources(),
            vec![
                "blob:http://localhost/abc".to_string(),
                "gone.mp4".to_string()
            ]
        );

        // A project that needs nothing unresolvable reports nothing: the failure
        // map is pruned to the live project by `snapshot`.
        let clean = project_with(vec![clip_with_src("i1", "image", Some("ok.png"))]);
        cache.snapshot(&clean);
        assert!(
            cache.unresolved_sources().is_empty(),
            "a fully decodable project must not report missing media"
        );
    }

    /// Providers for sources the project dropped must be evicted, so the cache
    /// tracks the live project rather than growing without bound.
    #[test]
    fn removing_a_clip_evicts_its_provider_and_failure() {
        let cache = MediaProviderCache::new(PathBuf::from("."));
        let with_clip = project_with(vec![clip_with_src("v1", "video", Some("gone.mp4"))]);
        cache.snapshot(&with_clip);
        assert_eq!(cache.failed_count(), 1);

        let without = project_with(vec![]);
        cache.snapshot(&without);
        assert_eq!(cache.failed_count(), 0, "stale failure must be forgotten");
        assert_eq!(cache.provider_count(), 0);
    }

    /// A real, decodable file must produce a live provider — the whole point.
    /// Uses a PNG so the test needs no ffmpeg binary.
    #[test]
    fn a_real_image_source_produces_a_live_provider() {
        let dir = std::env::temp_dir().join("octavius-preview-provider");
        std::fs::create_dir_all(&dir).unwrap();
        let png = dir.join("frame.png");
        write_png(&png, 4, 4, [255, 0, 0, 255]);

        let cache = MediaProviderCache::new(dir.clone());
        let project = project_with(vec![clip_with_src("i1", "image", Some("frame.png"))]);

        let providers = cache.snapshot(&project);
        assert_eq!(
            cache.provider_count(),
            1,
            "the image must open exactly one cursor"
        );
        assert_eq!(cache.failed_count(), 0);
        let provider = providers
            .get(&ner_evaluation::provider_key_for("frame.png", "i1"))
            .expect("keyed by the clip's provider_key");
        assert_eq!(provider.dimensions(), (4, 4));
    }

    /// END-TO-END: a file on disk must reach the rendered frame.
    ///
    /// This is the regression test for the black-program-monitor defect. It
    /// renders the *same* project twice — once with the provider cache, once
    /// with an empty provider map — and asserts the pixels differ. The second
    /// render is the old behaviour (`render_monitor`'s hardcoded empty map), so
    /// this test fails against the code that produced the bug: if it ever
    /// passes with both renders identical, the provider is no longer reaching
    /// the renderer.
    ///
    /// The canvas is shrunk to the image's own size so the clip covers the
    /// frame exactly. A small image in the default 1080x1920 canvas would be
    /// sub-pixel once the frame is downscaled, and the test would then be
    /// measuring the scale, not the provider.
    #[test]
    fn a_real_file_reaches_the_rendered_frame() {
        const SIDE: u32 = 32;

        let dir = std::env::temp_dir().join("octavius-preview-render");
        std::fs::create_dir_all(&dir).unwrap();
        write_png(&dir.join("solid-red.png"), SIDE, SIDE, [255, 0, 0, 255]);

        let project = media_project_with_src("solid-red.png", "image", SIDE, SIDE);

        // 1) WITH providers — the fixed path.
        let cache = MediaProviderCache::new(dir.clone());
        let providers = cache.snapshot(&project);
        assert_eq!(cache.provider_count(), 1, "the file must open");
        let rendered = octavius_playback::scene::render_monitor_with_providers(
            &project, 500.0, SIDE, SIDE, &providers,
        )
        .expect("render");

        // 2) WITHOUT providers — the old, broken behaviour.
        let bare = octavius_playback::scene::render_monitor_with_providers(
            &project,
            500.0,
            SIDE,
            SIDE,
            &HashMap::new(),
        )
        .expect("render");

        assert_eq!((rendered.width, rendered.height), (SIDE, SIDE));
        assert_eq!(rendered.rgba.len(), (SIDE * SIDE * 4) as usize);

        // Mean red over the whole frame. Deliberately typed on `&[u8]` so this
        // test does not need `ner-renderer` as a direct dependency just to name
        // the frame type.
        let mean_red = |rgba: &[u8]| -> f64 {
            rgba.chunks_exact(4).map(|px| px[0] as f64).sum::<f64>() / (rgba.len() / 4) as f64
        };

        let with = mean_red(&rendered.rgba);
        let without = mean_red(&bare.rgba);

        assert!(
            with > 200.0,
            "the decoded image must paint the frame (mean red {with:.1}); \
             a low value means the provider never reached the renderer"
        );
        assert!(
            without < 50.0,
            "the provider-less render must stay on the black background \
             (mean red {without:.1}) — otherwise this test cannot detect the bug"
        );
        assert!(
            with > without + 150.0,
            "the two renders must differ: with={with:.1} without={without:.1}"
        );
    }

    /// A project whose single clip is a media clip on the cold-open video track,
    /// sourcing `src` relative to the provider cache's assets dir. The canvas is
    /// set to `width`x`height` so the clip fills the frame exactly.
    ///
    /// `clip_type` is the kebab-case serde tag (`"image"`, `"video"`).
    fn media_project_with_src(src: &str, clip_type: &str, width: u32, height: u32) -> Project {
        let mut project = octavius_core::model::create_empty_project("preview-render");
        for seq in project.sequences.values_mut() {
            seq.canvas = octavius_core::model::CanvasSize { width, height };
        }
        let track_id = project
            .sequences
            .values()
            .next()
            .and_then(|seq| {
                seq.track_ids.iter().find(|id| {
                    project
                        .tracks
                        .get(*id)
                        .is_some_and(|t| t.track_type == octavius_core::model::TrackType::Video)
                })
            })
            .cloned()
            .expect("cold-open V1 track");

        let value = serde_json::json!({
            "id": "c1",
            "type": clip_type,
            "trackId": track_id,
            "display": { "from": 0.0, "to": FIXTURE_MS },
            "trim": { "from": 0.0, "to": FIXTURE_MS },
            "details": { "src": src, "width": width, "height": height },
        });

        let clip: Clip = serde_json::from_value(value).expect("media clip fixture");
        project
            .tracks
            .get_mut(&track_id)
            .unwrap()
            .clip_ids
            .push("c1".to_string());
        project.clips.insert("c1".to_string(), clip);
        project
    }

    /// Classic two-clip cut from the ONE fixture video, with a linear centre-
    /// aligned 500ms `cross-dissolve` across the join at 1000ms (window
    /// 750..1250). A shows source media 0..1000; B is trimmed so its visible
    /// run starts at media 1500 — the two live frames inside the window are
    /// then genuinely different content from the same file, which is what lets
    /// a pixel assertion tell "blended" from "one source painted over the
    /// other". B's 1500ms trim head also gives the incoming side a real
    /// handle, the shape a user creates by trimming before overlapping.
    fn two_clip_dissolve_project() -> Project {
        let mut project = media_project_with_src(VIDEO_SRC, "video", FIXTURE_W, FIXTURE_H);
        let track_id = project
            .tracks
            .values()
            .find(|t| t.track_type == octavius_core::model::TrackType::Video)
            .expect("cold-open V1 track")
            .id
            .clone();
        // Replace the single full-length clip with the two-clip cut.
        project.tracks.get_mut(&track_id).unwrap().clip_ids.clear();
        project.clips.clear();
        for (id, display_from, display_to, trim_from) in [
            ("a", 0.0, 1000.0, 0.0),
            ("b", 1000.0, 2000.0, 1500.0),
        ] {
            let value = serde_json::json!({
                "id": id,
                "type": "video",
                "trackId": track_id,
                "display": { "from": display_from, "to": display_to },
                "trim": { "from": trim_from, "to": 2000.0 },
                "details": { "src": VIDEO_SRC, "width": FIXTURE_W, "height": FIXTURE_H },
            });
            let clip: Clip = serde_json::from_value(value).expect("media clip fixture");
            project
                .tracks
                .get_mut(&track_id)
                .unwrap()
                .clip_ids
                .push(id.to_string());
            project.clips.insert(id.to_string(), clip);
        }
        assert!(
            octavius_core::reducer::reduce(
                &mut project,
                octavius_core::commands::apply_transition(
                    "a",
                    Some("b".to_string()),
                    "cross-dissolve",
                    500.0,
                    HashMap::new(),
                    Some(TransitionAlignment::Center),
                    Some(TransitionEasing::Linear),
                    Some(false),
                    Some(TransitionPlacement::Between),
                ),
            ),
            "the half-second centre cross-dissolve must apply"
        );
        project
    }

    /// Mean luma (Rec. 709) over a frame, 0..255. Deliberately typed on `&[u8]`
    /// so this module does not need `ner-renderer` as a direct dependency just
    /// to name the frame type.
    fn mean_luma(rgba: &[u8]) -> f64 {
        rgba.chunks_exact(4)
            .map(|px| 0.2126 * px[0] as f64 + 0.7152 * px[1] as f64 + 0.0722 * px[2] as f64)
            .sum::<f64>()
            / (rgba.len() / 4) as f64
    }

    /// Minimal RGBA PNG writer (no compression dependency): one stored deflate
    /// block wrapping the raw scanlines.
    fn write_png(path: &Path, w: u32, h: u32, rgba: [u8; 4]) {
        let mut bytes: Vec<u8> = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&w.to_be_bytes());
        ihdr.extend_from_slice(&h.to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
        push_chunk(&mut bytes, b"IHDR", &ihdr);

        // One scanline = filter byte (0 = None) + w RGBA pixels; the image is a
        // solid colour, so every scanline is identical and built once.
        let mut scanline: Vec<u8> = Vec::with_capacity(1 + (w * 4) as usize);
        scanline.push(0);
        for _ in 0..w {
            scanline.extend_from_slice(&rgba);
        }
        let mut raw: Vec<u8> = Vec::with_capacity(h as usize * scanline.len());
        for _ in 0..h {
            raw.extend_from_slice(&scanline);
        }
        let mut zlib: Vec<u8> = vec![0x78, 0x01];
        let len = raw.len() as u16;
        zlib.push(0x01);
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(&raw);
        zlib.extend_from_slice(&adler32(&raw).to_be_bytes());
        push_chunk(&mut bytes, b"IDAT", &zlib);
        push_chunk(&mut bytes, b"IEND", &[]);

        std::fs::write(path, bytes).unwrap();
    }

    fn push_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let mut crc = Crc32::new();
        crc.update(kind);
        crc.update(data);
        out.extend_from_slice(&crc.finish().to_be_bytes());
    }

    fn adler32(data: &[u8]) -> u32 {
        let (mut a, mut b) = (1u32, 0u32);
        for &byte in data {
            a = (a + byte as u32) % 65521;
            b = (b + a) % 65521;
        }
        (b << 16) | a
    }

    // ── Project-scoped asset resolution ───────────────────────────────────

    /// A disposable root for the project-scope tests. Unique per call, so two
    /// tests never share a project directory.
    fn scope_test_root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "octavius-scope-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).expect("create scope root");
        root
    }

    /// One project's asset storage: `<root>/project-<id>/assets`, the layout
    /// `project_assets_dir` produces.
    fn project_assets_dir_for(root: &Path, project_id: &str) -> PathBuf {
        let dir = root.join(format!("project-{project_id}")).join("assets");
        std::fs::create_dir_all(&dir).expect("create project assets dir");
        dir
    }

    /// A project with the given id, registered assets and clips.
    fn project_with_assets(
        id: &str,
        assets: Vec<MediaAsset>,
        clips: Vec<(String, Clip)>,
    ) -> Project {
        let mut project = octavius_core::model::create_empty_project(id);
        project.id = id.to_string();
        project.media_assets = assets;
        project.clips = clips.into_iter().collect();
        project
    }

    /// A registered media asset pointing at one stored file.
    fn media_asset(id: &str, native_path: &Path) -> MediaAsset {
        MediaAsset {
            id: id.to_string(),
            name: "clip.png".to_string(),
            kind: "image".to_string(),
            duration: None,
            width: None,
            height: None,
            fps: None,
            probe: None,
            persist_status: None,
            asset_ref: None,
            decode_strategy: None,
            native_path: Some(native_path.to_string_lossy().into_owned()),
            source_url: None,
            provenance: None,
        }
    }

    /// A media clip that may name a project asset and/or store a native path.
    fn clip_with_asset(
        id: &str,
        asset_id: Option<&str>,
        src: &str,
        native_path: Option<&str>,
    ) -> (String, Clip) {
        let mut details = serde_json::Map::new();
        details.insert("src".to_string(), serde_json::Value::String(src.to_string()));
        if let Some(native_path) = native_path {
            details.insert(
                "nativePath".to_string(),
                serde_json::Value::String(native_path.to_string()),
            );
        }
        let mut value = serde_json::json!({
            "id": id,
            "type": "image",
            "trackId": "t1",
            "display": { "from": 0.0, "to": 1000.0 },
            "trim": { "from": 0.0, "to": 1000.0 },
        });
        value["details"] = serde_json::Value::Object(details);
        if let Some(asset_id) = asset_id {
            value["assetId"] = serde_json::Value::String(asset_id.to_string());
        }
        (
            id.to_string(),
            serde_json::from_value(value).expect("clip fixture"),
        )
    }

    /// TWO PROJECTS, ONE PHYSICAL MEDIA. The same media stored in each
    /// project's own assets dir under its OWN asset record.
    ///
    /// Resolving a clip must answer with the record of the project being
    /// edited — never with the other project's file, and never with a file
    /// chosen by NAME.
    #[test]
    fn each_project_resolves_its_own_record_for_the_same_physical_media() {
        let root = scope_test_root("own-record");
        let dir_a = project_assets_dir_for(&root, "project-a");
        let dir_b = project_assets_dir_for(&root, "project-b");

        // The same media (same name, same content) stored by both projects.
        let media_a = dir_a.join("clip.png");
        let media_b = dir_b.join("clip.png");
        write_png(&media_a, 4, 4, [255, 0, 0, 255]);
        write_png(&media_b, 4, 4, [255, 0, 0, 255]);

        let clip_a = clip_with_asset(
            "c1",
            Some("asset-a"),
            &media_a.to_string_lossy(),
            Some(&media_a.to_string_lossy()),
        );
        let clip_b = clip_with_asset(
            "c1",
            Some("asset-b"),
            &media_b.to_string_lossy(),
            Some(&media_b.to_string_lossy()),
        );
        let project_a = project_with_assets("project-a", vec![media_asset("asset-a", &media_a)], vec![clip_a]);
        let project_b = project_with_assets("project-b", vec![media_asset("asset-b", &media_b)], vec![clip_b]);

        let resolved_a = resolve_clip_asset_in_project(
            &project_a,
            &project_a.clips["c1"],
            &dir_a,
        )
        .expect("clip A must resolve inside project A");
        let resolved_b = resolve_clip_asset_in_project(
            &project_b,
            &project_b.clips["c1"],
            &dir_b,
        )
        .expect("clip B must resolve inside project B");

        assert_eq!(resolved_a, media_a, "project A resolves to project A's file");
        assert_eq!(resolved_b, media_b, "project B resolves to project B's file");
        assert_ne!(
            resolved_a, resolved_b,
            "each project must answer with its OWN record, never the other's file"
        );
    }

    /// A clip whose stored path points into ANOTHER project is REFUSED, and
    /// the same-named file inside the active project is NOT substituted for
    /// it. The substitution is the defect: it made a waveform show (or omit)
    /// audio for a file the mixer was not playing.
    #[test]
    fn a_path_pointing_into_another_project_is_refused_not_substituted() {
        let root = scope_test_root("foreign-path");
        let dir_a = project_assets_dir_for(&root, "project-a");
        let dir_b = project_assets_dir_for(&root, "project-b");

        let media_a = dir_a.join("clip.png");
        write_png(&media_a, 4, 4, [255, 0, 0, 255]);
        // The SAME NAME inside the active project — the file the old code
        // silently substituted.
        let media_b = dir_b.join("clip.png");
        write_png(&media_b, 8, 8, [0, 255, 0, 255]);
        assert!(
            media_b.is_file(),
            "the file the old code would have substituted must exist, or this \
             test cannot detect the substitution"
        );

        let clip = clip_with_asset(
            "c1",
            None,
            &media_a.to_string_lossy(),
            Some(&media_a.to_string_lossy()),
        );
        let project_b = project_with_assets("project-b", vec![], vec![clip]);

        let error = resolve_clip_asset_in_project(&project_b, &project_b.clips["c1"], &dir_b)
            .expect_err("a path from another project must be refused");
        match &error {
            AssetResolutionError::AssetPathMismatch {
                clip_id,
                asset_id,
                path,
                ..
            } => {
                assert_eq!(clip_id, "c1", "the refusal must name the clip");
                assert_eq!(asset_id, NO_ASSET_ID);
                assert_eq!(path, "clip.png", "only the file NAME may travel");
            }
            other => panic!("expected AssetPathMismatch, got {other:?}"),
        }
        let message = error.to_string();
        assert!(
            !message.contains(&media_a.to_string_lossy().to_string()),
            "the refusal must not carry the foreign path: {message}"
        );
        assert!(
            !message.contains(&dir_b.to_string_lossy().to_string()),
            "the refusal must not carry the assets dir path: {message}"
        );
    }

    /// A clip that names an asset this project does not know is refused with
    /// the asset id and the project id — the asset belongs to another
    /// project, and opening it here would be exactly the defect.
    #[test]
    fn an_asset_id_that_is_not_registered_in_the_active_project_is_refused() {
        let root = scope_test_root("unregistered-asset");
        let dir_a = project_assets_dir_for(&root, "project-a");
        let dir_b = project_assets_dir_for(&root, "project-b");

        let media_a = dir_a.join("clip.png");
        write_png(&media_a, 4, 4, [255, 0, 0, 255]);

        // The clip names project A's asset; project B is the active one.
        let clip = clip_with_asset(
            "c1",
            Some("asset-a"),
            &media_a.to_string_lossy(),
            Some(&media_a.to_string_lossy()),
        );
        let project_b = project_with_assets("project-b", vec![], vec![clip]);

        let error = resolve_clip_asset_in_project(&project_b, &project_b.clips["c1"], &dir_b)
            .expect_err("an asset from another project must be refused");
        match error {
            AssetResolutionError::AssetNotFoundInProject {
                clip_id,
                asset_id,
                project_id,
            } => {
                assert_eq!(clip_id, "c1");
                assert_eq!(asset_id, "asset-a");
                assert_eq!(project_id, "project-b");
            }
            other => panic!("expected AssetNotFoundInProject, got {other:?}"),
        }
    }

    /// A path that escapes the project's assets dir altogether is refused.
    #[test]
    fn a_path_escaping_the_project_assets_dir_is_refused() {
        let root = scope_test_root("escaping-path");
        let dir_b = project_assets_dir_for(&root, "project-b");

        // Outside every project: the read path must never become an arbitrary
        // file reader.
        let outside = root.join("outside.png");
        write_png(&outside, 4, 4, [255, 0, 0, 255]);

        let clip = clip_with_asset(
            "c1",
            None,
            &outside.to_string_lossy(),
            Some(&outside.to_string_lossy()),
        );
        let project_b = project_with_assets("project-b", vec![], vec![clip]);

        let error = resolve_clip_asset_in_project(&project_b, &project_b.clips["c1"], &dir_b)
            .expect_err("a path outside the assets dir must be refused");
        assert!(
            matches!(error, AssetResolutionError::AssetPathMismatch { .. }),
            "expected AssetPathMismatch, got {error:?}"
        );
    }

    /// THE WAVEFORM DEFECT. The webview asks for a clip's audio by the
    /// `nativePath` the clip stores. When that path points into another
    /// project, the old code quietly served "the same file NAME inside the
    /// current assets dir" — a file the mixer was not playing. The refusal
    /// must be explicit, and the same-named file must NOT be served.
    #[test]
    fn the_waveform_path_is_never_replaced_by_a_same_named_file_in_the_current_project() {
        let root = scope_test_root("waveform-scope");
        let dir_a = project_assets_dir_for(&root, "project-a");
        let dir_b = project_assets_dir_for(&root, "project-b");

        let media_a = dir_a.join("clip.wav");
        std::fs::write(&media_a, b"RIFF").expect("write decoy");
        // The same name inside the active project: the substitution the old
        // code performed.
        let media_b = dir_b.join("clip.wav");
        std::fs::write(&media_b, b"RIFF-other").expect("write decoy");

        let clip = clip_with_asset(
            "c1",
            None,
            &media_a.to_string_lossy(),
            Some(&media_a.to_string_lossy()),
        );
        let project_b = project_with_assets("project-b", vec![], vec![clip]);

        let error = resolve_waveform_asset_path(
            &project_b,
            &media_a.to_string_lossy(),
            &dir_b,
        )
        .expect_err("a waveform path from another project must be refused");
        match &error {
            AssetResolutionError::AssetPathMismatch { clip_id, path, .. } => {
                assert_eq!(clip_id, "c1", "the refusal must name the clip");
                assert_eq!(path, "clip.wav", "only the file NAME may travel");
            }
            other => panic!("expected AssetPathMismatch, got {other:?}"),
        }
        assert!(
            !error.to_string().contains(&media_b.to_string_lossy().to_string()),
            "the refusal must not point at the substituted file: {error}"
        );

        // And the file that DOES belong to this project is still readable.
        let inside = resolve_waveform_asset_path(&project_b, &media_b.to_string_lossy(), &dir_b)
            .expect("this project's own file must still resolve");
        assert_eq!(inside, media_b.canonicalize().expect("canonical"));
    }

    /// The provider path must not open another project's file either. The
    /// decoy is a real, decodable PNG, so a pass here cannot be an accident
    /// of the file being unreadable.
    #[test]
    fn a_clip_pointing_at_another_project_is_not_opened_by_the_provider_cache() {
        let root = scope_test_root("provider-scope");
        let dir_a = project_assets_dir_for(&root, "project-a");
        let dir_b = project_assets_dir_for(&root, "project-b");

        let media_a = dir_a.join("clip.png");
        write_png(&media_a, 4, 4, [255, 0, 0, 255]);

        let clip = clip_with_asset(
            "c1",
            None,
            &media_a.to_string_lossy(),
            Some(&media_a.to_string_lossy()),
        );
        let project_b = project_with_assets("project-b", vec![], vec![clip]);

        let cache = MediaProviderCache::new(dir_b.clone());
        let providers = cache.snapshot(&project_b);

        assert!(
            providers.is_empty(),
            "another project's file must not be opened: {:?}",
            providers.keys().collect::<Vec<_>>()
        );
        assert_eq!(cache.failed_count(), 1, "the refusal must be recorded once");
        let reason = cache
            .failure_reason(&media_a.to_string_lossy())
            .expect("the refusal must be attributable");
        assert!(
            reason.contains("project-b"),
            "the refusal must name the active project: {reason}"
        );
    }

    /// The project's OWN record wins over the clip's stale absolute path. A
    /// duplicated project keeps the old `nativePath` on its clips, and the
    /// record is what says which file this project means.
    ///
    /// The two files have different sizes, so the decoded dimensions prove
    /// WHICH file was opened.
    #[test]
    fn a_registered_asset_is_opened_from_the_projects_own_record() {
        let root = scope_test_root("record-wins");
        let dir_a = project_assets_dir_for(&root, "project-a");
        let dir_b = project_assets_dir_for(&root, "project-b");

        let media_a = dir_a.join("clip.png");
        write_png(&media_a, 4, 4, [255, 0, 0, 255]);
        let media_b = dir_b.join("clip.png");
        write_png(&media_b, 8, 8, [0, 255, 0, 255]);

        // The clip still carries project A's absolute path, but names the
        // asset this project registered.
        let clip = clip_with_asset(
            "c1",
            Some("asset-b"),
            &media_a.to_string_lossy(),
            Some(&media_a.to_string_lossy()),
        );
        let project_b = project_with_assets(
            "project-b",
            vec![media_asset("asset-b", &media_b)],
            vec![clip],
        );

        let cache = MediaProviderCache::new(dir_b.clone());
        let providers = cache.snapshot(&project_b);
        assert_eq!(cache.failed_count(), 0, "the project's own record must open");

        let key = ner_evaluation::provider_key_for(&media_a.to_string_lossy(), "c1");
        let provider = providers
            .get(&key)
            .expect("the provider must be keyed by the clip's provider_key");
        assert_eq!(
            provider.dimensions(),
            (8, 8),
            "the project's OWN file must be decoded, not the clip's stale path"
        );
    }

    /// A LOST ASSET RECORD MUST NOT BRICK A CLIP WHOSE FILE IS STILL HERE.
    ///
    /// The registry lost the row — a restore that dropped it, a re-import
    /// under a new id, a project swap — but the clip still names a file that
    /// lives INSIDE this project's assets dir. The scope rule is a
    /// containment check, so that file IS this project's file and the clip can
    /// be served from it. Refusing here produced a blank frame with a
    /// "clip not shown" badge while the file sat untouched in the project.
    #[test]
    fn a_clip_whose_asset_record_was_lost_still_resolves_through_its_project_owned_path() {
        let root = scope_test_root("lost-record");
        let dir = project_assets_dir_for(&root, "project-a");

        let media = dir.join("clip.png");
        write_png(&media, 4, 4, [255, 0, 0, 255]);

        // The clip names an asset the project does NOT have, and stores the
        // project-owned path as its own native path.
        let clip = clip_with_asset(
            "c1",
            Some("asset-that-was-lost"),
            &media.to_string_lossy(),
            Some(&media.to_string_lossy()),
        );
        let project = project_with_assets("project-a", vec![], vec![clip]);

        let resolved = resolve_clip_asset_in_project(&project, &project.clips["c1"], &dir)
            .expect("a clip whose file is inside the project must still resolve");
        assert_eq!(
            resolved,
            media.canonicalize().expect("canonical"),
            "the resolution must be the project's OWN file"
        );
    }

    /// The repair is a REPAIR, not a hole in the scope rule: a clip whose
    /// asset record is lost AND whose path points into another project is
    /// still refused. The cross-project guarantee is untouched.
    #[test]
    fn a_lost_asset_record_does_not_unlock_a_foreign_path() {
        let root = scope_test_root("lost-record-foreign");
        let dir_a = project_assets_dir_for(&root, "project-a");
        let dir_b = project_assets_dir_for(&root, "project-b");

        let media_b = dir_b.join("clip.png");
        write_png(&media_b, 4, 4, [255, 0, 0, 255]);

        let clip = clip_with_asset(
            "c1",
            Some("asset-that-was-lost"),
            &media_b.to_string_lossy(),
            Some(&media_b.to_string_lossy()),
        );
        let project = project_with_assets("project-a", vec![], vec![clip]);

        let error = resolve_clip_asset_in_project(&project, &project.clips["c1"], &dir_a)
            .expect_err("a foreign path must stay refused");
        assert!(
            matches!(error, AssetResolutionError::AssetNotFoundInProject { .. }),
            "the refusal must stay the project-scoped one, got: {error}"
        );
    }

    /// A clip whose asset record was lost and which stores NO path at all
    /// cannot be repaired: there is nothing to open. It must still be
    /// refused, loudly, rather than silently resolved to a same-named file.
    #[test]
    fn a_lost_asset_record_with_no_path_at_all_is_refused() {
        let root = scope_test_root("lost-record-no-path");
        let dir = project_assets_dir_for(&root, "project-a");

        let clip = clip_with_asset("c1", Some("asset-that-was-lost"), "", None);
        let project = project_with_assets("project-a", vec![], vec![clip]);

        let error = resolve_clip_asset_in_project(&project, &project.clips["c1"], &dir)
            .expect_err("with nothing to open the clip must be refused");
        assert!(
            matches!(error, AssetResolutionError::AssetNotFoundInProject { .. }),
            "the refusal must name the missing record, got: {error}"
        );
    }

    /// THE REPAIR REPORT IS RATE-LIMITED, NOT SUPPRESSED.
    ///
    /// The repair path runs on every render request, so an unconditional
    /// warning turns one stale registry entry into a terminal flood. The
    /// report stands for a minute per (project, clip, asset) — and a clip
    /// that is fixed and then broken again still says so afterwards.
    #[test]
    fn a_missing_asset_record_is_reported_once_per_minute_not_never() {
        // The FIRST report for a condition is not a repeat.
        assert!(
            !repair_reported_recently("project-a", "clip-1", "asset-1"),
            "the first report of a missing record must not be suppressed"
        );
        // The SAME condition is a repeat right after.
        assert!(
            repair_reported_recently("project-a", "clip-1", "asset-1"),
            "the same missing record must not be reported again immediately"
        );
        // A DIFFERENT clip is a different condition.
        assert!(
            !repair_reported_recently("project-a", "clip-2", "asset-1"),
            "a different clip must get its own report"
        );
        // A DIFFERENT asset id is a different condition.
        assert!(
            !repair_reported_recently("project-a", "clip-1", "asset-2"),
            "a different asset id must get its own report"
        );
        // A DIFFERENT project is a different condition.
        assert!(
            !repair_reported_recently("project-b", "clip-1", "asset-1"),
            "a different project must get its own report"
        );
    }

    /// THE PASS CONDITION: AN APPLIED EFFECT MUST REACH THE NATIVE RENDER
    /// GRAPH AND CHANGE THE PRESENTED PIXELS.
    ///
    /// The chain under test:
    ///
    ///     reducer (ApplyEffect)
    ///       -> project.clips[].applied_effects
    ///       -> project_to_state -> snapshot_effects
    ///       -> ner-evaluation -> EvaluatedClip.effects
    ///       -> RenderGraphBuilder -> an EffectStack node
    ///       -> the GPU executor -> the presented pixels
    ///
    /// Every link is tested SOMEWHERE (the reducer in octavius-core, the
    /// evaluation in octavius-playback, the builder in ner-render-graph).
    /// This is the ONE test that proves they are CONNECTED. A clip whose
    /// effect the UI reports as applied while the Program Monitor renders the
    /// un-effected frame is invisible to a per-link test -- and it is the
    /// exact shape of the "the effect is on, nothing changes" report.
    ///
    /// The effect is applied through the REAL reducer, so this is the same
    /// path a dispatched APPLY_EFFECT command takes on its way into Rust.
    #[test]
    fn an_applied_effect_reaches_the_graph_and_changes_the_pixels() {
        const SIDE: u32 = 32;

        let dir = std::env::temp_dir().join("octavius-preview-effect");
        std::fs::create_dir_all(&dir).unwrap();
        write_png(&dir.join("solid-red.png"), SIDE, SIDE, [255, 0, 0, 255]);

        let mut project = media_project_with_src("solid-red.png", "image", SIDE, SIDE);
        let cache = MediaProviderCache::new(dir.clone());
        let providers = cache.snapshot(&project);

        // Mean red over the whole frame. Typed on &[u8] so this test does
        // not need a renderer type by name.
        let mean_red = |rgba: &[u8]| -> f64 {
            rgba.chunks_exact(4).map(|px| px[0] as f64).sum::<f64>() / (rgba.len() / 4) as f64
        };

        // BEFORE: a solid red frame.
        let before = octavius_playback::scene::render_monitor_with_providers(
            &project, 500.0, SIDE, SIDE, &providers,
        )
        .expect("render");
        let red_before = mean_red(&before.rgba);
        assert!(
            red_before > 200.0,
            "the fixture must paint solid red first (mean red {red_before:.1})"
        );

        // APPLY: through the real reducer, the same path the dispatched
        // command takes.
        let applied = octavius_core::reducer::reduce(
            &mut project,
            octavius_core::commands::EditorCommand::ApplyEffect {
                clipId: "c1".to_string(),
                effect: octavius_core::model::AppliedEffect {
                    id: "fx-invert".to_string(),
                    kind: "invert".to_string(),
                    params: serde_json::json!({ "amount": 1.0 }),
                    enabled: true,
                },
            },
        );
        assert!(applied, "the reducer must accept the effect");
        assert_eq!(
            project.clips["c1"].applied_effects.len(),
            1,
            "the effect must be ON THE CLIP: a clip whose effect list is empty \
             renders un-effected no matter what the graph builder does"
        );

        // AFTER: inverted red is cyan, so the RED channel must collapse.
        let after = octavius_playback::scene::render_monitor_with_providers(
            &project, 500.0, SIDE, SIDE, &providers,
        )
        .expect("render");
        let red_after = mean_red(&after.rgba);
        assert!(
            red_after < 80.0,
            "the applied effect must REACH THE PIXELS: red was {red_before:.1} and is {red_after:.1}. \
             A graph with no EffectStack node -- or an effect the executor skipped -- leaves the \
             frame untouched, and that is the 'the UI says the effect is on, the monitor shows \
             nothing' defect"
        );
    }

    struct Crc32(u32);
    impl Crc32 {
        fn new() -> Self {
            Crc32(0xFFFF_FFFF)
        }
        fn update(&mut self, data: &[u8]) {
            for &b in data {
                self.0 ^= b as u32;
                for _ in 0..8 {
                    let mask = (self.0 & 1).wrapping_neg();
                    self.0 = (self.0 >> 1) ^ (0xEDB8_8320 & mask);
                }
            }
        }
        fn finish(self) -> u32 {
            self.0 ^ 0xFFFF_FFFF
        }
    }
}
