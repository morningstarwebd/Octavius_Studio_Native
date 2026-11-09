//! `audio` clip-local fade schemas — Phase 3, Item 8 (Audio).
//!
//! Fades persist in `clip.details` as flat scalar keys written by the web UI
//! and the native app (`octavius-app::audio_ops` — `details.fadeInMs`,
//! `details.fadeOutMs`). They are clip-local milliseconds relative to the
//! clip's local time origin (0 = clip start), f64, matching `clip.display` /
//! `clip.trim`. The rational `SequenceTimebase` applies to frame-rate/timebase
//! math only; no sample positions or sample rate are persisted in the project
//! model, and fades are NOT stored as samples. Any sample-domain conversion
//! is a renderer concern, not a persistence one.
//!
//! Unit notes: `Unit::Milliseconds`, `TimeDomain::ClipLocal`,
//! `TemporalKind::Duration`. Non-finite or negative values are corruption and
//! block publication (Error); fades longer than the clip render as clamped
//! ramps and are advisory only (Warning).

use super::property::*;

pub static AUDIO_SCHEMA: &[PropertySchema] = &[
    PropertySchema {
        path: "clip.details.fadeInMs",
        value_type: ValueType::Number,
        unit: Unit::Milliseconds,
        temporal: Some(TemporalSemantics {
            kind: TemporalKind::Duration,
            domain: TimeDomain::ClipLocal,
            unit: Unit::Milliseconds,
        }),
        collection_kind: None,
        merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None,
        transient: false,
        since_schema: 2,
    },
    PropertySchema {
        path: "clip.details.fadeOutMs",
        value_type: ValueType::Number,
        unit: Unit::Milliseconds,
        temporal: Some(TemporalSemantics {
            kind: TemporalKind::Duration,
            domain: TimeDomain::ClipLocal,
            unit: Unit::Milliseconds,
        }),
        collection_kind: None,
        merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None,
        transient: false,
        since_schema: 2,
    },
];
