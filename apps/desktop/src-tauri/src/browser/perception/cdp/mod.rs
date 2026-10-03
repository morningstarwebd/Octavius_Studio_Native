//! CDP -> PageModel adapter: raw DevTools payloads in, typed [`PageModel`] out.
//!
//! Split by responsibility rather than kept as one parser:
//!
//! - [`ax_extract`] - hardened `Accessibility.getFullAXTree` parsing
//! - [`ax`] - semantic meaning: elements, entities, credentials, actions
//! - [`dom`] - document structure, frames, and the input facts AX cannot supply
//! - [`correlation`] - the narrow AX/DOM join
//! - [`geometry`] - current position, resolved fresh before actuation
//! - [`navigation`] - page identity, type, authentication, scroll
//! - [`observe`] - composition root: one observation to one `PageModel`
//!
//! CDP identifiers (`nodeId`, `backendDOMNodeId`, `frameId`, `loaderId`) are
//! internal correlation keys. They stop at this module: the agent-facing model
//! addresses elements only by `PageRef`.

pub mod ax;
pub mod ax_extract;
pub mod correlation;
pub mod dom;
pub mod geometry;
pub mod navigation;
pub mod outcome;
pub mod observe;