//! Shared value types for the Transitions panel. No command construction here.

use octavius_core::model::TransitionPlacement;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Success,
    Info,
    Error,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub tone: Tone,
    pub title: String,
    pub description: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    Between,
    Out,
}

impl Placement {
    pub fn as_core(self) -> TransitionPlacement {
        match self {
            Placement::Between => TransitionPlacement::Between,
            Placement::Out => TransitionPlacement::Out,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Placement::Between => "BETWEEN",
            Placement::Out => "OUT",
        }
    }

    /// React uses `effectivePlacement.toLowerCase()` in the success toast.
    pub fn as_toast_str(self) -> &'static str {
        match self {
            Placement::Between => "between",
            Placement::Out => "out",
        }
    }
}
