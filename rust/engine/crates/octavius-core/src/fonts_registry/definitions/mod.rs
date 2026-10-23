//! Combined font definitions table (124 entries).

pub mod part_01;
pub mod part_02;
pub mod part_03;

use crate::fonts_registry::helpers::combine_definitions;
use crate::fonts_registry::types::FontDefinitionEntry;

pub const FONT_DEFINITIONS: [FontDefinitionEntry; 124] = combine_definitions(&[
    part_01::DEFINITIONS_01,
    part_02::DEFINITIONS_02,
    part_03::DEFINITIONS_03,
]);
