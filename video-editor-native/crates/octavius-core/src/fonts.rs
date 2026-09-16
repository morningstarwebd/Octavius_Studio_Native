//! N8 font registry and semantic loading model.
//!
//! Source authority:
//! - `video-editor/src/features/editor/data/fonts.ts` (canonical `FONTS` catalog
//!   + `DEFAULT_FONT`);
//! - `video-editor/src/features/editor/data/font-definitions.ts`
//!   (`FONT_CATEGORIES` + `FONT_DEFINITIONS` UI taxonomy);
//! - `video-editor/src/features/editor/utils/fonts.ts`
//!   (`toFontData`, `loadFonts` family/url behavior);
//! - `video-editor/src/features/editor/control-item/floating-controls/font-family-picker.tsx`
//!   (`onChangeFontFamily` writes `fontFamily` + `fontUrl`).
//!
//! Native runtime resolves the actual face through `ner_renderer::fonts` using
//! the same canonical PostScript/family key; this module never invents an
//! alternative font engine.
//!
//! TTR: the catalog is an `ExportNamedDeclaration` and the loader is browser
//! `FontFace`/DOM coupled (recorded in the cycle-16 checkpoint). The Rust
//! registry is generated from the source arrays; the APIs below are the minimal
//! semantic port needed by native state/UI/preview.

use crate::model::FontData;
use serde_json::Value;

include!("fonts_registry.rs");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontFaceDef {
    pub id: &'static str,
    pub family: &'static str,
    pub full_name: &'static str,
    pub post_script_name: &'static str,
    pub preview: &'static str,
    pub style: &'static str,
    pub url: &'static str,
    pub category: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontDefEntry {
    pub id: &'static str,
    pub family: &'static str,
    pub full_name: &'static str,
    pub post_script_name: &'static str,
    pub preview: &'static str,
    pub style: &'static str,
    pub url: &'static str,
    pub category: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontFamilyDef {
    pub family: &'static str,
    pub category: &'static str,
    pub faces: &'static [FontFaceDef],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontCategoryDef {
    pub id: &'static str,
    pub name: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontDefinitionEntry {
    pub id: &'static str,
    pub family: &'static str,
    pub full_name: &'static str,
    pub post_script_name: Option<&'static str>,
    pub preview: Option<&'static str>,
    pub style: &'static str,
    pub url: Option<&'static str>,
    pub category: &'static str,
}

pub fn all_font_rows() -> &'static [FontDefEntry] {
    &FONT_ROWS
}

pub fn all_font_families() -> &'static [FontFamilyDef] {
    &FONT_FAMILIES
}

pub fn all_font_categories() -> &'static [FontCategoryDef] {
    &FONT_CATEGORIES
}

pub fn all_font_definitions() -> &'static [FontDefinitionEntry] {
    &FONT_DEFINITIONS
}

pub fn family_by_name(name: &str) -> Option<&'static FontFamilyDef> {
    let key = normalize_key(name);
    FONT_FAMILIES
        .iter()
        .find(|f| normalize_key(f.family) == key)
}

pub fn face_by_id(id: &str) -> Option<&'static FontFaceDef> {
    FONT_FAMILIES
        .iter()
        .flat_map(|f| f.faces.iter())
        .find(|f| f.id == id)
}

pub fn definition_by_id(id: &str) -> Option<&'static FontDefinitionEntry> {
    FONT_DEFINITIONS.iter().find(|f| f.id == id)
}

pub fn font_data_from_face(face: &FontFaceDef) -> FontData {
    FontData {
        name: face.family.to_string(),
        post_script_name: face.post_script_name.to_string(),
        url: Some(face.url.to_string()),
        category: Some(face.category.to_string()),
        preview: Some(face.preview.to_string()),
    }
}

pub fn font_data_from_row(row: &FontDefEntry) -> FontData {
    FontData {
        name: row.family.to_string(),
        post_script_name: row.post_script_name.to_string(),
        url: Some(row.url.to_string()),
        category: Some(row.category.to_string()),
        preview: Some(row.preview.to_string()),
    }
}

pub fn catalog_font_data() -> Vec<FontData> {
    FONT_ROWS.iter().map(font_data_from_row).collect()
}

/// TS `onChangeFontFamily`: only `fontFamily` (the canonical family) and
/// `fontUrl` are written to clip details. The selected face's PostScript name is
/// also stamped when known, because native font inference needs it to distinguish
/// e.g. `AnonymousPro-Italic` from a normal request carrying the same family.
pub fn font_details_for_face(face: &FontFaceDef) -> Value {
    serde_json::json!({
        "fontFamily": face.family,
        "fontUrl": face.url,
        "postScriptName": face.post_script_name,
        "fontWeight": infer_weight_from_name(face.post_script_name, face.full_name) as i64,
        "fontStyle": infer_style_from_name(face.post_script_name, face.full_name),
    })
}

pub fn font_details_for_id(id: &str) -> Option<Value> {
    face_by_id(id).map(font_details_for_face)
}

pub fn infer_weight_from_name(post_script_name: &str, name: &str) -> u16 {
    let combined: String = format!("{post_script_name} {name}")
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect::<String>()
        .to_lowercase();
    if combined.contains("extrabold") || combined.contains("ultrabold") {
        800
    } else if combined.contains("black") || combined.contains("heavy") {
        900
    } else if combined.contains("semibold") || combined.contains("demibold") {
        600
    } else if combined.contains("medium") {
        500
    } else if combined.contains("extralight") || combined.contains("ultralight") {
        200
    } else if combined.contains("thin") {
        100
    } else if combined.contains("bold") {
        700
    } else if combined.contains("light") {
        300
    } else {
        400
    }
}

pub fn infer_style_from_name(post_script_name: &str, name: &str) -> &'static str {
    if format!("{post_script_name} {name}")
        .to_lowercase()
        .contains("italic")
        || format!("{post_script_name} {name}")
            .to_lowercase()
            .contains("oblique")
    {
        "italic"
    } else {
        "normal"
    }
}

fn normalize_key(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

#[allow(dead_code)]
fn canonical_family_name(post_script_name: &str) -> String {
    const SUFFIXES: &[&str] = &[
        "extrabolditalic",
        "extralightitalic",
        "ultrabolditalic",
        "ultralightitalic",
        "semibolditalic",
        "semibold",
        "demibold",
        "mediumitalic",
        "lightitalic",
        "bolditalic",
        "regularitalic",
        "thinitalic",
        "blackitalic",
        "heavyitalic",
        "extrabold",
        "extralight",
        "ultrabold",
        "ultralight",
        "semibold",
        "demibold",
        "medium",
        "regular",
        "bold",
        "light",
        "thin",
        "black",
        "heavy",
        "book",
        "italic",
        "oblique",
    ];
    let mut out = post_script_name.trim().to_string();
    loop {
        let lower = out.to_lowercase();
        let mut matched = false;
        for suffix in SUFFIXES {
            if lower.ends_with(suffix) {
                out.truncate(out.len() - suffix.len());
                while out.ends_with(['-', '_', ' ']) {
                    out.pop();
                }
                matched = !out.is_empty();
                break;
            }
        }
        if !matched || out.is_empty() {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_json(path: &str) -> Value {
        let full = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join(path);
        serde_json::from_str(&std::fs::read_to_string(full).unwrap()).unwrap()
    }

    #[test]
    fn generated_font_registry_matches_source_json_count_and_order() {
        let inv = read_json("docs/native/FONT_INVENTORY.json");
        assert_eq!(inv["count"].as_u64().unwrap() as usize, FONT_ROWS.len());
        assert_eq!(
            inv["definitionCount"].as_u64().unwrap() as usize,
            FONT_DEFINITIONS.len()
        );
        let source_ids: Vec<&str> = inv["fonts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["id"].as_str().unwrap())
            .collect();
        let native_ids: Vec<&str> = FONT_ROWS.iter().map(|f| f.id).collect();
        assert_eq!(source_ids, native_ids);
    }

    #[test]
    fn default_font_is_canonical_source_font() {
        assert_eq!(DEFAULT_FONT.post_script_name.unwrap(), "Roboto-Bold");
        assert_eq!(DEFAULT_FONT.category, "sans-serif");
    }

    #[test]
    fn face_details_drive_font_family_and_url_contract() {
        let face = face_by_id("font_dPgqNaXGEhj4b6lELZorieZO").unwrap();
        assert_eq!(face.family, "Bebas Neue");
        let details = font_details_for_face(face);
        assert_eq!(details["fontFamily"].as_str().unwrap(), "Bebas Neue");
        assert!(details["fontUrl"].as_str().unwrap().ends_with(".ttf"));
    }

    #[test]
    fn infer_weight_style_matches_source_name_conventions() {
        assert_eq!(infer_weight_from_name("Kalam-Bold", "Kalam"), 700);
        assert_eq!(infer_style_from_name("Inter-Italic", "Inter"), "italic");
        assert_eq!(infer_style_from_name("Inter-Regular", "Inter"), "normal");
    }

    #[test]
    fn canonical_family_strips_style_suffix() {
        assert_eq!(canonical_family_name("AnonymousPro-Italic"), "AnonymousPro");
        assert_eq!(canonical_family_name("Inter"), "Inter");
    }

    #[test]
    fn catalog_font_data_preserves_all_source_families() {
        let data = catalog_font_data();
        assert_eq!(data.len(), FONT_ROWS.len());
        assert_eq!(data[0].name, FONT_ROWS[0].family);
    }
}
