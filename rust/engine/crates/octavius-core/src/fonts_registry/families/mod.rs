//! Combined font families table (187 entries).

pub mod part_01;
pub mod part_02;
pub mod part_03;
pub mod part_04;
pub mod part_05;
pub mod part_06;
pub mod part_07;
pub mod part_08;
pub mod part_09;
pub mod part_10;
pub mod part_11;
pub mod part_12;
pub mod part_13;
pub mod part_14;
pub mod part_15;
pub mod part_16;
pub mod part_17;
pub mod part_18;
pub mod part_19;
pub mod part_20;
pub mod part_21;
pub mod part_22;
pub mod part_23;
pub mod part_24;
pub mod part_25;
pub mod part_26;
pub mod part_27;
pub mod part_28;
pub mod part_29;
pub mod part_30;

use crate::fonts_registry::helpers::combine_families;
use crate::fonts_registry::types::FontFamilyDef;

pub const FONT_FAMILIES: [FontFamilyDef; 187] = combine_families(&[
    part_01::FAMILIES_01,
    part_02::FAMILIES_02,
    part_03::FAMILIES_03,
    part_04::FAMILIES_04,
    part_05::FAMILIES_05,
    part_06::FAMILIES_06,
    part_07::FAMILIES_07,
    part_08::FAMILIES_08,
    part_09::FAMILIES_09,
    part_10::FAMILIES_10,
    part_11::FAMILIES_11,
    part_12::FAMILIES_12,
    part_13::FAMILIES_13,
    part_14::FAMILIES_14,
    part_15::FAMILIES_15,
    part_16::FAMILIES_16,
    part_17::FAMILIES_17,
    part_18::FAMILIES_18,
    part_19::FAMILIES_19,
    part_20::FAMILIES_20,
    part_21::FAMILIES_21,
    part_22::FAMILIES_22,
    part_23::FAMILIES_23,
    part_24::FAMILIES_24,
    part_25::FAMILIES_25,
    part_26::FAMILIES_26,
    part_27::FAMILIES_27,
    part_28::FAMILIES_28,
    part_29::FAMILIES_29,
    part_30::FAMILIES_30,
]);
