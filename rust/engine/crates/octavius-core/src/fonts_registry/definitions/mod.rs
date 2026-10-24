//! Combined font definitions table (124 entries) organized by category.
pub mod instagram;
pub mod sans;
pub mod serif;
pub mod script;
pub mod handwritten;
pub mod display;
pub mod bengali;
pub mod graffiti;
pub mod horror;
pub mod racing;
pub mod mono;
pub mod luxury;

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
