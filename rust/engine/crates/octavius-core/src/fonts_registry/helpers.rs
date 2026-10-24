//! Compile-time slice concatenation helpers for font registry arrays.

use crate::fonts_registry::types::{FontDefEntry, FontDefinitionEntry, FontFamilyDef};

pub const EMPTY_ROW: FontDefEntry = FontDefEntry {
    id: "",
    family: "",
    full_name: "",
    post_script_name: "",
    preview: "",
    style: "",
    url: "",
    category: "",
};

pub const EMPTY_DEFINITION: FontDefinitionEntry = FontDefinitionEntry {
    id: "",
    family: "",
    full_name: "",
    post_script_name: None,
    preview: None,
    style: "",
    url: None,
    category: "",
};

pub const EMPTY_FAMILY: FontFamilyDef = FontFamilyDef {
    family: "",
    category: "",
    faces: &[],
};

pub const fn combine_rows(slices: &[&[FontDefEntry]]) -> [FontDefEntry; 991] {
    let mut out = [EMPTY_ROW; 991];
    let mut out_idx = 0;
    let mut s_idx = 0;
    while s_idx < slices.len() {
        let slice = slices[s_idx];
        let mut i = 0;
        while i < slice.len() {
            out[out_idx] = slice[i];
            out_idx += 1;
            i += 1;
        }
        s_idx += 1;
    }
    out
}

pub const fn combine_definitions(slices: &[&[FontDefinitionEntry]]) -> [FontDefinitionEntry; 124] {
    let mut out = [EMPTY_DEFINITION; 124];
    let mut out_idx = 0;
    let mut s_idx = 0;
    while s_idx < slices.len() {
        let slice = slices[s_idx];
        let mut i = 0;
        while i < slice.len() {
            out[out_idx] = slice[i];
            out_idx += 1;
            i += 1;
        }
        s_idx += 1;
    }
    out
}

pub const fn combine_families(slices: &[&[FontFamilyDef]]) -> [FontFamilyDef; 187] {
    let mut out = [EMPTY_FAMILY; 187];
    let mut out_idx = 0;
    let mut s_idx = 0;
    while s_idx < slices.len() {
        let slice = slices[s_idx];
        let mut i = 0;
        while i < slice.len() {
            out[out_idx] = slice[i];
            out_idx += 1;
            i += 1;
        }
        s_idx += 1;
    }
    out
}
