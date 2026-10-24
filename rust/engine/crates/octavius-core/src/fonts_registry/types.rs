//! Font registry type definitions.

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
