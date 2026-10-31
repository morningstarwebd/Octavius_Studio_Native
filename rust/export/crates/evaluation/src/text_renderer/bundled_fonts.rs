//! Fonts shipped inside the editor binary.
//!
//! Families listed here are resolved from compiled-in bytes by the native
//! font store instead of the snapshot URL, so the interactive preview and the
//! export pipeline render them identically with no network round-trip.

use super::font_store::canonical_family_key;

/// One compiled-in face of a bundled family.
pub struct BundledFace {
    pub post_script_name: &'static str,
    pub weight: u16,
    pub style: &'static str,
    pub bytes: &'static [u8],
}

static INTER: &[BundledFace] = &[
    BundledFace {
        post_script_name: "Inter-Regular",
        weight: 400,
        style: "regular",
        bytes: include_bytes!("../../fonts/Inter-Regular.ttf"),
    },
    BundledFace {
        post_script_name: "Inter-Medium",
        weight: 500,
        style: "regular",
        bytes: include_bytes!("../../fonts/Inter-Medium.ttf"),
    },
    BundledFace {
        post_script_name: "Inter-SemiBold",
        weight: 600,
        style: "regular",
        bytes: include_bytes!("../../fonts/Inter-SemiBold.ttf"),
    },
    BundledFace {
        post_script_name: "Inter-Bold",
        weight: 700,
        style: "regular",
        bytes: include_bytes!("../../fonts/Inter-Bold.ttf"),
    },
    BundledFace {
        post_script_name: "Inter-Italic",
        weight: 400,
        style: "italic",
        bytes: include_bytes!("../../fonts/Inter-Italic.ttf"),
    },
];

static JETBRAINS_MONO: &[BundledFace] = &[BundledFace {
    post_script_name: "JetBrainsMono-Regular",
    weight: 400,
    style: "regular",
    bytes: include_bytes!("../../fonts/JetBrainsMono-Regular.ttf"),
}];

/// Every compiled-in face of `family`, or `None` when the family is not
/// bundled. Matching uses the shared canonical family key, so
/// "JetBrains Mono", "JetBrainsMono-Bold" and "jetbrainsmono" all resolve.
pub fn bundled_font_faces(family: &str) -> Option<&'static [BundledFace]> {
    match canonical_family_key(family).as_str() {
        "inter" => Some(INTER),
        "jetbrainsmono" => Some(JETBRAINS_MONO),
        _ => None,
    }
}
