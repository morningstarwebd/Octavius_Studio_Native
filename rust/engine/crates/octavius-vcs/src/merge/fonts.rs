//! Typed three-way merge for `Project.fonts` (Phase 3, Item 14).
//!
//! Membership presence keyed on `post_script_name` (the canonical face
//! identity — family `name` is not unique and identifies neither a file nor a
//! face). Per-field presence merge with typed conflicts at `font.<field>`;
//! delete-vs-modify keeps the modifier (entity-level `ModifiedDeleted`
//! conflict, contested entry omitted — publication blocked). Output order is
//! canonical: fonts sorted by `post_script_name`.

use octavius_core::model::FontData;
use std::collections::HashMap;

use super::conflict::MergeConflict;
use super::entity::merge_scalar;
use super::presence::{self, MembershipMergeResult};

pub fn merge_fonts(
    base: &[FontData],
    ours: &[FontData],
    theirs: &[FontData],
    conflicts: &mut Vec<MergeConflict>,
) -> Vec<FontData> {
    let map = |v: &[FontData]| -> HashMap<String, FontData> {
        v.iter().map(|f| (f.post_script_name.clone(), f.clone())).collect()
    };
    let b = map(base);
    let o = map(ours);
    let t = map(theirs);

    let MembershipMergeResult { entities, conflicts: mem_conflicts, .. } = presence::merge_membership(
        &b, &o, &t, "font",
        |a: &FontData, b: &FontData| a == b,
        merge_font_fields,
    );
    conflicts.extend(mem_conflicts);

    let mut vec: Vec<FontData> = entities.into_values().collect();
    vec.sort_by(|a, b| a.post_script_name.cmp(&b.post_script_name));
    vec
}

fn merge_font_fields(
    id: &str,
    b_opt: Option<&FontData>,
    o: &FontData,
    t: &FontData,
) -> (FontData, Vec<MergeConflict>) {
    let mut sub_conflicts = Vec::new();
    let mut f = o.clone();

    macro_rules! field {
        ($path:expr, $name:ident) => {
            f.$name = merge_scalar($path, "font", id, b_opt.map(|x| &x.$name), &o.$name, &t.$name, &mut sub_conflicts);
        };
    }
    // `post_script_name` is the identity key: both sides agree on it by construction.
    field!("font.name", name);
    field!("font.url", url);
    field!("font.category", category);
    field!("font.preview", preview);

    (f, sub_conflicts)
}
