//! Modular N8 font registry.

pub mod default_and_categories;
pub mod definitions;
pub mod families;
pub mod helpers;
pub mod rows;
pub mod types;

pub use default_and_categories::{DEFAULT_FONT, FONT_CATEGORIES};
pub use definitions::FONT_DEFINITIONS;
pub use families::FONT_FAMILIES;
pub use rows::FONT_ROWS;
pub use types::{
    FontCategoryDef, FontDefEntry, FontDefinitionEntry, FontFaceDef, FontFamilyDef,
};
