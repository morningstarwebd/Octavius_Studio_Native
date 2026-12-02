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


pub mod cache;
pub mod slots;
pub mod resolution;
pub mod vendor_formats;

#[cfg(test)]
mod tests;

pub use cache::*;
pub use slots::*;
pub use resolution::*;
pub use vendor_formats::*;
