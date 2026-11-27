//! Offline clipping pipeline for Octavius Studio.
//!
//! This crate is the native replacement for Trimora's Python pipeline. It is
//! pure computation: the shell supplies transcript sentences from
//! `octavius-captions`, calls [`pipeline::run`], renders the returned ranges
//! with the bundled ffmpeg, and persists the set through [`store::ClipSetStore`].
//! No HTTP server, Python runtime, API key, webhook or network call exists here.

pub(crate) mod blueprint;
pub mod candidates;
pub mod composer;
pub mod config;
pub mod embed;
pub mod features;
pub mod pipeline;
pub mod ranking;
pub(crate) mod ranking_stage;
pub mod render;
pub mod segment;
pub mod semantic;
pub mod store;
pub mod story;
pub mod timebase;
pub mod types;
pub mod v101;

pub use config::PREVIEW_TOP_K;
pub use pipeline::{finalize, run, ClippingOutcome, PipelineInput};
pub use ranking::{rank, rank_default, EliminatedClip, RankingResult};
pub use render::{render_all, render_args, render_one, validate_ranges};
pub use store::ClipSetStore;
pub use types::{
    AtomicSegment, ClipCandidate, ClipSet, ClippingError, ClippingStatus, Phase, ProgressEvent,
    Result, SegmentFeature, SegmentKind, SemanticSummary, StorySummary, TimedSentence, TimedWord,
};
