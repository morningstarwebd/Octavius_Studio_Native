//! The unified preview-render pipeline (shell side).
//!
//! Layout:
//!
//! * `isolate.rs` — the bake isolation boundary: chunk projection with real
//!   asset fingerprints, the once-per-chunk snapshot clones, the job-scoped
//!   cancel flag rules.
//! * `service.rs` — the orchestrator (`PreviewRenderService` on AppState):
//!   profile context, queue, store handle, two workers, the status
//!   broadcaster; `sync_context` + `rebuild_table` (the green-bar
//!   authority).
//! * `worker.rs` — the bake worker: render → encode → validate → commit,
//!   with the commit-only-if-current gate.
//! * `reader.rs` — the reader worker: validated segments → pixels → the
//!   SAME `PreviewRing` the live worker publishes into, stamped with the
//!   CURRENT generation/revision.
//! * `resolver.rs` — the ONE function both delivery channels use to answer
//!   "cached or live".
//! * `status.rs` — the coalesced status event stream (~8 Hz, terminal
//!   states bypass).
//! * `commands.rs` — the five Tauri commands the UI is allowed to call.

pub mod commands;
pub mod isolate;
pub mod keydiff;
pub mod reader;
pub mod resolver;
pub mod service;
pub mod status;
pub mod still;
pub mod worker;

// The bridge surface lib.rs registers.
pub use commands::{
    octavius_preview_render_cancel, octavius_preview_render_clear,
    octavius_preview_render_generate, octavius_preview_render_set_enabled,
    octavius_preview_render_status,
};
pub use service::{PreviewRenderHolder, PreviewRenderService};

/// The cache-root contract: everything lives under
/// `<LOCALAPPDATA>/OctaviusStudio/cache/preview-render/v1/`.
pub use commands::default_cache_root;

/// The status event name, re-exported for the lib.rs allowlist wiring.
pub use status::STATUS_EVENT;
