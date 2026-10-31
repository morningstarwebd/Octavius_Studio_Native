use serde::{Deserialize, Serialize};

/// How a mask combines with everything evaluated before it.
///
/// Semantics are After-Effects compatible and were verified against the
/// FilmCraft donor (`crates/project/src/mask.rs`, `MaskMode`). The formulas
/// operate on coverage in `0..1`, where `a` is the accumulated result and
/// `m` is this mask's coverage.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CombineMode {
    /// Ignored: the accumulated result is unchanged (mask stays switchable).
    None,
    /// `a + m - a*m` (soft union / screen).
    Add,
    /// `a * (1 - m)` — removes this mask from the accumulated result.
    Subtract,
    /// `a * m`.
    Intersect,
    /// `max(a, m)`. The legacy Octavius union behaviour; the default.
    #[default]
    Lighten,
    /// `min(a, m)`.
    Darken,
    /// `a + m - 2*a*m` (symmetric difference / XOR).
    Difference,
}

impl CombineMode {
    pub const ALL: [CombineMode; 7] = [
        CombineMode::None,
        CombineMode::Add,
        CombineMode::Subtract,
        CombineMode::Intersect,
        CombineMode::Lighten,
        CombineMode::Darken,
        CombineMode::Difference,
    ];

    /// Stable numeric index used by the GPU uniform and wire protocol.
    pub fn index(self) -> u32 {
        match self {
            CombineMode::None => 0,
            CombineMode::Add => 1,
            CombineMode::Subtract => 2,
            CombineMode::Intersect => 3,
            CombineMode::Lighten => 4,
            CombineMode::Darken => 5,
            CombineMode::Difference => 6,
        }
    }

    pub fn from_index(index: u32) -> Option<Self> {
        Self::ALL.get(index as usize).copied()
    }

    pub fn label(self) -> &'static str {
        match self {
            CombineMode::None => "None",
            CombineMode::Add => "Add",
            CombineMode::Subtract => "Subtract",
            CombineMode::Intersect => "Intersect",
            CombineMode::Lighten => "Lighten",
            CombineMode::Darken => "Darken",
            CombineMode::Difference => "Difference",
        }
    }

    /// Parse a project-serialized value. Accepts the After-Effects labels plus
    /// the legacy Octavius alias `union` (which historically meant `max`, i.e.
    /// [`CombineMode::Lighten`]), so old projects keep their exact output.
    pub fn from_wire(value: &str) -> Option<Self> {
        let v = value.trim().to_ascii_lowercase();
        match v.as_str() {
            "none" | "off" => Some(CombineMode::None),
            "add" => Some(CombineMode::Add),
            "subtract" | "sub" => Some(CombineMode::Subtract),
            "intersect" => Some(CombineMode::Intersect),
            "lighten" | "union" | "max" => Some(CombineMode::Lighten),
            "darken" | "min" => Some(CombineMode::Darken),
            "difference" | "xor" => Some(CombineMode::Difference),
            _ => None,
        }
    }

    /// Starting accumulator for the *first* active mask. Additive modes start
    /// from empty; subtractive/intersecting ones start from the full frame.
    pub fn start(self) -> f64 {
        match self {
            CombineMode::Subtract | CombineMode::Intersect | CombineMode::Darken => 1.0,
            _ => 0.0,
        }
    }

    /// Fold this mask's coverage into the accumulated result.
    pub fn combine(self, accumulated: f64, mask: f64) -> f64 {
        let a = accumulated.clamp(0.0, 1.0);
        let m = mask.clamp(0.0, 1.0);
        let out = match self {
            CombineMode::None => a,
            CombineMode::Add => a + m - a * m,
            CombineMode::Subtract => a * (1.0 - m),
            CombineMode::Intersect => a * m,
            CombineMode::Lighten => a.max(m),
            CombineMode::Darken => a.min(m),
            CombineMode::Difference => a + m - 2.0 * a * m,
        };
        out.clamp(0.0, 1.0)
    }
}

/// Fold an ordered mask stack into one coverage value. An empty stack is fully
/// visible (coverage `1.0`), matching the editor's "no mask = no restriction".
pub fn combine_stack(
    modes: impl IntoIterator<Item = CombineMode>,
    mut coverage: impl FnMut(CombineMode) -> f64,
) -> f64 {
    let mut acc: Option<f64> = None;
    for mode in modes {
        let m = coverage(mode).clamp(0.0, 1.0);
        acc = Some(match acc {
            Some(a) => mode.combine(a, m),
            None => mode.combine(mode.start(), m),
        });
    }
    acc.unwrap_or(1.0)
}
