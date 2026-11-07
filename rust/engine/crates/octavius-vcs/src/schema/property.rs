//! Property schema types conforming to §5 and §C1/C3 of VCS Production Architecture.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ValueType {
    Number,
    Integer,
    Bool,
    String,
    Enum,
    Color,
    Vector2,
    Vector3,
    Vector4,
    MaskPoint,
    Curve,
    FrameStamp,
    Tick,
    Reference,
    Opaque,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Unit {
    Pixels,
    Percent,
    Decibels,
    Milliseconds,
    Frames,
    Ticks,
    Unitless,
    Normalized,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TemporalKind {
    Position,
    Duration,
    SampleIndex,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TimeDomain {
    CommonTimeline,
    SequenceFrame,
    ClipLocal,
    SourceMedia,
    AudioSample,
    SubframeAnimation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TemporalSemantics {
    pub kind: TemporalKind,
    pub domain: TimeDomain,
    pub unit: Unit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CollectionKind {
    UnorderedSet,
    OrderedStack,
    TemporalOrdered,
    GeometricOrdered,
    LinguisticOrdered,
    OrderedMembership,
    UnorderedMembership,
    OrderedEntityList,
    KeyedMap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MergePolicy {
    Scalar,
    Set,
    OrderedSequence,
    Structural,
    Reference,
    Singleton,
    Unsupported,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SupportLevel {
    FullySupported,
    PartiallySupported,
    Opaque,
    Unsupported,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IdentityRule {
    None,
    EntityId,
    Composite(Vec<String>),
    ContentHash,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PropertySchema {
    pub path: &'static str,
    pub value_type: ValueType,
    pub unit: Unit,
    pub temporal: Option<TemporalSemantics>,
    pub collection_kind: Option<CollectionKind>,
    pub merge_policy: MergePolicy,
    pub support_level: SupportLevel,
    pub identity: IdentityRule,
    pub transient: bool,
    pub since_schema: u32,
}
