//! Combined font rows table (991 entries).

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

use crate::fonts_registry::helpers::combine_rows;
use crate::fonts_registry::types::FontDefEntry;

pub const FONT_ROWS: [FontDefEntry; 991] = combine_rows(&[
    part_01::ROWS_01,
    part_02::ROWS_02,
    part_03::ROWS_03,
    part_04::ROWS_04,
    part_05::ROWS_05,
    part_06::ROWS_06,
    part_07::ROWS_07,
    part_08::ROWS_08,
    part_09::ROWS_09,
    part_10::ROWS_10,
    part_11::ROWS_11,
    part_12::ROWS_12,
    part_13::ROWS_13,
    part_14::ROWS_14,
    part_15::ROWS_15,
    part_16::ROWS_16,
    part_17::ROWS_17,
    part_18::ROWS_18,
    part_19::ROWS_19,
    part_20::ROWS_20,
    part_21::ROWS_21,
    part_22::ROWS_22,
    part_23::ROWS_23,
    part_24::ROWS_24,
    part_25::ROWS_25,
]);
