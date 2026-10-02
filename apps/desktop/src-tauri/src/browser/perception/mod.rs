//! The typed perception boundary (Phase 5, C24-C25).
//!
//! - [`model`] is the `PageModel` v2: the worker's JSON, typed.
//! - [`cache`] is the per-tab ring of recent models, which is the diff base and
//!   the source of truth for `requiresFreshObservation`.
//! - [`policy`] is the outer fence: level and intent validation, ownership,
//!   credential refusals, budget caps, and delegation to the keyboard and upload
//!   policies.
//!
//! Rust is the outer fence and the worker's copy of every rule is defence in
//! depth. The two copies are asserted equal by
//! `services/browser-agent-runtime/test/actions-act-chords.test.mjs`, which parses
//! `chord_policy.rs` and compares it against the worker's lists.

pub mod cache;
pub mod model;
pub mod policy;
