use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};
use tracing::{debug, info, warn};

use crate::types::*;

/// Bundled fallback font (Inter, SIL OFL 1.1). Used when a requested family
/// could not be loaded (missing from the snapshot, download failure, etc.) so
/// exports stay readable instead of drawing TEXT_FALLBACK rectangles.
const FALLBACK_FONT_BYTES: &[u8] = include_bytes!("../../fonts/Inter-Regular.ttf");

/// Raw bytes of the bundled Inter fallback for single-line burn-in effects
/// (`simple-text`, `timecode`) rasterized in `ner-renderer`.
pub fn fallback_font_bytes() -> &'static [u8] {
    FALLBACK_FONT_BYTES
}

/// Lazy-parse the bundled fallback once (bytes leaked for a 'static ref).
pub(crate) fn fallback_font() -> &'static FontRef<'static> {
    static FALLBACK: OnceLock<FontRef<'static>> = OnceLock::new();
    FALLBACK.get_or_init(|| {
        let leaked: &'static [u8] = Box::leak(FALLBACK_FONT_BYTES.to_vec().into_boxed_slice());
        FontRef::try_from_slice(leaked).expect("bundled fallback font must parse")
    })
}

/// Track which families have already warned about missing fonts so the
/// `[FONT_FALLBACK]` log does not spam once per word per frame.
static FALLBACK_WARNED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

// TEXT_RENDER_ROUTE diagnostic counters (thread-local; reset per render_text
// call). The native export has TWO box systems: the unified
// `caption_group_box` (Path A) and the per-word `background_color`/
// `background_opacity` legacy path (Path B). A plain text layer with one
// background box MUST draw through Path A only (group > 0, per-word == 0). If
// it draws through Path B, the box can become invisible (opacity 0) or lose
// group-box semantics. These counters are reset at the start of each
// `render_text` call and incremented by the two draw paths. Thread-local
// because a single `render_text` call runs synchronously on one thread and
// never re-enters itself.
thread_local! {
    pub(crate) static ROUTE_GROUP_CALLS: std::cell::Cell<u32> = std::cell::Cell::new(0);
    pub(crate) static ROUTE_WORD_CALLS: std::cell::Cell<u32> = std::cell::Cell::new(0);
    // Per-thread capture sink for the TEXT_RENDER_ROUTE diagnostic. `with_route_logs`
    // (test helper) installs a sink on the current thread so route events are
    // captured without depending on `tracing`'s global subscriber threading, which
    // proved racy under parallel `cargo test` runs.
    pub(crate) static ROUTE_SINK: std::cell::RefCell<Option<std::sync::Arc<std::sync::Mutex<Vec<String>>>>> =
        const { std::cell::RefCell::new(None) };
}

/// Emit a TEXT_RENDER_ROUTE diagnostic line: forward it to `tracing` (for the
/// real export) and, when a per-thread sink is installed, also append it there.
pub(crate) fn emit_route(line: String) {
    ROUTE_SINK.with(|s| {
        if let Some(sink) = s.borrow().as_ref() {
            sink.lock().unwrap().push(line.clone());
        }
    });
    debug!("{}", line);
}

/// Route-string diagnostics are only worth their allocation when something can
/// observe them: an installed per-thread test sink or explicit `EXPORT_DIAG=1`.
/// Normal playback must not build per-word `String`s merely to discard them.
pub(crate) fn route_diagnostics_enabled() -> bool {
    ROUTE_SINK.with(|s| s.borrow().is_some()) || crate::diag::diag_enabled()
}

#[cfg(test)]
pub(crate) fn set_route_sink(sink: Option<std::sync::Arc<std::sync::Mutex<Vec<String>>>>) {
    ROUTE_SINK.with(|s| *s.borrow_mut() = sink);
}

pub(crate) fn warn_once_fallback_family(family: &str, weight: u16, style: &str) {
    let mut guard = FALLBACK_WARNED.lock().unwrap_or_else(|p| p.into_inner());
    let warned = guard.get_or_insert_with(HashSet::new);
    if warned.insert(family.to_lowercase()) {
        warn!(
            "[FONT_FALLBACK] family='{}' weight={} style='{}' not in store — using bundled Inter",
            family, weight, style
        );
    }
}

/// Key for font cache: (family_lowercase, weight, style_lowercase)
#[derive(Debug, Clone, Hash, Eq, PartialEq)]
pub(crate) struct FontKey {
    pub(crate) family: String,
    pub(crate) weight: u16,
    pub(crate) style: String,
}

/// Canonical family key - matching-only identity for font family variants.
///
/// SAFETY INVARIANT (R1): this is used ONLY for matching variants of the
/// same registered family, never as a replacement for the stored family
/// identity. FontKey.family keeps its original metadata for registration
/// and diagnostics; every get_font comparison runs through this canonical
/// projection. Distinct real families remain distinct because only style/
/// weight suffixes and non-alphanumerics are folded, not arbitrary tokens.
///
/// Shared contract with job.rs::canonical_family_key and the TS
/// inferFontIdentity helper in native-export-adapter.ts - keep them
/// in sync (verified by shared font-identity-fixtures.json).
pub(crate) fn canonical_family_key(name: &str) -> String {
    let mut out = name.trim().to_lowercase();
    const STYLE_SUFFIXES: &[&str] = &[
        "extrabolditalic",
        "extralightitalic",
        "ultrabolditalic",
        "ultralightitalic",
        "semibolditalic",
        "semi-bolditalic",
        "demibolditalic",
        "demi-bolditalic",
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
        "semi-bold",
        "demi-bold",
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
    loop {
        let mut matched = false;
        for suffix in STYLE_SUFFIXES {
            if out.ends_with(suffix) {
                let cut = out.len() - suffix.len();
                if cut == 0 {
                    continue;
                }
                out.truncate(cut);
                while out.ends_with(['-', '_', ' ']) {
                    out.pop();
                }
                out = out.trim().to_string();
                if out.is_empty() {
                    break;
                }
                matched = true;
                break;
            }
        }
        if !matched {
            break;
        }
    }
    out.chars().filter(|c| c.is_alphanumeric()).collect()
}

pub(crate) fn normalize_family(name: &str) -> String {
    canonical_family_key(name)
}


/// Font store: holds parsed fonts keyed by (family, weight, style).
/// All fonts must be loaded before rendering begins.
pub struct FontStore {
    fonts: Vec<(FontKey, Vec<u8>)>,
    parsed: HashMap<FontKey, FontRef<'static>>,
}

impl FontStore {
    pub fn new() -> Self {
        Self {
            fonts: Vec::new(),
            parsed: HashMap::new(),
        }
    }

    /// Register font bytes for a given family/weight/style.
    /// Font data must outlive the FontStore (leaked or 'static).
    pub fn load_font(&mut self, family: &str, weight: u16, style: &str, bytes: Vec<u8>) {
        let key = FontKey {
            family: family.to_lowercase(),
            weight,
            style: style.to_lowercase(),
        };
        // Leak the bytes so FontRef can reference them
        let leaked: &'static [u8] = Box::leak(bytes.into_boxed_slice());
        match FontRef::try_from_slice(leaked) {
            Ok(font) => {
                info!(
                    "[FONT] Loaded font: family={} weight={} style={} glyphs={}",
                    key.family,
                    key.weight,
                    key.style,
                    font.glyph_count()
                );
                self.parsed.insert(key.clone(), font);
                // Store the key for reference (actual bytes are leaked)
                self.fonts.push((key, Vec::new()));
            }
            Err(e) => {
                warn!(
                    "[FONT] Failed to parse font: family={} weight={} style={} error={}",
                    key.family, key.weight, key.style, e
                );
            }
        }
    }

    /// Get a font by family/weight/style, with fallback chain:
    /// 1. Normalized exact match (family + weight + style)
    /// 2. Normalized family + weight (any style)
    /// 3. Normalized family + regular weight (400)
    /// 4. Normalized family + closest weight
    /// 5. Normalized family (any weight/style)
    /// 6. Bundled fallback font (Inter) so output stays readable; never None
    pub fn get_font(&self, family: &str, weight: u16, style: &str) -> Option<&FontRef<'static>> {
        let norm = normalize_family(family);
        let style_norm = style.to_lowercase();

        // 1. Normalized exact match (family + weight + style)
        if let Some(f) = self.parsed.iter().find(|(k, _)| {
            normalize_family(&k.family) == norm && k.weight == weight && k.style == style_norm
        }) {
            return Some(f.1);
        }
        // 2. Normalized family + weight (any style)
        if let Some(f) = self
            .parsed
            .iter()
            .find(|(k, _)| normalize_family(&k.family) == norm && k.weight == weight)
        {
            return Some(f.1);
        }
        // 3. Normalized family + regular weight (400)
        if let Some(f) = self
            .parsed
            .iter()
            .find(|(k, _)| normalize_family(&k.family) == norm && k.weight == 400)
        {
            return Some(f.1);
        }
        // 4. Normalized family + closest weight
        let mut best: Option<(&FontKey, &FontRef<'static>)> = None;
        let mut best_diff = u32::MAX;
        for (k, f) in &self.parsed {
            if normalize_family(&k.family) == norm {
                let diff = (k.weight as i32 - weight as i32).unsigned_abs() as u32;
                if diff < best_diff {
                    best_diff = diff;
                    best = Some((k, f));
                }
            }
        }
        if let Some((_, f)) = best {
            return Some(f);
        }
        // 5. Normalized family (any weight/style)
        if let Some(f) = self
            .parsed
            .iter()
            .find(|(k, _)| normalize_family(&k.family) == norm)
        {
            return Some(f.1);
        }
        // 6. Bundled fallback font (readable output instead of fallback
        //    rectangles / wrong first-available font). Warn once per family.
        warn_once_fallback_family(family, weight, style);
        Some(fallback_font())
    }

    /// Same lookup as [`get_font`](Self::get_font) but also returns the actual
    /// `FontKey` that was matched. Used to detect when the requested
    /// weight/style had to fall back to a lighter/upright face so the renderer
    /// can synthesize faux-bold / faux-italic to preserve the Preview look.
    pub(crate) fn get_font_key(&self, family: &str, weight: u16, style: &str) -> Option<FontKey> {
        let norm = normalize_family(family);
        let style_norm = style.to_lowercase();
        if let Some((k, _)) = self.parsed.iter().find(|(k, _)| {
            normalize_family(&k.family) == norm && k.weight == weight && k.style == style_norm
        }) {
            return Some(k.clone());
        }
        if let Some((k, _)) = self
            .parsed
            .iter()
            .find(|(k, _)| normalize_family(&k.family) == norm && k.weight == weight)
        {
            return Some(k.clone());
        }
        if let Some((k, _)) = self
            .parsed
            .iter()
            .find(|(k, _)| normalize_family(&k.family) == norm && k.weight == 400)
        {
            return Some(k.clone());
        }
        let mut best: Option<&FontKey> = None;
        let mut best_diff = u32::MAX;
        for (k, _) in &self.parsed {
            if normalize_family(&k.family) == norm {
                let diff = (k.weight as i32 - weight as i32).unsigned_abs() as u32;
                if diff < best_diff {
                    best_diff = diff;
                    best = Some(k);
                }
            }
        }
        if let Some(k) = best {
            return Some(k.clone());
        }
        if let Some((k, _)) = self
            .parsed
            .iter()
            .find(|(k, _)| normalize_family(&k.family) == norm)
        {
            return Some(k.clone());
        }
        None
    }

    /// Check if any fonts are loaded
    pub fn has_fonts(&self) -> bool {
        !self.parsed.is_empty()
    }

    /// Number of loaded fonts
    pub fn font_count(&self) -> usize {
        self.parsed.len()
    }
}

impl Default for FontStore {
    fn default() -> Self {
        Self::new()
    }
}

/// Font-backed text measurer: real ab_glyph advance widths for layout parity
/// with the browser preview `measureText`. Falls back to the 0.6× heuristic
/// when the requested family cannot be resolved.
impl TextMeasurer for FontStore {
    fn measure(&self, text: &str, font_size: f64, weight: u16, family: &str) -> f64 {
        self.measure_styled(text, font_size, weight, "regular", family)
    }
    fn measure_styled(
        &self,
        text: &str,
        font_size: f64,
        weight: u16,
        style: &str,
        family: &str,
    ) -> f64 {
        match self.get_font(family, weight, style) {
            Some(font) => {
                let ppem = font_size as f32;
                let scaled = font.as_scaled(PxScale::from(ppem));
                text.chars()
                    .map(|c| scaled.h_advance(font.glyph_id(c)) as f64)
                    .sum()
            }
            None => text.chars().count() as f64 * font_size * 0.6,
        }
    }
    fn line_height(&self, font_size: f64, css: f64) -> f64 {
        if css.is_finite() && css > 0.0 {
            if css > font_size * 3.0 {
                font_size * 1.2
            } else if css <= 10.0 {
                font_size * css
            } else {
                css
            }
        } else {
            font_size * 1.2
        }
    }
}

/// Parse a hex color string into RGBA bytes.
pub(crate) fn parse_color(hex: &str) -> Option<[u8; 4]> {
    let hex = hex.trim_start_matches('#');
    match hex.len() {
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some([r, g, b, 255])
        }
        8 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
            Some([r, g, b, a])
        }
        // Shorthand CSS hex (#abc / #abcd): browsers expand each digit to a
        // doubled pair. The editor stores preset colors verbatim ("#000",
        // "#fff"), and the evaluator's parse_css_color already accepts the
        // short form — this parser silently returned None instead, falling
        // back to white, so preset text colors never matched Preview.
        3 => {
            let r = u8::from_str_radix(&hex[0..1].repeat(2), 16).ok()?;
            let g = u8::from_str_radix(&hex[1..2].repeat(2), 16).ok()?;
            let b = u8::from_str_radix(&hex[2..3].repeat(2), 16).ok()?;
            Some([r, g, b, 255])
        }
        4 => {
            let r = u8::from_str_radix(&hex[0..1].repeat(2), 16).ok()?;
            let g = u8::from_str_radix(&hex[1..2].repeat(2), 16).ok()?;
            let b = u8::from_str_radix(&hex[2..3].repeat(2), 16).ok()?;
            let a = u8::from_str_radix(&hex[3..4].repeat(2), 16).ok()?;
            Some([r, g, b, a])
        }
        _ => None,
    }
}

