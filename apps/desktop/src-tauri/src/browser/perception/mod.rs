//! The typed perception boundary (Phase 5, C24-C25).
//!
//! - [`model`] is the `PageModel` v2: the worker's JSON, typed.
//! - [`cache`] is the per-tab ring of recent models, which is the diff base and
//!   the source of truth for `requiresFreshObservation`.
//! - [`policy`] is the outer fence: level and intent validation, ownership,
//!   credential refusals, budget caps, and delegation to the keyboard and
//!   upload policies.
//! - [`cdp`] translates raw CDP payloads into [`model`].

pub mod cache;
pub mod cdp;
pub mod model;
pub mod policy;