//! Default font and category definitions.

use crate::fonts_registry::types::{FontCategoryDef, FontDefinitionEntry};

pub const DEFAULT_FONT: FontDefinitionEntry = FontDefinitionEntry {
    id: "font_UwdNKSyVq2iiMiuHSRRsUIOu",
    family: "Roboto",
    full_name: "Roboto Bold",
    post_script_name: Some("Roboto-Bold"),
    preview: Some("https://ik.imagekit.io/lh/fonts/v2/5zQgS86djScKA0ri67BBCqW7.png"),
    style: "Roboto-Bold",
    url: Some("https://fonts.gstatic.com/s/roboto/v29/KFOlCnqEu92Fr1MmWUlvAx05IsDqlA.ttf"),
    category: "sans-serif",
};

pub const FONT_CATEGORIES: [FontCategoryDef; 15] = [
    FontCategoryDef {
        id: "all",
        name: "All",
    },
    FontCategoryDef {
        id: "instagram",
        name: "Instagram",
    },
    FontCategoryDef {
        id: "sans",
        name: "Sans",
    },
    FontCategoryDef {
        id: "serif",
        name: "Serif",
    },
    FontCategoryDef {
        id: "script",
        name: "Script",
    },
    FontCategoryDef {
        id: "display",
        name: "Display",
    },
    FontCategoryDef {
        id: "handwritten",
        name: "Handwritten",
    },
    FontCategoryDef {
        id: "mono",
        name: "Mono",
    },
    FontCategoryDef {
        id: "horror",
        name: "Horror",
    },
    FontCategoryDef {
        id: "graffiti",
        name: "Graffiti",
    },
    FontCategoryDef {
        id: "racing",
        name: "Racing",
    },
    FontCategoryDef {
        id: "bengali",
        name: "Bengali",
    },
    FontCategoryDef {
        id: "luxury",
        name: "Luxury",
    },
    FontCategoryDef {
        id: "favorites",
        name: "★",
    },
    FontCategoryDef {
        id: "recent",
        name: "Recent",
    },
];
