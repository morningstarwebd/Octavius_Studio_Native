//! Root integration test runner for merge test suites (§20.3, §20.4).

#[path = "merge/presence_matrix.rs"]
mod presence_matrix;

#[path = "merge/ordering.rs"]
mod ordering;

#[path = "merge/resolution.rs"]
mod resolution;

#[path = "merge/merge_base.rs"]
mod merge_base;

#[path = "merge/entity_merge.rs"]
mod entity_merge;

#[path = "merge/media_marker.rs"]
mod media_marker;

#[path = "merge/accumulation.rs"]
mod accumulation;

#[path = "merge/opaque_fail_closed.rs"]
mod opaque_fail_closed;
