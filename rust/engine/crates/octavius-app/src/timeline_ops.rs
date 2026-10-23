//! N4 timeline interaction operations — TS-EXACT behavior behind native emitters.
//!
//! TS authorities (`video-editor/src/features/editor/`):
//! - `timeline/timeline.tsx` — click/select/razor/drag/trim/copy/paste/cut/
//!   group/merge menubar paths, empty-click seek+clear, transition bridge
//! - `timeline/selection-manager.ts` — startDrag→select, endDrag→moveClip
//!   commit (`max(0, from + dx/pxPerMs)`), shift-toggle multi-select
//! - `engine/subsystems/snap-engine.ts` — Premiere-style magnetic snap,
//!   collision clamp, hysteresis lock, legacy snap (ported below; the TS
//!   singleton read `engineStore` internally, so state is passed explicitly)
//! - `timeline/clip-clipboard.ts` — deep-copy buffer (lives on [`Store`])
//! - `timeline/new-track-drop-resolver.ts` — lane layout/group math (feeds
//!   the Slint lane projection in `timeline_view`, not this module)
//! - `timeline/markers` (`panels/timeline-markers.tsx`) — add/drag/edit/
//!   delete/next-prev/clear + header `I/O` marks
//! - `hooks/use-shortcuts.ts` + toolbars — Delete, `C` razor/split, `M`,
//!   `+/-` zoom, Shift+Delete ripple
//!
//! TTR status: `tr.cmd --check` was attempted on `new-track-drop-resolver.ts`,
//! `scroll-sync.ts`, `clip-clipboard.ts`, `time-scale.ts` — every file fails
//! with `Unsupported ExportNamedDeclaration` (clip-clipboard additionally with
//! the cross-module import rule). The dialect cannot lower ES module exports
//! at all, so these are minimal semantic ports below, tested against the TS
//! rules they encode. No JSX is translated: behavior only.
//!
//! Every function here ends in [`EditorCommand`]s through [`Store::dispatch`]
//! — emitters never touch the reducer directly and never duplicate it.


pub mod snapping;
pub mod clips;
pub mod shapes;
pub mod markers;
pub mod tracks;
pub mod drop;

#[cfg(test)]
mod tests;

pub use snapping::*;
pub use clips::*;
pub use shapes::*;
pub use markers::*;
pub use tracks::*;
pub use drop::*;
