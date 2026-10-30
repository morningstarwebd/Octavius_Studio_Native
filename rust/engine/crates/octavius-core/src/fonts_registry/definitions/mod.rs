//! Combined font definitions table (124 entries) organized by category.
pub mod bengali;
pub mod display;
pub mod graffiti;
pub mod handwritten;
pub mod horror;
pub mod instagram;
pub mod luxury;
pub mod mono;
pub mod racing;
pub mod sans;
pub mod script;
pub mod serif;

use crate::fonts_registry::helpers::combine_definitions;
use crate::fonts_registry::types::FontDefinitionEntry;

pub const FONT_DEFINITIONS: [FontDefinitionEntry; 124] = combine_definitions(&[
    instagram::INSTAGRAM,
    sans::SANS,
    serif::SERIF,
    script::SCRIPT,
    handwritten::HANDWRITTEN,
    display::DISPLAY,
    bengali::BENGALI,
    graffiti::GRAFFITI,
    horror::HORROR,
    racing::RACING,
    mono::MONO,
    luxury::LUXURY,
]);
