//! `caption` schemas — Phase 3, Item 9 (Captions).
//!
//! `Project.captions` is a keyed map of opaque caption records
//! (`HashMap<String, serde_json::Value>`) surfaced by the web engine
//! (`engine-core/types.ts: captions: Record<string, unknown>`) and the
//! reference fixture (`fixtures.rs: cap-1` → `{id, startMs, endMs, text,
//! style{…}}`). Time is clip-absolute milliseconds (f64), exactly like
//! `clip.display`; no rational/sample conversion is defined for captions.
//!
//! Word-level data (including English / Hindi / Hinglish cues produced by the
//! native recordly caption engine) is preserved verbatim through serialization
//! and merging — words are JSON values, never parsed away. Under concurrent
//! same-cue edits on both branches the keyed-map presence merge fails closed
//! (typed `ScalarDivergence`), by design; fine-grained word-union merging is
//! NOT implemented and would be a separate, explicit product decision.
//!
//! `clip.details.recordly.captions` (Recordly screen-recording payload cues,
//! word timings, speakers, settings) rides the clip details bag presence-merge
//! — it is NOT owned here and must survive byte-identically through
//! save → branch → merge → restore → reopen.

use super::property::*;

pub static CAPTION_SCHEMA: &[PropertySchema] = &[
    PropertySchema {
        path: "project.captions",
        value_type: ValueType::Opaque,
        unit: Unit::Milliseconds,
        temporal: None,
        collection_kind: Some(CollectionKind::KeyedMap),
        merge_policy: MergePolicy::Structural,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::EntityId,
        transient: false,
        since_schema: 2,
    },
];
