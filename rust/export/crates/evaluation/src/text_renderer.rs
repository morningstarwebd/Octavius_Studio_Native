use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};
use tracing::{debug, info, warn};

use crate::types::*;

/// Bundled fallback font (Inter, SIL OFL 1.1). Used when a requested family
/// could not be loaded (missing from the snapshot, download failure, etc.) so
/// exports stay readable instead of drawing TEXT_FALLBACK rectangles.
const FALLBACK_FONT_BYTES: &[u8] = include_bytes!("../fonts/Inter-Regular.ttf");

/// Raw bytes of the bundled Inter fallback for single-line burn-in effects
/// (`simple-text`, `timecode`) rasterized in `ner-renderer`.
pub fn fallback_font_bytes() -> &'static [u8] {
    FALLBACK_FONT_BYTES
}

/// Lazy-parse the bundled fallback once (bytes leaked for a 'static ref).
fn fallback_font() -> &'static FontRef<'static> {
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
    static ROUTE_GROUP_CALLS: std::cell::Cell<u32> = std::cell::Cell::new(0);
    static ROUTE_WORD_CALLS: std::cell::Cell<u32> = std::cell::Cell::new(0);
    // Per-thread capture sink for the TEXT_RENDER_ROUTE diagnostic. `with_route_logs`
    // (test helper) installs a sink on the current thread so route events are
    // captured without depending on `tracing`'s global subscriber threading, which
    // proved racy under parallel `cargo test` runs.
    static ROUTE_SINK: std::cell::RefCell<Option<std::sync::Arc<std::sync::Mutex<Vec<String>>>>> =
        const { std::cell::RefCell::new(None) };
}

/// Emit a TEXT_RENDER_ROUTE diagnostic line: forward it to `tracing` (for the
/// real export) and, when a per-thread sink is installed, also append it there.
fn emit_route(line: String) {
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
fn route_diagnostics_enabled() -> bool {
    ROUTE_SINK.with(|s| s.borrow().is_some()) || crate::diag::diag_enabled()
}

#[cfg(test)]
fn set_route_sink(sink: Option<std::sync::Arc<std::sync::Mutex<Vec<String>>>>) {
    ROUTE_SINK.with(|s| *s.borrow_mut() = sink);
}

fn warn_once_fallback_family(family: &str, weight: u16, style: &str) {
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
    family: String,
    weight: u16,
    style: String,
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

fn normalize_family(name: &str) -> String {
    canonical_family_key(name)
}

/// WordRun - single glyph-layout generation shared between shadow and fill
/// passes (correctness invariant: shadow mask MUST derive from the exact
/// same placed glyphs as the fill, otherwise kerning/fallback drift creates
/// preview/export divergence).
struct WordRun {
    placed: Vec<(ab_glyph::OutlinedGlyph, f64, f64)>,
    rx0: i64,
    ry0: i64,
    rw: u32,
    rh: u32,
    base_mask: Vec<f32>,
    cx: f64,
    cy: f64,
}

fn build_word_run(
    word: &WordLayout,
    font: &FontRef<'static>,
    scale: f64,
    off_x: f64,
    off_y: f64,
    synthetic_italic: bool,
    letter_spacing: f64,
    word_spacing: f64,
    reveal_cut_x: Option<f64>,
    _bbox: (f64, f64, f64, f64),
    canvas_w: u32,
    canvas_h: u32,
    pad: i64,
) -> Option<WordRun> {
    let ppem = (word.font_size * scale) as f32;
    let scaled_font = font.as_scaled(PxScale::from(ppem));
    let slant = if synthetic_italic { 0.30 } else { 0.0 };
    let skew_x = (word.skew_x_deg * std::f64::consts::PI / 180.0).tan();
    let skew_y = (word.skew_y_deg * std::f64::consts::PI / 180.0).tan();
    let cx = word.x + off_x;
    let cy = word.y + off_y;
    let baseline_y =
        word.y + off_y + (scaled_font.ascent() as f64 + scaled_font.descent() as f64) * 0.5;
    let ls = (if letter_spacing.is_finite() {
        letter_spacing
    } else {
        0.0
    }) * scale;
    let ws = (if word_spacing.is_finite() {
        word_spacing
    } else {
        0.0
    }) * scale;
    let n_chars = word.text.chars().count().max(1) as f64;
    let n_spaces = word.text.chars().filter(|c| c.is_whitespace()).count() as f64;
    let glyph_advance: f64 = word
        .text
        .chars()
        .map(|c| scaled_font.h_advance(font.glyph_id(c)) as f64)
        .sum();
    let total_advance: f64 = glyph_advance + ls * n_chars + ws * n_spaces;
    let mut cursor_x = word.x + off_x - total_advance * 0.5;
    let mut placed: Vec<(ab_glyph::OutlinedGlyph, f64, f64)> = Vec::new();
    for ch in word.text.chars() {
        let glyph_id = font.glyph_id(ch);
        let advance = scaled_font.h_advance(glyph_id);
        let glyph =
            glyph_id.with_scale_and_position(PxScale::from(ppem), ab_glyph::point(0.0, 0.0));
        if let Some(outline) = font.outline_glyph(glyph) {
            let bounds = outline.px_bounds();
            let glyph_x = cursor_x + bounds.min.x as f64;
            let glyph_y = baseline_y + bounds.min.y as f64;
            let sx = cx + (glyph_x - cx) * scale;
            let sy = cy + (glyph_y - cy) * scale;
            let rel_x = sx - cx;
            let rel_y = sy - cy;
            let sx = sx + (slant + skew_x) * rel_y;
            let sy = sy + skew_y * rel_x;
            placed.push((outline, sx, sy));
        }
        cursor_x += advance as f64 + ls + if ch.is_whitespace() { ws } else { 0.0 };
    }
    if placed.is_empty() {
        return None;
    }
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for (outline, sx, sy) in &placed {
        let b = outline.px_bounds();
        let (x0, y0) = (*sx, *sy);
        let (x1, y1) = (sx + b.width() as f64, sy + b.height() as f64);
        min_x = min_x.min(x0);
        min_y = min_y.min(y0);
        max_x = max_x.max(x1);
        max_y = max_y.max(y1);
    }
    let rx0 = ((min_x.floor() as i64) - pad).max(0);
    let ry0 = ((min_y.floor() as i64) - pad).max(0);
    let rx1 = ((max_x.ceil() as i64) + pad).min(canvas_w as i64);
    let ry1 = ((max_y.ceil() as i64) + pad).min(canvas_h as i64);
    if rx1 <= rx0 || ry1 <= ry0 {
        return None;
    }
    let rw = (rx1 - rx0) as u32;
    let rh = (ry1 - ry0) as u32;
    let mut base_mask: Vec<f32> = vec![0.0; (rw as usize) * (rh as usize)];
    for (outline, sx, sy) in &placed {
        stamp_glyph_alpha(
            &mut base_mask,
            rw,
            rh,
            outline,
            *sx - rx0 as f64,
            *sy - ry0 as f64,
            reveal_cut_x.map(|c| c - rx0 as f64),
        );
    }
    Some(WordRun {
        placed,
        rx0,
        ry0,
        rw,
        rh,
        base_mask,
        cx,
        cy,
    })
}

struct CachedDirect {
    word: WordLayout,
    opacity: f64,
    off_x: f64,
    off_y: f64,
    scale: f64,
    bbox: (f64, f64, f64, f64),
    reveal: Option<f64>,
    skip_deco: bool,
    strokes: Vec<Stroke>,
    outlines: Vec<Stroke>,
    glows: Vec<Glow>,
    shadows: Vec<BoxShadow>,
    gradient: Option<TextGradient>,
    synthetic_bold: bool,
    synthetic_italic: bool,
    run: WordRun,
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

/// Render a text/caption layer onto the canvas using actual font glyphs.
#[allow(clippy::too_many_arguments)]
pub fn render_text(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    typography: &EvaluatedTypography,
    clip_opacity: f64,
    font_store: &FontStore,
    frame_idx: u64,
    is_representative: bool,
    clip_id: &str,
) {
    ner_forensic::begin_glyph_frame();

    ROUTE_GROUP_CALLS.with(|c| c.set(0));
    ROUTE_WORD_CALLS.with(|c| c.set(0));
    if route_diagnostics_enabled() {
        let gb = typography.caption_group_box.as_ref();
        let gb_str = match gb {
            Some(b) => format!(
                "Some opacity={:.2} color=[{},{},{},{}] border_w={:.1} radius=({:.1},{:.1},{:.1},{:.1})",
                b.opacity,
                b.color[0], b.color[1], b.color[2], b.color[3],
                b.border.map_or(-1.0, |x| x.width),
                b.radius_tl, b.radius_tr, b.radius_bl, b.radius_br,
            ),
            None => "None".to_string(),
        };
        let words_str: Vec<String> = typography
            .words
            .iter()
            .enumerate()
            .map(|(i, w)| {
                format!(
                    "  word[{}]: background_color={:?} background_opacity={:.2}",
                    i, w.background_color, w.background_opacity
                )
            })
            .collect();
        emit_route(format!(
            "[TEXT_RENDER_ROUTE] clip_id={}\n  caption_group_box={}\n{}",
            clip_id,
            gb_str,
            words_str.join("\n")
        ));
    }

    if typography.words.is_empty() {
        return;
    }

    // Text block bounding box (used for textGradient axis projection).
    let (bx0, by0, bx1, by1) = typography.words.iter().fold(
        (f64::MAX, f64::MAX, f64::MIN, f64::MIN),
        |(x0, y0, x1, y1), w| {
            (
                x0.min(w.x - w.width * 0.5),
                y0.min(w.y - w.height * 0.5),
                x1.max(w.x + w.width * 0.5),
                y1.max(w.y + w.height * 0.5),
            )
        },
    );

    // Caption group background (splitBlocks / stackedLines / doubleLine): one
    // container/line box behind the words, drawn before the per-word pass
    // (per-word backgrounds are suppressed for these modes).
    if let Some(group_box) = &typography.caption_group_box {
        draw_caption_group_background(
            canvas,
            canvas_w,
            canvas_h,
            typography,
            group_box,
            clip_opacity,
        );
    }

    // Line-continuous style-level decoration (DOM parity): group consecutive
    // visible words of the same line into runs and draw ONE line across each
    // run after the word pass. Only the STYLE-level decoration is consolidated
    // — explicit per-word decoration (caption `wordDecorations`, carried in
    // `decoration_override`) stays per-word (render_word_block), matching
    // Preview where per-word decoration lives on the word span itself.
    //
    // The evaluator propagates style-level textDecoration into every word's
    // diagnostic `underline`/`strikethrough` flags, so those flags must NOT
    // gate consolidation — only an explicit per-word override may.
    let style_deco = typography.text_decoration.to_ascii_lowercase();
    let consolidate_style_deco = style_deco != "none"
        && typography
            .words
            .iter()
            .all(|w| w.decoration_override.is_none());
    // Per word slot: Some((word, off_x, off_y)) when the word took the direct
    // write path, None when skipped (hidden/reveal) or composited.
    let mut deco_words: Vec<Option<(WordLayout, f64, f64)>> = vec![None; typography.words.len()];
    let skip_style_decoration = consolidate_style_deco;

    // two-pass clip-wide shadow underlay (R2 fix) - collect prepared words so PASS 1 and PASS 2 share geometry
    struct Prepared {
        word: WordLayout,
        opacity: f64,
        off_x: f64,
        off_y: f64,
        scale: f64,
        rotation: f64,
        blur: f64,
        reveal: Option<f64>,
        is_direct: bool,
        visible: bool,
    }
    let mut prepared: Vec<Option<Prepared>> = (0..typography.words.len()).map(|_| None).collect();
    for (word_pos, word) in typography.words.iter().enumerate() {
        let mut eff = word.clone();
        if let Some(c) = word.color_override {
            eff.color = format!("#{:02x}{:02x}{:02x}{:02x}", c[0], c[1], c[2], c[3]);
        }
        if let Some(w) = word.font_weight_override {
            eff.font_weight = w;
        }
        if let Some(s) = word.font_size_override {
            eff.font_size = s;
        }
        if let Some(f) = &word.font_family_override {
            eff.font_family = f.clone();
        }
        if let Some(b) = &word.background_color_override {
            eff.background_color = Some(b.clone());
        }
        if let Some(o) = word.opacity_override {
            eff.opacity = o;
        }
        let mut opacity = clip_opacity * eff.opacity * eff.anim_opacity;
        if opacity <= 0.0 {
            continue;
        }
        let mut off_x = eff.anim_offset_x + eff.offset_x;
        let mut off_y = eff.anim_offset_y + eff.offset_y;
        let mut scale = if eff.anim_scale > 0.0 {
            eff.anim_scale
        } else {
            1.0
        } * eff.scale;
        let mut rotation = eff.rotation + eff.anim_rotation;
        let mut blur = eff.blur + eff.anim_blur;
        let mut dyn_reveal_cut: Option<f64> = None;
        let mut visible = true;
        if let Some(dyn_state) = &typography.dynamic {
            let ws = dyn_state.words.get(word_pos).copied().unwrap_or_default();
            if !ws.visible {
                visible = false;
            } else {
                let pivot = ((bx0 + bx1) * 0.5, (by0 + by1) * 0.5);
                let rad = dyn_state.container_rotation_deg.to_radians();
                let (cos_r, sin_r) = (rad.cos(), rad.sin());
                let dx = eff.x - pivot.0;
                let dy = eff.y - pivot.1;
                let mapped_cx = pivot.0
                    + (dx * cos_r - dy * sin_r) * dyn_state.container_scale
                    + dyn_state.container_translate_x;
                let mapped_cy = pivot.1
                    + (dx * sin_r + dy * cos_r) * dyn_state.container_scale
                    + dyn_state.container_translate_y;
                off_x += mapped_cx - eff.x;
                off_y += mapped_cy - eff.y;
                scale *= ws.scale * dyn_state.container_scale;
                rotation += ws.rotation_deg + dyn_state.container_rotation_deg;
                opacity *= ws.opacity * dyn_state.container_opacity;
                if let Some(cut) = ws.reveal_x {
                    let left = eff.x - eff.width * 0.5;
                    let right = eff.x + eff.width * 0.5;
                    if cut <= left {
                        visible = false;
                    } else if cut < right {
                        dyn_reveal_cut = Some(cut);
                    }
                }
                if opacity <= 0.0 {
                    visible = false;
                }
            }
        }
        if !visible {
            continue;
        }
        if ner_forensic::glyph_level_enabled() {
            tracing::debug!("[RENDERER_WORD] idx={} text=\"{}\" x={:.1} y={:.1} w={:.1} h={:.1} off_x={:.1} off_y={:.1} scale={:.2} opacity={:.2} font_size={:.1}", eff.index, eff.text, eff.x, eff.y, eff.width, eff.height, off_x, off_y, scale, opacity, eff.font_size);
        }
        let is_direct = rotation == 0.0 && blur <= 0.0;
        prepared[word_pos] = Some(Prepared {
            word: eff,
            opacity,
            off_x,
            off_y,
            scale,
            rotation,
            blur,
            reveal: dyn_reveal_cut,
            is_direct,
            visible: true,
        });
    }
    let mut direct_cache: Vec<Option<CachedDirect>> =
        (0..typography.words.len()).map(|_| None).collect();
    // PASS 1: clip-wide behind - per-word boxes + glow + glyph shadows for all direct words.
    for (word_pos, slot) in prepared.iter().enumerate() {
        let Some(p) = slot else {
            continue;
        };
        if !p.is_direct {
            continue;
        }
        let box_shadows: Vec<BoxShadow> = typography
            .shadow_layers
            .iter()
            .copied()
            .chain(
                p.word
                    .word_box
                    .as_ref()
                    .and_then(|b| b.shadow)
                    .iter()
                    .copied(),
            )
            .collect();
        if typography.caption_group_box.is_none() {
            if let Some(box_) = &p.word.word_box {
                if box_.enabled && box_.opacity > 0.0 {
                    for shadow in &box_shadows {
                        render_word_shadow(
                            canvas, canvas_w, canvas_h, &p.word, *shadow, p.off_x, p.off_y,
                        );
                    }
                    render_word_background(
                        canvas,
                        canvas_w,
                        canvas_h,
                        &p.word,
                        box_,
                        clip_opacity,
                        p.off_x,
                        p.off_y,
                    );
                }
            } else if let Some(ref bg) = p.word.background_color {
                if p.word.background_opacity > 0.0 {
                    if let Some(color) = parse_color(bg) {
                        let bx = WordBox {
                            enabled: true,
                            color,
                            opacity: p.word.background_opacity,
                            padding_x: 4.0,
                            padding_y: 2.0,
                            radius_tl: 0.0,
                            radius_tr: 0.0,
                            radius_bl: 0.0,
                            radius_br: 0.0,
                            blur: 0.0,
                            border: None,
                            shadow: None,
                            gradient: None,
                        };
                        for shadow in &box_shadows {
                            render_word_shadow(
                                canvas, canvas_w, canvas_h, &p.word, *shadow, p.off_x, p.off_y,
                            );
                        }
                        ROUTE_WORD_CALLS.with(|c| c.set(c.get() + 1));
                        render_box_at(
                            canvas,
                            canvas_w,
                            canvas_h,
                            &bx,
                            p.word.x + p.off_x + 4.0,
                            p.word.y + p.off_y + 2.0,
                            p.word.width,
                            p.word.height,
                            clip_opacity,
                        );
                    }
                }
            }
        }
        let weight = p.word.font_weight as u16;
        let font = match font_store.get_font(&p.word.font_family, weight, &p.word.font_style) {
            Some(f) => f,
            None => continue,
        };
        let matched = font_store.get_font_key(&p.word.font_family, weight, &p.word.font_style);
        let synthetic_bold = weight >= 700 && matched.as_ref().map(|k| k.weight) < Some(700);
        let synthetic_italic = p.word.font_style == "italic"
            && matched.as_ref().map(|k| k.style.as_str()) != Some("italic");
        let strokes: Vec<Stroke> = match p.word.word_stroke {
            Some(s) => vec![s],
            None if !typography.stroke_layers.is_empty() => typography.stroke_layers.clone(),
            None => typography.stroke.into_iter().collect(),
        };
        let outlines: Vec<Stroke> = match p.word.outline {
            Some(o) => vec![o],
            None if !typography.outline_layers.is_empty() => typography.outline_layers.clone(),
            None => Vec::new(),
        };
        let glows: Vec<Glow> = match p.word.word_glow {
            Some(g) => vec![
                g,
                Glow {
                    radius: g.radius * 0.4,
                    ..g
                },
            ],
            None if !typography.glow_layers.is_empty() => typography.glow_layers.clone(),
            None => typography.glow.into_iter().collect(),
        };
        let style_first = typography.glyph_shadow_layers.first();
        let per_word_override = match (&p.word.word_shadow, style_first) {
            (Some(w), Some(s0)) => (w.x, w.y, w.blur, w.color) != (s0.x, s0.y, s0.blur, s0.color),
            (Some(_), None) => true,
            _ => false,
        };
        let glyph_shadows: Vec<BoxShadow> = if per_word_override {
            p.word.word_shadow.iter().copied().collect()
        } else if !typography.glyph_shadow_layers.is_empty() {
            typography.glyph_shadow_layers.clone()
        } else {
            Vec::new()
        };
        let gradient = p
            .word
            .word_gradient
            .clone()
            .or_else(|| typography.text_gradient.clone());
        let max_glow = glows
            .iter()
            .map(|g| g.radius * p.scale)
            .fold(0.0f64, f64::max);
        let max_shadow = glyph_shadows
            .iter()
            .map(|s| s.blur * p.scale * 1.5 + s.x.abs().max(s.y.abs()) * p.scale)
            .fold(0.0f64, f64::max);
        let max_stroke = strokes.iter().map(|s| s.width * 0.5).fold(0.0f64, f64::max);
        let max_outline = outlines
            .iter()
            .map(|o| o.width * 0.5)
            .fold(0.0f64, f64::max);
        let pad = (max_glow.max(max_shadow).max(max_stroke).max(max_outline)).ceil() as i64 + 2;
        let Some(run) = build_word_run(
            &p.word,
            font,
            p.scale,
            p.off_x,
            p.off_y,
            synthetic_italic,
            typography.letter_spacing,
            typography.word_spacing,
            p.reveal,
            (bx0, by0, bx1, by1),
            canvas_w,
            canvas_h,
            pad,
        ) else {
            continue;
        };
        if !run.placed.is_empty() {
            for gl in &glows {
                let sigma = (gl.radius * p.scale) / 2.0;
                if sigma < 0.3 {
                    continue;
                }
                let mut m = run.base_mask.clone();
                blur_alpha_mask_f32(&mut m, run.rw, run.rh, sigma);
                composite_colorized_mask_at(
                    canvas,
                    canvas_w,
                    canvas_h,
                    &m,
                    run.rw,
                    run.rh,
                    run.rx0,
                    run.ry0,
                    gl.color,
                    (gl.amount * p.opacity).clamp(0.0, 1.0),
                    p.reveal,
                );
            }
            for sh in &glyph_shadows {
                let sa = (sh.color[3] as f64 / 255.0) * p.opacity;
                if sa <= 0.0 {
                    continue;
                }
                let sox = (sh.x * p.scale).round() as i64;
                let soy = (sh.y * p.scale).round() as i64;
                let mut m = run.base_mask.clone();
                if sh.blur > 0.0 {
                    let sigma = (sh.blur * p.scale) / 2.0;
                    if sigma >= 0.3 {
                        blur_alpha_mask_f32(&mut m, run.rw, run.rh, sigma);
                    }
                }
                let solid = [sh.color[0], sh.color[1], sh.color[2], 255u8];
                composite_colorized_mask_at(
                    canvas,
                    canvas_w,
                    canvas_h,
                    &m,
                    run.rw,
                    run.rh,
                    run.rx0 + sox,
                    run.ry0 + soy,
                    solid,
                    sa,
                    p.reveal,
                );
            }
        }
        direct_cache[word_pos] = Some(CachedDirect {
            word: p.word.clone(),
            opacity: p.opacity,
            off_x: p.off_x,
            off_y: p.off_y,
            scale: p.scale,
            bbox: (bx0, by0, bx1, by1),
            reveal: p.reveal,
            skip_deco: skip_style_decoration,
            strokes,
            outlines,
            glows: Vec::new(),
            shadows: Vec::new(),
            gradient,
            synthetic_bold,
            synthetic_italic,
            run,
        });
        crate::diag::trace_raster(clip_id, 0.0, 0.0);
    }
    // PASS 2: clip-wide front - strokes/outlines/fills in original order, composited words atomic.
    for (word_pos, slot) in prepared.iter().enumerate() {
        let Some(p) = slot else {
            continue;
        };
        if p.is_direct {
            let Some(cached) = direct_cache[word_pos].take() else {
                continue;
            };
            let run = &cached.run;
            if !run.placed.is_empty() {
                for st in &cached.strokes {
                    if st.width > 0.0 {
                        let w = (st.width * cached.scale * 0.5).max(0.5);
                        let mut m = run.base_mask.clone();
                        stamp_dilated(
                            &mut m,
                            run.rw,
                            run.rh,
                            &run.placed,
                            run.rx0 as f64,
                            run.ry0 as f64,
                            w,
                            cached.reveal,
                        );
                        composite_colorized_mask_at(
                            canvas,
                            canvas_w,
                            canvas_h,
                            &m,
                            run.rw,
                            run.rh,
                            run.rx0,
                            run.ry0,
                            st.color,
                            cached.opacity,
                            cached.reveal,
                        );
                    }
                }
                for ol in &cached.outlines {
                    if ol.width > 0.0 {
                        let w = (ol.width * cached.scale * 0.5).max(0.5);
                        let mut m = run.base_mask.clone();
                        stamp_dilated(
                            &mut m,
                            run.rw,
                            run.rh,
                            &run.placed,
                            run.rx0 as f64,
                            run.ry0 as f64,
                            w,
                            cached.reveal,
                        );
                        composite_colorized_mask_at(
                            canvas,
                            canvas_w,
                            canvas_h,
                            &m,
                            run.rw,
                            run.rh,
                            run.rx0,
                            run.ry0,
                            ol.color,
                            cached.opacity,
                            cached.reveal,
                        );
                    }
                }
                for (outline, sx, sy) in &run.placed {
                    let bounds = outline.px_bounds();
                    let color = match &cached.gradient {
                        Some(g) => {
                            let gc_x2 = run.cx
                                + ((*sx + bounds.width() as f64 * 0.5) - run.cx) * cached.scale;
                            let gc_y2 = run.cy
                                + ((*sy + bounds.height() as f64 * 0.5) - run.cy) * cached.scale;
                            gradient_color_at(g, gc_x2, gc_y2, cached.bbox)
                        }
                        None => parse_color(&cached.word.color).unwrap_or([255, 255, 255, 255]),
                    };
                    let bold_off = if cached.synthetic_bold {
                        (cached.word.font_size * 0.04).max(1.0) * cached.scale
                    } else {
                        0.0
                    };
                    composite_glyph(
                        canvas,
                        canvas_w,
                        canvas_h,
                        outline,
                        *sx,
                        *sy,
                        color,
                        cached.opacity,
                        cached.reveal,
                    );
                    if bold_off > 0.0 {
                        composite_glyph(
                            canvas,
                            canvas_w,
                            canvas_h,
                            outline,
                            sx + bold_off,
                            *sy,
                            color,
                            cached.opacity,
                            cached.reveal,
                        );
                        composite_glyph(
                            canvas,
                            canvas_w,
                            canvas_h,
                            outline,
                            sx - bold_off,
                            *sy,
                            color,
                            cached.opacity,
                            cached.reveal,
                        );
                    }
                }
            }
            if !cached.skip_deco {
                let word_deco = cached
                    .word
                    .decoration_override
                    .as_deref()
                    .map(str::to_ascii_lowercase)
                    .unwrap_or_default();
                let deco = if !word_deco.is_empty() && word_deco != "none" {
                    word_deco
                } else if cached.skip_deco {
                    "none".to_string()
                } else {
                    typography.text_decoration.to_ascii_lowercase()
                };
                if deco != "none" {
                    for token in deco.split_whitespace() {
                        render_word_decoration(
                            canvas,
                            canvas_w,
                            canvas_h,
                            &cached.word,
                            cached.opacity,
                            token,
                            &cached.word.color,
                            cached.off_x,
                            cached.off_y,
                            cached.scale,
                        );
                    }
                }
            }
            deco_words[word_pos] = Some((cached.word, cached.off_x, cached.off_y));
        } else {
            render_word_composited(
                canvas,
                canvas_w,
                canvas_h,
                &p.word,
                p.opacity,
                clip_opacity,
                typography,
                font_store,
                frame_idx,
                is_representative,
                p.off_x,
                p.off_y,
                p.scale,
                p.rotation,
                p.blur,
                (bx0, by0, bx1, by1),
                p.reveal,
                false,
            );
            crate::diag::trace_raster(clip_id, p.rotation, p.blur);
        }
    }
    // Line-continuous style-decoration pass: maximal runs of adjacent
    // direct-path words on the same line, one line per run per decoration
    // token. A hidden or composited word breaks the run (its decoration was
    // drawn per-word, transformed with the word).
    if consolidate_style_deco {
        let mut run: Vec<(&WordLayout, f64, f64)> = Vec::new();
        for slot in deco_words.iter() {
            let Some((word, off_x, off_y)) = slot else {
                flush_deco_run(
                    canvas,
                    canvas_w,
                    canvas_h,
                    &mut run,
                    style_deco.as_str(),
                    clip_opacity,
                );
                continue;
            };
            if let Some((prev, _, _)) = run.last() {
                if prev.line_index != word.line_index {
                    flush_deco_run(
                        canvas,
                        canvas_w,
                        canvas_h,
                        &mut run,
                        style_deco.as_str(),
                        clip_opacity,
                    );
                }
            }
            run.push((word, *off_x, *off_y));
        }
        flush_deco_run(
            canvas,
            canvas_w,
            canvas_h,
            &mut run,
            style_deco.as_str(),
            clip_opacity,
        );
    }
    // Composite stage: the rasterized layer is now handed to the compositor
    // (direct canvas write on the CPU path; upload in the GPU executor).
    crate::diag::trace_composite(clip_id);

    let g = ROUTE_GROUP_CALLS.with(|c| c.get());
    let w = ROUTE_WORD_CALLS.with(|c| c.get());
    let verdict = if g > 0 && w == 0 {
        "OK: unified group-box path (Path A) only"
    } else if g == 0 && w > 0 {
        "OK: unified per-word box path (Path B deleted — single render_box_at)"
    } else if g > 0 && w > 0 {
        "MIXED: both paths fired"
    } else {
        "NO_BOX_DRAWN"
    };
    if route_diagnostics_enabled() {
        emit_route(format!(
            "[TEXT_RENDER_ROUTE_SUMMARY] clip_id={} group_box_draw_calls={} per_word_box_draw_calls={} verdict={}",
            clip_id, g, w, verdict
        ));
    }

    ner_forensic::flush_glyph_metrics(frame_idx);
}

/// Render a single word primitive (shadow, background, glyphs/fallback and
/// decoration) directly into `canvas`, centered on `word.x + off_x`,
/// `word.y + off_y` (word.x/y are the word's center point).
#[allow(clippy::too_many_arguments)]
fn render_word_block(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    word: &WordLayout,
    opacity: f64,
    clip_opacity: f64,
    typography: &EvaluatedTypography,
    font_store: &FontStore,
    frame_idx: u64,
    is_representative: bool,
    off_x: f64,
    off_y: f64,
    scale: f64,
    bbox: (f64, f64, f64, f64),
    reveal_cut_x: Option<f64>,
    skip_style_decoration: bool,
) {
    // Render word background (box model, with shadow layers behind it).
    // When a unified caption group box is present the evaluator has collapsed all
    // per-word backgrounds into it (`caption_group_box`), so per-word backgrounds
    // must be suppressed here — otherwise the clip-level `boxColor` (which the
    // evaluator inherits into every word's `background_color`) would repaint one
    // box per word on top of the single unified box, defeating the fix.
    let shadows: Vec<BoxShadow> = typography
        .shadow_layers
        .iter()
        .copied()
        .chain(
            word.word_box
                .as_ref()
                .and_then(|b| b.shadow)
                .iter()
                .copied(),
        )
        .collect();

    if typography.caption_group_box.is_none() {
        if let Some(box_) = &word.word_box {
            if box_.enabled && box_.opacity > 0.0 {
                for shadow in &shadows {
                    render_word_shadow(canvas, canvas_w, canvas_h, word, *shadow, off_x, off_y);
                }
                render_word_background(
                    canvas,
                    canvas_w,
                    canvas_h,
                    word,
                    box_,
                    clip_opacity,
                    off_x,
                    off_y,
                );
            }
        } else if let Some(ref bg_color) = word.background_color {
            if word.background_opacity > 0.0 {
                if let Some(color) = parse_color(bg_color) {
                    // One path only: a bare per-word `background_color` (Preview
                    // word-highlight with no full box model) is drawn by the same
                    // unified `render_box_at` the box-model path uses. The legacy
                    // highlight box was NOT symmetric padding: it anchored its
                    // top-left at `center - (w/2, h/2)` and added `+8`/`+4` only on
                    // the right/bottom, i.e. it was shifted `+4`/`+2` from the
                    // word centre. We reproduce that exact geometry so deleting
                    // the legacy solid-rect fill changes no export pixels.
                    let box_ = WordBox {
                        enabled: true,
                        color,
                        opacity: word.background_opacity,
                        padding_x: 4.0,
                        padding_y: 2.0,
                        radius_tl: 0.0,
                        radius_tr: 0.0,
                        radius_bl: 0.0,
                        radius_br: 0.0,
                        blur: 0.0,
                        border: None,
                        shadow: None,
                        gradient: None,
                    };
                    for shadow in &shadows {
                        render_word_shadow(canvas, canvas_w, canvas_h, word, *shadow, off_x, off_y);
                    }
                    ROUTE_WORD_CALLS.with(|c| c.set(c.get() + 1));
                    render_box_at(
                        canvas,
                        canvas_w,
                        canvas_h,
                        &box_,
                        word.x + off_x + 4.0,
                        word.y + off_y + 2.0,
                        word.width,
                        word.height,
                        clip_opacity,
                    );
                }
            }
        }
    }

    // Get font for this word with the resolved per-word font style.
    let weight = word.font_weight as u16;
    let font = font_store.get_font(&word.font_family, weight, &word.font_style);

    // Detect when the requested weight/style had to fall back to a lighter /
    // upright face so we can synthesize faux-bold / faux-italic.
    let matched = font_store.get_font_key(&word.font_family, weight, &word.font_style);
    let synthetic_bold = weight >= 700 && matched.as_ref().map(|k| k.weight) < Some(700);
    let synthetic_italic =
        word.font_style == "italic" && matched.as_ref().map(|k| k.style.as_str()) != Some("italic");

    if let Some(font) = font {
        // Resolved effect layers: per-word overrides win over the style arrays.
        let strokes: Vec<Stroke> = match word.word_stroke {
            Some(s) => vec![s],
            None if !typography.stroke_layers.is_empty() => typography.stroke_layers.clone(),
            None => typography.stroke.into_iter().collect(),
        };
        // Outline effect layers (effects.outline / wordOutlines). Preview
        // renders them as a transparent-fill wrapper span carrying a CENTERED
        // `-webkit-text-stroke` (caption-word-renderer.tsx:793-808), so only
        // the stroke's outer half is visible beyond the fill x the renderer
        // dilates by width/2 to match.
        let outlines: Vec<Stroke> = match word.outline {
            Some(o) => vec![o],
            None if !typography.outline_layers.is_empty() => typography.outline_layers.clone(),
            None => Vec::new(),
        };
        let glows: Vec<Glow> = match word.word_glow {
            Some(g) => {
                // Per-word glows are a caption-only surface and Preview paints
                // them through the same dual-stack loop as clip-level glows
                // (full radius + ×0.4 inner pass). The single Glow slot stores
                // the full-radius entry; derive the second pass here.
                vec![
                    g,
                    Glow {
                        radius: g.radius * 0.4,
                        ..g
                    },
                ]
            }
            None if !typography.glow_layers.is_empty() => typography.glow_layers.clone(),
            None => typography.glow.into_iter().collect(),
        };
        // Glyph text-shadow layers. Precedence (mirrors Preview):
        //   1. an explicit per-word shadow (`wordShadows` map) replaces the
        //      style stack entirely;
        //   2. otherwise ALL `effects.shadow` layers paint, in order.
        // Provenance: clip_eval stamps style layer[0] into `word_shadow`
        // ONLY when no per-word override exists, so word_shadow differing
        // from style[0] ? it IS a per-word override.
        let style_first = typography.glyph_shadow_layers.first();
        let per_word_override = match (&word.word_shadow, style_first) {
            (Some(w), Some(s0)) => (w.x, w.y, w.blur, w.color) != (s0.x, s0.y, s0.blur, s0.color),
            (Some(_), None) => true,
            _ => false,
        };
        let glyph_shadows: Vec<BoxShadow> = if per_word_override {
            word.word_shadow.iter().copied().collect()
        } else if !typography.glyph_shadow_layers.is_empty() {
            typography.glyph_shadow_layers.clone()
        } else {
            Vec::new()
        };
        let gradient = word
            .word_gradient
            .clone()
            .or_else(|| typography.text_gradient.clone());

        // Render with actual font glyphs
        render_word_with_font(
            canvas,
            canvas_w,
            canvas_h,
            word,
            font,
            opacity,
            font_store,
            &strokes,
            &outlines,
            gradient.as_ref(),
            &glows,
            &glyph_shadows,
            off_x,
            off_y,
            scale,
            bbox,
            synthetic_bold,
            synthetic_italic,
            typography.letter_spacing,
            typography.word_spacing,
            reveal_cut_x,
        );
    } else {
        // Effectively unreachable: `get_font` resolves every family to either
        // a loaded font or the bundled Inter fallback. Kept as a defensive
        // last resort (colored rectangles when the store is somehow empty).
        if is_representative {
            warn!(
                "[TEXT_FALLBACK] frame={} word='{}' no font found for family='{}' weight={}",
                frame_idx, word.text, word.font_family, weight
            );
        }
        render_word_fallback(canvas, canvas_w, canvas_h, word, opacity, off_x, off_y);
    }

    // Text decoration (underline / overline / line-through). Resolution order:
    // an explicit `wordDecorations` entry (decoration_override) wins — the
    // word span carries its own decoration in Preview; otherwise the
    // style-level decoration applies unless the line-continuous run pass
    // (draw_run_decoration) already drew it. The style-inherited
    // `word.underline`/`word.strikethrough` diagnostic flags are NOT consulted
    // here: the evaluator folds the style decoration into every word, so
    // reading them would double-draw and break consolidation.
    let word_deco = word
        .decoration_override
        .as_deref()
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let decoration = if !word_deco.is_empty() && word_deco != "none" {
        word_deco
    } else if skip_style_decoration {
        "none".to_string()
    } else {
        typography.text_decoration.to_ascii_lowercase()
    };
    if decoration != "none" {
        for token in decoration.split_whitespace() {
            render_word_decoration(
                canvas,
                canvas_w,
                canvas_h,
                word,
                opacity,
                token,
                &word.color,
                off_x,
                off_y,
                scale,
            );
        }
    }
}

/// Render a word that needs a composited pass — non-zero animation rotation
/// and/or per-word blur (e.g. wordReveal). The entire word primitive
/// (background, shadow, glyphs and decoration) is drawn into a temporary
/// buffer covering the word's bounding region, blurred and/or rotated around
/// the word centre, then composited back onto the canvas.
#[allow(clippy::too_many_arguments)]
fn render_word_composited(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    word: &WordLayout,
    opacity: f64,
    clip_opacity: f64,
    typography: &EvaluatedTypography,
    font_store: &FontStore,
    frame_idx: u64,
    is_representative: bool,
    off_x: f64,
    off_y: f64,
    scale: f64,
    rotation_deg: f64,
    blur_radius: f64,
    bbox: (f64, f64, f64, f64),
    reveal_cut_x: Option<f64>,
    skip_style_decoration: bool,
) {
    let (bx, by, bx1, by1) = word_block_bounds(word, typography, off_x, off_y, scale);
    let bx = bx - blur_radius;
    let by = by - blur_radius;
    let bx1 = bx1 + blur_radius;
    let by1 = by1 + blur_radius;
    let lw = (bx1 - bx).ceil().max(1.0) as u32;
    let lh = (by1 - by).ceil().max(1.0) as u32;

    let mut buffer = vec![0u8; (lw as usize) * (lh as usize) * 4];

    let mut shifted = word.clone();
    shifted.x -= bx;
    shifted.y -= by;

    render_word_block(
        &mut buffer,
        lw,
        lh,
        &shifted,
        opacity,
        clip_opacity,
        typography,
        font_store,
        frame_idx,
        is_representative,
        off_x,
        off_y,
        scale,
        (bbox.0 - bx, bbox.1 - by, bbox.2 - bx, bbox.3 - by),
        // The cut is an absolute canvas x; the shifted buffer starts at bx.
        reveal_cut_x.map(|c| c - bx),
        skip_style_decoration,
    );

    if blur_radius > 0.0 {
        let radius = (blur_radius.round() as u32).max(1);
        ner_effects::blur::gaussian_blur(&mut buffer, lw, lh, radius);
    }

    if rotation_deg != 0.0 {
        let center_x = word.x + off_x;
        let center_y = word.y + off_y;
        composite_rotated(
            canvas,
            canvas_w,
            canvas_h,
            &buffer,
            lw,
            lh,
            center_x,
            center_y,
            rotation_deg.to_radians(),
        );
    } else {
        composite_rect(canvas, canvas_w, canvas_h, &buffer, lw, lh, bx, by);
    }
}

/// Composite `src` (an `lw`x`lh` RGBA buffer) into `canvas` at `(dst_x, dst_y)`
/// with source-over alpha compositing.
fn composite_rect(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    src: &[u8],
    src_w: u32,
    src_h: u32,
    dst_x: f64,
    dst_y: f64,
) {
    for y in 0..src_h {
        for x in 0..src_w {
            let si = ((y * src_w + x) * 4) as usize;
            let src_a = src[si + 3] as f64 / 255.0;
            if src_a <= 0.0 {
                continue;
            }
            let px = dst_x as i64 + x as i64;
            let py = dst_y as i64 + y as i64;
            if px < 0 || px >= canvas_w as i64 || py < 0 || py >= canvas_h as i64 {
                continue;
            }
            let idx = ((py as u32 * canvas_w + px as u32) * 4) as usize;
            let dst_a = canvas[idx + 3] as f64 / 255.0;
            let out_a = src_a + dst_a * (1.0 - src_a);
            if out_a > 0.0 {
                canvas[idx] = ((src[si] as f64 * src_a
                    + canvas[idx] as f64 * dst_a * (1.0 - src_a))
                    / out_a) as u8;
                canvas[idx + 1] = ((src[si + 1] as f64 * src_a
                    + canvas[idx + 1] as f64 * dst_a * (1.0 - src_a))
                    / out_a) as u8;
                canvas[idx + 2] = ((src[si + 2] as f64 * src_a
                    + canvas[idx + 2] as f64 * dst_a * (1.0 - src_a))
                    / out_a) as u8;
                canvas[idx + 3] = (out_a * 255.0) as u8;
            }
        }
    }
}

/// Bounding region (in canvas coordinates) covering the full word primitive:
/// glyphs/decoration, background box (padding + border), shadow, plus padding
/// for scaled glyphs, stroke, glow and font overhang.
///
/// The container-level animation transform (`typography.dynamic`) is applied
/// here too x `render_text` folds it into every word's offset/scale, so a
/// bounds region computed from STATIC positions would clip both glyphs and the
/// group box whenever an entrance/container animation is mid-flight.
fn dynamic_container_xform(
    typography: &EvaluatedTypography,
) -> Option<(f64, f64, f64, f64, f64, f64, f64)> {
    let dyn_state = typography.dynamic.as_ref()?;
    if typography.words.is_empty() {
        return None;
    }
    let (bx0, by0, bx1, by1) = typography.words.iter().fold(
        (f64::MAX, f64::MAX, f64::MIN, f64::MIN),
        |(x0, y0, x1, y1), w| {
            (
                x0.min(w.x - w.width * 0.5),
                y0.min(w.y - w.height * 0.5),
                x1.max(w.x + w.width * 0.5),
                y1.max(w.y + w.height * 0.5),
            )
        },
    );
    let rad = dyn_state.container_rotation_deg.to_radians();
    Some((
        (bx0 + bx1) * 0.5,
        (by0 + by1) * 0.5,
        rad.cos(),
        rad.sin(),
        dyn_state.container_scale,
        dyn_state.container_translate_x,
        dyn_state.container_translate_y,
    ))
}

/// Map one point through the container similarity returned by
/// [`dynamic_container_xform`] (identical math to the per-word mapping in
/// `render_text`).
fn apply_container_xform(x: f64, y: f64, xf: &(f64, f64, f64, f64, f64, f64, f64)) -> (f64, f64) {
    let (px, py, cos_r, sin_r, scale, tx, ty) = *xf;
    let dx = x - px;
    let dy = y - py;
    (
        px + (dx * cos_r - dy * sin_r) * scale + tx,
        py + (dx * sin_r + dy * cos_r) * scale + ty,
    )
}

/// Expand an axis-aligned bounds rect to cover its image under the container
/// similarity (conservative AABB over the four transformed corners).
fn expand_bounds_by_container(
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    xf: &(f64, f64, f64, f64, f64, f64, f64),
) -> (f64, f64, f64, f64) {
    let corners = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)];
    let mut nx0 = f64::MAX;
    let mut ny0 = f64::MAX;
    let mut nx1 = f64::MIN;
    let mut ny1 = f64::MIN;
    for (cx, cy) in corners {
        let (tx, ty) = apply_container_xform(cx, cy, xf);
        nx0 = nx0.min(tx);
        ny0 = ny0.min(ty);
        nx1 = nx1.max(tx);
        ny1 = ny1.max(ty);
    }
    (nx0, ny0, nx1, ny1)
}

fn word_block_bounds(
    word: &WordLayout,
    typography: &EvaluatedTypography,
    off_x: f64,
    off_y: f64,
    scale: f64,
) -> (f64, f64, f64, f64) {
    // When a unified caption group box is active, the per-word background
    // (padding/border/radius) and the box drop-shadow are drawn ONCE at the run
    // level (`draw_caption_group_background` / the GPU builder's group box).
    // The per-word raster texture must therefore contain only the glyph run
    // (plus any per-word stroke/glow) — never the box padding or the group's
    // shadow. Otherwise every word would re-draw its own padded/shadowed box.
    let group_box_active = typography.caption_group_box.is_some();
    let (pad_x, pad_y, border_w) = if group_box_active {
        (0.0, 0.0, 0.0)
    } else {
        // Resolved box geometry: padding + border from the word box model when
        // present. Legacy (box-less) backgrounds kept their +8/+4 padding — map
        // that to the equivalent resolved padding so the region still covers it.
        match &word.word_box {
            Some(b) => (b.padding_x, b.padding_y, b.border.map_or(0.0, |b| b.width)),
            None => (4.0, 2.0, 0.0),
        }
    };
    // Padding invariant: padding is RESOLVED by the evaluator (from the box
    // model, with containerPaddingX/Y as the legacy fallback), never a
    // renderer magic number. Negative or NaN padding would silently shift the
    // box away from Preview, so validate the resolved value in debug builds.
    if let Some(b) = &word.word_box {
        debug_assert!(
            b.padding_x >= 0.0
                && b.padding_y >= 0.0
                && b.padding_x.is_finite()
                && b.padding_y.is_finite(),
            "resolved box padding must be non-negative and finite, got ({}, {})",
            b.padding_x,
            b.padding_y
        );
    }
    let mut x0 = word.x + off_x - word.width * 0.5 - pad_x - border_w;
    let mut y0 = word.y + off_y - word.height * 0.5 - pad_y - border_w;
    let mut x1 = x0 + word.width + 2.0 * (pad_x + border_w);
    let mut y1 = y0 + word.height + 2.0 * (pad_y + border_w);

    // Glyph shadows (effects.shadow) live on the glyphs themselves — they
    // must expand the raster bounds even when a unified group box is active
    // (the group box only owns the BOX drop-shadow). Box shadows are skipped
    // when the group box draws them once at run level to avoid double-paint.
    // For composited (rotated/blurred) words the buffer is rotated around the
    // word center, so shadow extents must expand symmetrically to keep the
    // buffer centered; otherwise the glyph shifts off-center after rotation.
    let rot = word.rotation + word.anim_rotation;
    let blur_v = word.blur + word.anim_blur;
    let is_composited = rot != 0.0 || blur_v != 0.0;
    for shadow in typography
        .glyph_shadow_layers
        .iter()
        .chain(word.word_shadow.iter())
    {
        if is_composited {
            let dx = shadow.x.abs() + shadow.blur * 1.5;
            let dy = shadow.y.abs() + shadow.blur * 1.5;
            x0 -= dx;
            x1 += dx;
            y0 -= dy;
            y1 += dy;
        } else {
            let sx0 = x0 + shadow.x - shadow.blur * 1.5;
            let sy0 = y0 + shadow.y - shadow.blur * 1.5;
            x0 = x0.min(sx0);
            y0 = y0.min(sy0);
            x1 = x1.max(sx0 + word.width + 2.0 * (pad_x + border_w) + 2.0 * shadow.blur * 1.5);
            y1 = y1.max(sy0 + word.height + 2.0 * (pad_y + border_w) + 2.0 * shadow.blur * 1.5);
        }
    }
    if !group_box_active {
        for shadow in typography
            .shadow_layers
            .iter()
            .chain(word.word_box.as_ref().and_then(|b| b.shadow).iter())
        {
            let sx0 = x0 + shadow.x - shadow.blur * 1.5;
            let sy0 = y0 + shadow.y - shadow.blur * 1.5;
            x0 = x0.min(sx0);
            y0 = y0.min(sy0);
            x1 = x1.max(sx0 + word.width + 2.0 * (pad_x + border_w) + 2.0 * shadow.blur * 1.5);
            y1 = y1.max(sy0 + word.height + 2.0 * (pad_y + border_w) + 2.0 * shadow.blur * 1.5);
        }
    }

    let spread = (scale - 1.0).abs() * word.width.max(word.height) * 0.5;
    // Per-word stroke/glow overrides win over the style layer arrays.
    let stroke_w = word
        .word_stroke
        .map_or_else(
            || {
                typography
                    .stroke_layers
                    .iter()
                    .map(|s| s.width)
                    .fold(0.0, f64::max)
            },
            |s| s.width,
        )
        .max(typography.stroke.map_or(0.0, |s| s.width));
    let glow_r = word
        .word_glow
        .map_or_else(
            || {
                typography
                    .glow_layers
                    .iter()
                    .map(|g| g.radius)
                    .fold(0.0, f64::max)
            },
            |g| g.radius,
        )
        .max(typography.glow.map_or(0.0, |g| g.radius));
    // Outline effect extends a full width OUTSIDE the glyph edge — same
    // override rule as strokes (per-word > style layers).
    let outline_w = word.outline.map_or_else(
        || {
            typography
                .outline_layers
                .iter()
                .map(|s| s.width)
                .fold(0.0, f64::max)
        },
        |o| o.width,
    );
    let pad = spread + stroke_w + glow_r + outline_w + word.font_size * 0.5 + 2.0;

    let (bx0, by0, bx1, by1) = (x0 - pad, y0 - pad, x1 + pad, y1 + pad);
    match dynamic_container_xform(typography) {
        Some(xf) => expand_bounds_by_container(bx0, by0, bx1, by1, &xf),
        None => (bx0, by0, bx1, by1),
    }
}

/// Composite `src` (an `lw`x`lh` RGBA buffer) into `canvas` rotated by
/// `angle_rad` around `(center_x, center_y)` using inverse-mapped bilinear
/// sampling.
fn composite_rotated(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    src: &[u8],
    src_w: u32,
    src_h: u32,
    center_x: f64,
    center_y: f64,
    angle_rad: f64,
) {
    let cos_a = angle_rad.cos();
    let sin_a = angle_rad.sin();
    let src_cx = src_w as f64 * 0.5;
    let src_cy = src_h as f64 * 0.5;

    let half_w = src_w as f64 * 0.5;
    let half_h = src_h as f64 * 0.5;
    let rx = half_w * cos_a.abs() + half_h * sin_a.abs();
    let ry = half_w * sin_a.abs() + half_h * cos_a.abs();

    let x0 = (center_x - rx).floor() as i64;
    let y0 = (center_y - ry).floor() as i64;
    let x1 = (center_x + rx).ceil() as i64;
    let y1 = (center_y + ry).ceil() as i64;

    for py in y0..y1 {
        for px in x0..x1 {
            if px < 0 || px >= canvas_w as i64 || py < 0 || py >= canvas_h as i64 {
                continue;
            }

            let dx = px as f64 - center_x;
            let dy = py as f64 - center_y;
            let sx = cos_a * dx + sin_a * dy + src_cx;
            let sy = -sin_a * dx + cos_a * dy + src_cy;
            if sx < -0.5 || sy < -0.5 || sx >= src_w as f64 + 0.5 || sy >= src_h as f64 + 0.5 {
                continue;
            }

            let sx_clamped = sx.clamp(0.0, (src_w - 1) as f64);
            let sy_clamped = sy.clamp(0.0, (src_h - 1) as f64);
            let x0i = sx_clamped.floor() as usize;
            let y0i = sy_clamped.floor() as usize;
            let x1i = (x0i + 1).min(src_w as usize - 1);
            let y1i = (y0i + 1).min(src_h as usize - 1);
            let fx = sx_clamped - x0i as f64;
            let fy = sy_clamped - y0i as f64;

            let i00 = (y0i * src_w as usize + x0i) * 4;
            let i10 = (y0i * src_w as usize + x1i) * 4;
            let i01 = (y1i * src_w as usize + x0i) * 4;
            let i11 = (y1i * src_w as usize + x1i) * 4;

            let mut r = 0.0f64;
            let mut g = 0.0f64;
            let mut b = 0.0f64;
            let mut a = 0.0f64;
            for c in 0..4 {
                let v00 = src[i00 + c] as f64;
                let v10 = src[i10 + c] as f64;
                let v01 = src[i01 + c] as f64;
                let v11 = src[i11 + c] as f64;
                let top = v00 * (1.0 - fx) + v10 * fx;
                let bot = v01 * (1.0 - fx) + v11 * fx;
                let v = top * (1.0 - fy) + bot * fy;
                match c {
                    0 => r = v,
                    1 => g = v,
                    2 => b = v,
                    _ => a = v,
                }
            }

            let src_a = a / 255.0;
            if src_a <= 0.0 {
                continue;
            }
            let idx = ((py as u32 * canvas_w + px as u32) * 4) as usize;
            let dst_a = canvas[idx + 3] as f64 / 255.0;
            let out_a = src_a + dst_a * (1.0 - src_a);
            if out_a > 0.0 {
                canvas[idx] =
                    ((r * src_a + canvas[idx] as f64 * dst_a * (1.0 - src_a)) / out_a) as u8;
                canvas[idx + 1] =
                    ((g * src_a + canvas[idx + 1] as f64 * dst_a * (1.0 - src_a)) / out_a) as u8;
                canvas[idx + 2] =
                    ((b * src_a + canvas[idx + 2] as f64 * dst_a * (1.0 - src_a)) / out_a) as u8;
                canvas[idx + 3] = (out_a * 255.0) as u8;
            }
        }
    }
}

/// Composite a single glyph at `px`,`py` (top-left of its pixel bounds) into the
/// canvas with `color` and a per-glyph coverage multiplier.
///
/// `reveal_cut_x` x reveal technology mask (horizontal wipe): pixels at or
/// right of the cut are skipped, giving a pixel-exact CSS `clip-path: inset`
/// equivalent. `None` = unmasked.
#[allow(clippy::too_many_arguments)]
fn composite_glyph(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    outline: &ab_glyph::OutlinedGlyph,
    px: f64,
    py: f64,
    color: [u8; 4],
    opacity: f64,
    reveal_cut_x: Option<f64>,
) {
    outline.draw(|x, y, coverage| {
        let ax = px as i64 + x as i64;
        let ay = py as i64 + y as i64;

        if ax < 0 || ax >= canvas_w as i64 || ay < 0 || ay >= canvas_h as i64 {
            return;
        }

        // Reveal wipe: exact per-pixel column cut.
        if let Some(cut) = reveal_cut_x {
            if ax as f64 >= cut {
                return;
            }
        }

        // Pixel coverage is a fraction of the pixel; ab_glyph can report values
        // above 1.0 where a glyph's contours overlap in the same pixel (e.g.
        // counters). Clamp so a single glyph pass never exceeds the requested
        // opacity — matches browser rasterization, keeps alpha ≤ opacity * 255.
        let src_a = coverage.clamp(0.0, 1.0) * opacity as f32;
        if src_a <= 0.0 {
            return;
        }

        let idx = ((ay as u32 * canvas_w + ax as u32) * 4) as usize;
        if idx + 3 >= canvas.len() {
            return;
        }

        let dst_a = canvas[idx + 3] as f64 / 255.0;
        let out_a = src_a as f64 + dst_a * (1.0 - src_a as f64);
        if out_a > 0.0 {
            canvas[idx] = ((color[0] as f64 * src_a as f64
                + canvas[idx] as f64 * dst_a * (1.0 - src_a as f64))
                / out_a) as u8;
            canvas[idx + 1] = ((color[1] as f64 * src_a as f64
                + canvas[idx + 1] as f64 * dst_a * (1.0 - src_a as f64))
                / out_a) as u8;
            canvas[idx + 2] = ((color[2] as f64 * src_a as f64
                + canvas[idx + 2] as f64 * dst_a * (1.0 - src_a as f64))
                / out_a) as u8;
            canvas[idx + 3] = (out_a * 255.0) as u8;
        }
    });
}

/// Stamp a glyph's coverage into a single-channel alpha mask (union/max of
/// overlapping coverage). Coordinates are top-left of the glyph's pixel bounds
/// in mask space. `cut_x` optionally clips columns at/right of a reveal wipe
/// (already in mask space).
fn stamp_glyph_alpha(
    mask: &mut [f32],
    mask_w: u32,
    mask_h: u32,
    outline: &ab_glyph::OutlinedGlyph,
    px: f64,
    py: f64,
    cut_x: Option<f64>,
) {
    outline.draw(|x, y, coverage| {
        let ax = px as i64 + x as i64;
        let ay = py as i64 + y as i64;
        if ax < 0 || ax >= mask_w as i64 || ay < 0 || ay >= mask_h as i64 {
            return;
        }
        if let Some(cut) = cut_x {
            if ax as f64 >= cut {
                return;
            }
        }
        let c = coverage.clamp(0.0, 1.0);
        let i = (ay as u32 * mask_w + ax as u32) as usize;
        if i < mask.len() && mask[i] < c {
            // Union semantics: overlapping contours never exceed full alpha.
            mask[i] = c;
        }
    });
}

/// One horizontal box-blur pass over a single-channel FLOAT mask with clamped
/// edges. O(n) via a running sum x cost is independent of the radius, so large
/// glow radii stay cheap. Float accumulators are essential: an integer mask
/// truncates a thin-glyph line to zero inside a large window (the mass must be
/// preserved like CSS's float convolution).
fn box_blur_h_f32(src: &[f32], dst: &mut [f32], w: u32, h: u32, r: u32) {
    let r = r as i64;
    let count = (2 * r + 1) as f32;
    for y in 0..h as i64 {
        let row = (y * w as i64) as usize;
        let mut sum: f32 = 0.0;
        for dx in -r..=r {
            let cx = dx.clamp(0, w as i64 - 1);
            sum += src[row + cx as usize];
        }
        for x in 0..w as i64 {
            dst[row + x as usize] = sum / count;
            let out_x = (x - r).clamp(0, w as i64 - 1);
            let in_x = (x + r + 1).clamp(0, w as i64 - 1);
            sum += src[row + in_x as usize] - src[row + out_x as usize];
        }
    }
}

/// Vertical counterpart of [`box_blur_h_f32`].
fn box_blur_v_f32(src: &[f32], dst: &mut [f32], w: u32, h: u32, r: u32) {
    let r = r as i64;
    let count = (2 * r + 1) as f32;
    for x in 0..w as i64 {
        let mut sum: f32 = 0.0;
        for dy in -r..=r {
            let cy = dy.clamp(0, h as i64 - 1);
            sum += src[(cy * w as i64 + x) as usize];
        }
        for y in 0..h as i64 {
            dst[(y * w as i64 + x) as usize] = sum / count;
            let out_y = (y - r).clamp(0, h as i64 - 1);
            let in_y = (y + r + 1).clamp(0, h as i64 - 1);
            sum += src[(in_y * w as i64 + x) as usize] - src[(out_y * w as i64 + x) as usize];
        }
    }
}

/// Box widths for a 3-pass box blur approximating a gaussian of `sigma`
/// (standard Ivan Kutskir construction). Widths are odd.
fn boxes_for_gauss(sigma: f64) -> [u32; 3] {
    let n = 3.0f64;
    let w_ideal = (12.0 * sigma * sigma / n + 1.0).sqrt();
    let mut wl = w_ideal.floor();
    if wl % 2.0 == 0.0 {
        wl -= 1.0;
    }
    if wl < 1.0 {
        wl = 1.0;
    }
    let wu = wl + 2.0;
    let m_ideal = (12.0 * sigma * sigma - n * wl * wl - 4.0 * n * wl - 3.0 * n) / (-4.0 * wl - 4.0);
    let m = m_ideal.round().clamp(0.0, n);
    let mut out = [0u32; 3];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = (if (i as f64) < m { wl } else { wu }) as u32;
    }
    out
}

/// Approximate a gaussian blur of `sigma` on a single-channel alpha mask using
/// three box passes (central limit theorem). The mask holds 0..=1 coverage
/// (f32) so thin strokes keep their integrated energy exactly like CSS's
/// float convolution. In place.
fn blur_alpha_mask_f32(mask: &mut Vec<f32>, w: u32, h: u32, sigma: f64) {
    if sigma <= 0.0 || mask.is_empty() {
        return;
    }
    let boxes = boxes_for_gauss(sigma);
    let mut tmp: Vec<f32> = vec![0.0; mask.len()];
    for bw in boxes {
        let r = bw.saturating_sub(1) / 2;
        if r == 0 {
            continue;
        }
        box_blur_h_f32(mask, &mut tmp, w, h, r);
        box_blur_v_f32(&tmp, mask, w, h, r);
    }
}

/// Composite a blurred, colorized alpha mask onto the RGBA canvas
/// (straight-alpha source-over), honoring the reveal-wipe cut.
///
/// The `+0.5` dither breaks the u8 quantization alignment: a uniform low-
/// alpha region would otherwise quantize EVERY pixel to the same nearest
/// level, producing visible 8-bit contour bands on large soft glows/shadows
/// (banding). A spatially-varying ±0.5 offset spreads the quantization error
/// across neighboring pixels — perceived smoothness matches Chrome's
/// dithered shadow compositing at zero memory cost.
fn composite_colorized_mask(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    mask: &[f32],
    mask_w: u32,
    mask_h: u32,
    ox: u32,
    oy: u32,
    color: [u8; 4],
    alpha: f64,
    reveal_cut_x: Option<f64>,
) {
    composite_colorized_mask_at(
        canvas,
        canvas_w,
        canvas_h,
        mask,
        mask_w,
        mask_h,
        ox as i64,
        oy as i64,
        color,
        alpha,
        reveal_cut_x,
    );
}

/// [`composite_colorized_mask`] with a SIGNED destination offset x glyph
/// text-shadows offset by negative x/y must not wrap or clip at the region
/// origin. Pixels landing outside the canvas are skipped.
fn composite_colorized_mask_at(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    mask: &[f32],
    mask_w: u32,
    mask_h: u32,
    ox: i64,
    oy: i64,
    color: [u8; 4],
    alpha: f64,
    reveal_cut_x: Option<f64>,
) {
    if alpha <= 0.0 {
        return;
    }
    // Ordered (Bayer 4x4) dither matrix, range -0.5..0.5 applied to the
    // final 0..255 rounding.
    const BAYER: [f64; 16] = [
        -0.375, 0.125, -0.25, 0.25, 0.125, -0.125, 0.375, -0.25, -0.25, 0.375, -0.125, 0.125, 0.25,
        -0.25, 0.125, -0.375,
    ];
    for my in 0..mask_h {
        let cy = oy + my as i64;
        if cy < 0 {
            continue;
        }
        if cy >= canvas_h as i64 {
            break;
        }
        for mx in 0..mask_w {
            let cx = ox + mx as i64;
            if cx < 0 {
                continue;
            }
            if cx >= canvas_w as i64 {
                break;
            }
            if let Some(cut) = reveal_cut_x {
                if cx as f64 >= cut {
                    continue;
                }
            }
            let m = mask[(my * mask_w + mx) as usize] as f64;
            let src_a = m * alpha;
            if src_a <= 0.0 {
                continue;
            }
            let idx = ((cy * canvas_w as i64 + cx) * 4) as usize;
            if idx + 3 >= canvas.len() {
                continue;
            }
            let dst_a = canvas[idx + 3] as f64 / 255.0;
            let out_a = src_a + dst_a * (1.0 - src_a);
            let dither = BAYER[(((cy & 3) << 2) | (cx & 3)) as usize];
            let d = 1.0 - src_a;
            let write = |c: f64, old: u8| -> u8 {
                let v = (c * src_a + old as f64 * dst_a * d) / out_a * 255.0 + dither;
                v.round().clamp(0.0, 255.0) as u8
            };
            canvas[idx] = write(color[0] as f64, canvas[idx]);
            canvas[idx + 1] = write(color[1] as f64, canvas[idx + 1]);
            canvas[idx + 2] = write(color[2] as f64, canvas[idx + 2]);
            canvas[idx + 3] = (out_a * 255.0 + dither).round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// Linear interpolation between two RGBA colors.
fn lerp_color(a: [u8; 4], b: [u8; 4], t: f64) -> [u8; 4] {
    let t = t.clamp(0.0, 1.0);
    [
        (a[0] as f64 + (b[0] as f64 - a[0] as f64) * t) as u8,
        (a[1] as f64 + (b[1] as f64 - a[1] as f64) * t) as u8,
        (a[2] as f64 + (b[2] as f64 - a[2] as f64) * t) as u8,
        (a[3] as f64 + (b[3] as f64 - a[3] as f64) * t) as u8,
    ]
}

/// Compute the gradient color for a point inside the text block box.
fn gradient_color_at(
    gradient: &TextGradient,
    x: f64,
    y: f64,
    bbox: (f64, f64, f64, f64),
) -> [u8; 4] {
    if gradient.stops.is_empty() {
        return [255, 255, 255, 255];
    }
    let (x0, y0, x1, y1) = bbox;
    let span_x = (x1 - x0).max(1.0);
    let span_y = (y1 - y0).max(1.0);

    let t = match gradient.kind.as_str() {
        "radial" => {
            let cx = (x0 + x1) * 0.5;
            let cy = (y0 + y1) * 0.5;
            let r = ((x1 - x0).max(y1 - y0)).max(1.0) * 0.5;
            ((x - cx).hypot(y - cy) / r).clamp(0.0, 1.0)
        }
        _ => {
            // Linear: project point onto the gradient axis, matching the CSS
            // `linear-gradient(<angle>)` convention. In CSS 0deg points to the
            // top, 90deg to the right, 180deg to the bottom. In our screen
            // coordinates (+y is down) that direction vector is
            // (sin θ, -cos θ). The gradient is anchored at the bbox CENTRE, with
            // the 0% stop at the corner opposite the direction, so t = 0.5 +
            // proj/span. (The old code used (cos, sin) from the top-left corner,
            // which rendered 90deg as vertical instead of horizontal.)
            let rad = gradient.angle.to_radians();
            let (dx, dy) = (rad.sin(), -rad.cos());
            let cx = (x0 + x1) * 0.5;
            let cy = (y0 + y1) * 0.5;
            let proj = (x - cx) * dx + (y - cy) * dy;
            let span = span_x * dx.abs() + span_y * dy.abs();
            if span > 0.0 {
                (0.5 + proj / span).clamp(0.0, 1.0)
            } else {
                0.5
            }
        }
    };

    let stops = &gradient.stops;
    if stops.len() == 1 {
        return stops[0].1;
    }
    // Find the two bounding stops and interpolate.
    let idx = stops
        .iter()
        .position(|(p, _)| *p >= t)
        .unwrap_or(stops.len() - 1)
        .max(1);
    let (p0, c0) = stops[idx - 1];
    let (p1, c1) = stops[idx];
    let span = (p1 - p0).max(1e-6);
    lerp_color(c0, c1, ((t - p0) / span).clamp(0.0, 1.0))
}

#[allow(clippy::too_many_arguments)]
fn render_word_with_font(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    word: &WordLayout,
    font: &FontRef<'static>,
    opacity: f64,
    _font_store: &FontStore,
    strokes: &[Stroke],
    outlines: &[Stroke],
    gradient: Option<&TextGradient>,
    glows: &[Glow],
    glyph_shadows: &[BoxShadow],
    off_x: f64,
    off_y: f64,
    scale: f64,
    bbox: (f64, f64, f64, f64),
    synthetic_bold: bool,
    synthetic_italic: bool,
    letter_spacing: f64,
    word_spacing: f64,
    reveal_cut_x: Option<f64>,
) {
    let base_color = parse_color(&word.color).unwrap_or([255, 255, 255, 255]);
    let ppem = (word.font_size * scale) as f32;
    let scaled_font = font.as_scaled(PxScale::from(ppem));

    // Faux-bold: when the requested weight (≥700) fell back to a lighter face,
    // thicken the glyphs by stamping them at a small horizontal offset. The
    // editor's Preview synthesizes bold the same way when no bold file ships.
    let bold_offset = if synthetic_bold {
        (word.font_size * 0.04).max(1.0) * scale
    } else {
        0.0
    };
    // Faux-italic: shear glyphs horizontally (oblique) when the requested italic
    // fell back to an upright face. 0.30 ≈ 16.7° matches the browser's faux
    // oblique for variable fonts (Inter Variable) and is visibly stronger
    // than the previous 0.22 (≈12.4°) so "italic" is unambiguously italic
    // even without a true Italic TTF. Explicit skew_x/y added on top.
    let slant = if synthetic_italic { 0.30 } else { 0.0 };
    let skew_x = (word.skew_x_deg * std::f64::consts::PI / 180.0).tan();
    let skew_y = (word.skew_y_deg * std::f64::consts::PI / 180.0).tan();

    // word.x/y are the CENTER point of the word (browser contract: the canvas
    // draws with textAlign=center / textBaseline=middle at word.x/word.y).
    let cx = word.x + off_x;
    let cy = word.y + off_y;

    // textBaseline="middle": place the font's em box (ascent..descent) centered
    // on word.y. ab_glyph ascent() is positive, descent() is negative, so the
    // baseline sits (ascent + descent) / 2 below the center point.
    let baseline_y =
        word.y + off_y + (scaled_font.ascent() as f64 + scaled_font.descent() as f64) * 0.5;

    // Horizontally center the run on word.x (textAlign=center). P1:
    // letter_spacing / word_spacing (formerly dead) are folded into the advance
    // so glyphs are spaced exactly as in Preview. Non-finite values are the
    // "unset" sentinel (Preview `letter-spacing: normal`); treat them as 0 so
    // NaN never leaks into glyph positioning.
    let ls = (if letter_spacing.is_finite() {
        letter_spacing
    } else {
        0.0
    }) * scale;
    let ws = (if word_spacing.is_finite() {
        word_spacing
    } else {
        0.0
    }) * scale;
    let n_chars = word.text.chars().count().max(1) as f64;
    let n_spaces = word.text.chars().filter(|c| c.is_whitespace()).count() as f64;
    let glyph_advance: f64 = word
        .text
        .chars()
        .map(|c| scaled_font.h_advance(font.glyph_id(c)) as f64)
        .sum();
    let total_advance: f64 = glyph_advance + ls * n_chars + ws * n_spaces;
    let mut cursor_x = word.x + off_x - total_advance * 0.5;

    // -- Pass 1: layout every glyph (transformed positions collected once so
    // the glow pass can operate on the whole run's alpha mask instead of
    // stamping per-glyph rings). --------------------------------------------
    let mut placed: Vec<(ab_glyph::OutlinedGlyph, f64, f64)> = Vec::new();
    for ch in word.text.chars() {
        let glyph_id = font.glyph_id(ch);
        let advance = scaled_font.h_advance(glyph_id);

        let glyph =
            glyph_id.with_scale_and_position(PxScale::from(ppem), ab_glyph::point(0.0, 0.0));
        if let Some(outline) = font.outline_glyph(glyph) {
            let bounds = outline.px_bounds();
            let glyph_x = cursor_x + bounds.min.x as f64;
            let glyph_y = baseline_y + bounds.min.y as f64;
            // Scale about the word center.
            let sx = cx + (glyph_x - cx) * scale;
            let sy = cy + (glyph_y - cy) * scale;
            // Faux-italic + explicit skew: shear each glyph about the word centre
            // (oblique transform). Horizontal shear uses (slant + skew_x); vertical
            // skew (skew_y) shears vertically. Formerly the skew fields were dead.
            let rel_x = sx - cx;
            let rel_y = sy - cy;
            let sx = sx + (slant + skew_x) * rel_y;
            let sy = sy + skew_y * rel_x;

            // Forensic: record this glyph's raster metrics (level 4).
            if ner_forensic::glyph_level_enabled() {
                ner_forensic::push_glyph(&ner_forensic::GlyphMetric {
                    char_: ch,
                    glyph_id: glyph_id.0,
                    advance,
                    bounds_min_x: bounds.min.x,
                    bounds_min_y: bounds.min.y,
                    bounds_width: bounds.width(),
                    bounds_height: bounds.height(),
                    x: sx,
                    y: sy,
                    ppem,
                    cursor_x,
                    baseline_y,
                });
            }

            placed.push((outline, sx, sy));
        }

        cursor_x += advance as f64 + ls + if ch.is_whitespace() { ws } else { 0.0 };
    }

    // -- Effect passes x CSS paint order on the whole run's silhouette ----
    // Preview paints every text-shadow/glow layer BEHIND the entire word span
    // (one `text-shadow` string per word span), so a later glyph can never
    // overdraw an earlier glyph's shadow or stroke. All layers therefore
    // operate on ONE run-wide alpha mask, painted bottom?top:
    //
    //   glow layers   (CSS `0 0 Bpx color` entries x gaussian sigma B/2)
    //   glyph shadows (CSS `X Y Bpx color` entries x blur + offset)
    //   strokes       (-webkit-text-stroke, centered ? W/2 visible outside)
    //   outline       (transparent-fill wrapper stroke ? W/2 outside,
    //                  caption-word-renderer.tsx:793-808)
    //   glyph fill
    //
    // The previous implementation stamped full glyphs per direction/ring on
    // the canvas: shadows used a hard 3-ring halo with arbitrary alpha falloff
    // plus a full-alpha core stamp (visibly wrong falloff), strokes/outlines
    // overdrawn per glyph, and multi-layer glow re-blurred an already-blurred
    // shared mask.
    if !placed.is_empty() {
        let max_glow = glows
            .iter()
            .map(|g| g.radius * scale)
            .fold(0.0f64, f64::max);
        let max_shadow_pad = glyph_shadows
            .iter()
            .map(|s| s.blur * scale * 1.5 + s.x.abs().max(s.y.abs()) * scale)
            .fold(0.0f64, f64::max);
        let max_stroke = strokes.iter().map(|s| s.width * 0.5).fold(0.0f64, f64::max);
        let max_outline = outlines
            .iter()
            .map(|o| o.width * 0.5)
            .fold(0.0f64, f64::max);
        let pad = (max_glow
            .max(max_shadow_pad)
            .max(max_stroke)
            .max(max_outline))
        .ceil() as i64
            + 2;

        // Tight pixel bounds of the run (in canvas coordinates). `placed`
        // positions are ALREADY the glyph-bounds top-left (Pass 1 folded
        // `px_bounds().min` in), and `OutlinedGlyph::draw` iterates 0-based
        // from that corner — so extents are [s, s + size], NOT s + min/max
        // (double-counting `min` put every effect layer one glyph-height too
        // high).
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for (outline, sx, sy) in &placed {
            let b = outline.px_bounds();
            let (x0, y0) = (*sx, *sy);
            let (x1, y1) = (sx + b.width() as f64, sy + b.height() as f64);
            min_x = min_x.min(x0);
            min_y = min_y.min(y0);
            max_x = max_x.max(x1);
            max_y = max_y.max(y1);
        }
        let rx0 = ((min_x.floor() as i64) - pad).max(0);
        let ry0 = ((min_y.floor() as i64) - pad).max(0);
        let rx1 = ((max_x.ceil() as i64) + pad).min(canvas_w as i64);
        let ry1 = ((max_y.ceil() as i64) + pad).min(canvas_h as i64);
        for (o, sx, sy) in &placed {
            let bb = o.px_bounds();
        }
        if rx1 > rx0 && ry1 > ry0 {
            let region_w = (rx1 - rx0) as u32;
            let region_h = (ry1 - ry0) as u32;
            // Single-channel coverage mask of the whole run, 0..=1 in f32.
            let mut base_mask: Vec<f32> = vec![0.0; (region_w as usize) * (region_h as usize)];
            for (outline, sx, sy) in &placed {
                stamp_glyph_alpha(
                    &mut base_mask,
                    region_w,
                    region_h,
                    outline,
                    *sx - rx0 as f64,
                    *sy - ry0 as f64,
                    reveal_cut_x.map(|c| c - rx0 as f64),
                );
            }

            // Gaussian-blur a FRESH copy of the run mask and colorize it at a
            // signed canvas offset. CSS text-shadow blur B  gaussian s B/2.
            macro_rules! paint_layer {
                ($mask:expr, $color:expr, $alpha:expr, $dx:expr, $dy:expr) => {
                    composite_colorized_mask_at(
                        canvas,
                        canvas_w,
                        canvas_h,
                        &$mask,
                        region_w,
                        region_h,
                        rx0 + $dx,
                        ry0 + $dy,
                        $color,
                        $alpha,
                        reveal_cut_x,
                    );
                };
            }

            // 1) Glow layers x each is an independent zero-offset blurred
            //    silhouette (bottom-most). The IR emits Preview's exact stack:
            //    two entries per editor layer with the caption clamp/factor
            //    baked in, so no per-layer mutation of a shared mask.
            for gl in glows {
                let sigma = (gl.radius * scale) / 2.0;
                if sigma < 0.3 {
                    continue;
                }
                let mut m = base_mask.clone();
                blur_alpha_mask_f32(&mut m, region_w, region_h, sigma);
                paint_layer!(
                    m,
                    gl.color,
                    (gl.amount * opacity).clamp(0.0, 1.0),
                    0i64,
                    0i64
                );
            }

            // 2) Glyph text-shadow layers (`effects.shadow` / wordShadows).
            for sh in glyph_shadows {
                let sa = (sh.color[3] as f64 / 255.0) * opacity;
                if sa <= 0.0 {
                    continue;
                }
                let sox = (sh.x * scale).round() as i64;
                let soy = (sh.y * scale).round() as i64;
                let mut m = base_mask.clone();
                if sh.blur > 0.0 {
                    let sigma = (sh.blur * scale) / 2.0;
                    if sigma >= 0.3 {
                        blur_alpha_mask_f32(&mut m, region_w, region_h, sigma);
                    }
                }
                let solid = [sh.color[0], sh.color[1], sh.color[2], 255u8];
                paint_layer!(m, solid, sa, sox, soy);
            }

            // 3) Stroke x centered like `-webkit-text-stroke`: dilate the run
            //    silhouette by width/2 into one accumulated mask, composite
            //    ONCE (per-glyph stamping let later glyphs overpaint earlier
            //    glyphs' stroke rings).
            for st in strokes {
                if st.width > 0.0 {
                    let w = (st.width * scale * 0.5).max(0.5);
                    let mut m = base_mask.clone();
                    stamp_dilated(
                        &mut m,
                        region_w,
                        region_h,
                        &placed,
                        rx0 as f64,
                        ry0 as f64,
                        w,
                        reveal_cut_x,
                    );
                    paint_layer!(m, st.color, opacity, 0i64, 0i64);
                }
            }

            // 4) Outline x Preview renders it as a transparent-fill wrapper
            //    span carrying `-webkit-text-stroke: <width>px` around the
            //    inner painted span (caption-word-renderer.tsx:793-808). A
            //    centered stroke shows only its OUTER half above the fill, so
            //    the visible ring extends width/2 beyond the glyph edge x NOT
            //    the full width the old dilation used (outline rendered 2
            //    thicker than Preview).
            for ol in outlines {
                if ol.width > 0.0 {
                    let w = (ol.width * scale * 0.5).max(0.5);
                    let mut m = base_mask.clone();
                    stamp_dilated(
                        &mut m,
                        region_w,
                        region_h,
                        &placed,
                        rx0 as f64,
                        ry0 as f64,
                        w,
                        reveal_cut_x,
                    );
                    paint_layer!(m, ol.color, opacity, 0i64, 0i64);
                }
            }
        }
    }

    // -- Main glyph pass (topmost x above every effect layer). -------------
    for (outline, sx, sy) in &placed {
        let bounds = outline.px_bounds();

        // Glyph center used for gradient color.
        let gc_x = cx + ((*sx + bounds.width() as f64 * 0.5) - cx) * scale;
        let gc_y = cy + ((*sy + bounds.height() as f64 * 0.5) - cy) * scale;

        let color = match gradient {
            Some(g) => gradient_color_at(g, gc_x, gc_y, bbox),
            None => base_color,
        };

        composite_glyph(
            canvas,
            canvas_w,
            canvas_h,
            outline,
            *sx,
            *sy,
            color,
            opacity,
            reveal_cut_x,
        );
        // Faux-bold: stamp the glyph a small offset to either side to thicken
        // strokes when no real bold face was loaded.
        if bold_offset > 0.0 {
            composite_glyph(
                canvas,
                canvas_w,
                canvas_h,
                outline,
                sx + bold_offset,
                *sy,
                color,
                opacity,
                reveal_cut_x,
            );
            composite_glyph(
                canvas,
                canvas_w,
                canvas_h,
                outline,
                sx - bold_offset,
                *sy,
                color,
                opacity,
                reveal_cut_x,
            );
        }
    }
}

/// Stamp every glyph of the run into `mask` offset around a circle of radius
/// `r` x a dilation used for stroke/outline rings. Union-max semantics keep
/// overlapping stamps from exceeding full coverage; compositing happens once
/// on the finished mask so later glyphs can't overdraw earlier rings.
fn stamp_dilated(
    mask: &mut [f32],
    mask_w: u32,
    mask_h: u32,
    placed: &[(ab_glyph::OutlinedGlyph, f64, f64)],
    rx0: f64,
    ry0: f64,
    r: f64,
    reveal_cut_x: Option<f64>,
) {
    const DIRS: u32 = 32;
    for k in 0..DIRS {
        let a = std::f64::consts::TAU * k as f64 / DIRS as f64;
        let (dx, dy) = (a.cos() * r, a.sin() * r);
        for (outline, sx, sy) in placed {
            stamp_glyph_alpha(
                mask,
                mask_w,
                mask_h,
                outline,
                sx - rx0 + dx,
                sy - ry0 + dy,
                reveal_cut_x.map(|c| c - rx0),
            );
        }
    }
}

/// Public canonical block bounds for a word, mirroring the renderer's own
/// rasterization region (including folded static transforms, rotation over-
/// extent and blur). Used by the render-graph builder to size the GPU raster
/// texture so no effect pixel is clipped.
pub fn word_block_bounds_for_trace(
    word: &WordLayout,
    typography: &EvaluatedTypography,
) -> (f64, f64, f64, f64) {
    // Legacy box-less invariant (Phase 4): for NORMAL Text/Caption exports the
    // evaluator always resolves a WordBox for any word that has a background
    // (`resolve_word_box` forces `enabled` when a legacy background color is
    // present). A word carrying a background but no box here means export raster
    // geometry would silently depend on the hardcoded +4/+2 legacy padding
    // instead of the resolved box model. Only directly-constructed WordLayouts
    // (unit tests) may skip the box, so this proves the legacy path is
    // unreachable for evaluated export geometry. Ping this if you hit it: the
    // word came from a clip that mixes a legacy background with a disabled box.
    // The unified caption group box is a legitimate case where a word carries
    // an inherited `background_color` but no per-word `word_box`: the background
    // is drawn once at the run level (see word_block_bounds / draw_caption_group_background).
    debug_assert!(
        word.word_box.is_some()
            || word.background_color.is_none()
            || typography.caption_group_box.is_some(),
        "legacy box-less padded background for word '{}': evaluated exports must resolve a WordBox",
        word.text
    );
    let off_x = word.anim_offset_x + word.offset_x;
    let off_y = word.anim_offset_y + word.offset_y;
    let scale = if word.anim_scale > 0.0 {
        word.anim_scale
    } else {
        1.0
    } * word.scale;
    let rotation = word.rotation + word.anim_rotation;
    let blur = word.blur + word.anim_blur;

    let (x0, y0, x1, y1) = word_block_bounds(word, typography, off_x, off_y, scale);

    // Rotation over-extent: a rotated rect needs extra margin equal to the
    // difference between its half-diagonal and half-min-extent, so the
    // rasterized texture holds the rotated word without clipping.
    let rot_pad = if rotation != 0.0 {
        let rad = rotation.to_radians();
        let ex = (x1 - x0) * 0.5;
        let ey = (y1 - y0) * 0.5;
        let nx = ex * rad.cos().abs() + ey * rad.sin().abs();
        let ny = ex * rad.sin().abs() + ey * rad.cos().abs();
        (nx - ex).max(ny - ey)
    } else {
        0.0
    };

    let pad = rot_pad + blur;
    match dynamic_container_xform(typography) {
        Some(xf) => expand_bounds_by_container(x0 - pad, y0 - pad, x1 + pad, y1 + pad, &xf),
        None => (x0 - pad, y0 - pad, x1 + pad, y1 + pad),
    }
}

/// Render a soft drop shadow behind a box, given its content rect (center
/// `content_x,content_y` + content size `content_w,content_h`) plus the resolved
/// padding/border/radius. Blurred rounded-rect (SDF Gaussian falloff) — a faithful
/// analogue of the browser's `box-shadow` blur. Shared by per-word boxes and the
/// unified caption group box.
fn render_rect_shadow(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    content_x: f64,
    content_y: f64,
    content_w: f64,
    content_h: f64,
    pad_x: f64,
    pad_y: f64,
    border_w: f64,
    radius_tl: f64,
    radius_tr: f64,
    radius_bl: f64,
    radius_br: f64,
    shadow: BoxShadow,
) {
    // Inner (hard) rounded-rect = the box geometry, offset by the shadow vector.
    let inner_w = content_w + 2.0 * (pad_x + border_w);
    let inner_h = content_h + 2.0 * (pad_y + border_w);
    let inner_left = content_x - content_w * 0.5 - pad_x - border_w + shadow.x;
    let inner_top = content_y - content_h * 0.5 - pad_y - border_w + shadow.y;
    let sigma = (shadow.blur * 0.5).max(0.5);
    let base = shadow.color[3] as f64 / 255.0;
    if base <= 0.0 {
        return;
    }

    // Bounds cover the visible Gaussian tail (~3σ ≈ 1.5·blur).
    let x0 = (inner_left - shadow.blur * 1.5).floor() as i64;
    let y0 = (inner_top - shadow.blur * 1.5).floor() as i64;
    let x1 = (inner_left + inner_w + shadow.blur * 1.5).ceil() as i64;
    let y1 = (inner_top + inner_h + shadow.blur * 1.5).ceil() as i64;
    let cx = inner_left + inner_w * 0.5;
    let cy = inner_top + inner_h * 0.5;
    // Original box center (for outer-only clipping) — CSS box-shadow is
    // outside the border-box, so any shadow pixel that falls inside the
    // original box must be skipped (otherwise a translucent box would wash).
    let box_cx = content_x;
    let box_cy = content_y;

    for py in y0..y1 {
        for px in x0..x1 {
            if px < 0 || px >= canvas_w as i64 || py < 0 || py >= canvas_h as i64 {
                continue;
            }
            // Clip to outside the original border-box (outer-only).
            let bx = px as f64 - box_cx;
            let by = py as f64 - box_cy;
            let box_sdf = rounded_rect_sdf(
                bx, by, inner_w, inner_h, radius_tl, radius_tr, radius_bl, radius_br,
            );
            if box_sdf <= 0.0 {
                continue;
            }
            let lx = px as f64 - cx;
            let ly = py as f64 - cy;
            let sdf = rounded_rect_sdf(
                lx, ly, inner_w, inner_h, radius_tl, radius_tr, radius_bl, radius_br,
            );
            let alpha = if sdf <= 0.0 {
                base
            } else {
                let profile = (-0.5 * (sdf / sigma).powi(2)).exp();
                profile * base
            };
            if alpha <= 0.0 {
                continue;
            }
            let idx = ((py as u32 * canvas_w + px as u32) * 4) as usize;
            if idx + 3 >= canvas.len() {
                continue;
            }
            let dst_a = canvas[idx + 3] as f64 / 255.0;
            let out_a = alpha + dst_a * (1.0 - alpha);
            if out_a > 0.0 {
                canvas[idx] = ((shadow.color[0] as f64 * alpha
                    + canvas[idx] as f64 * dst_a * (1.0 - alpha))
                    / out_a) as u8;
                canvas[idx + 1] = ((shadow.color[1] as f64 * alpha
                    + canvas[idx + 1] as f64 * dst_a * (1.0 - alpha))
                    / out_a) as u8;
                canvas[idx + 2] = ((shadow.color[2] as f64 * alpha
                    + canvas[idx + 2] as f64 * dst_a * (1.0 - alpha))
                    / out_a) as u8;
                canvas[idx + 3] = (out_a * 255.0) as u8;
            }
        }
    }
}

/// Render a soft shadow rectangle behind the word background (delegates to the
/// shared `render_rect_shadow` with the word's resolved box geometry).
fn render_word_shadow(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    word: &WordLayout,
    shadow: BoxShadow,
    off_x: f64,
    off_y: f64,
) {
    let (pad_x, pad_y, border_w) = match &word.word_box {
        Some(b) => (b.padding_x, b.padding_y, b.border.map_or(0.0, |b| b.width)),
        None => (4.0, 2.0, 0.0),
    };
    // Padding invariant (same as word_block_bounds): the box padding seen here
    // is evaluator-resolved, so it must be non-negative and finite.
    if let Some(b) = &word.word_box {
        debug_assert!(
            b.padding_x >= 0.0
                && b.padding_y >= 0.0
                && b.padding_x.is_finite()
                && b.padding_y.is_finite(),
            "resolved box padding must be non-negative and finite, got ({}, {})",
            b.padding_x,
            b.padding_y
        );
    }
    let (r_tl, r_tr, r_bl, r_br) = match &word.word_box {
        Some(b) => (b.radius_tl, b.radius_tr, b.radius_bl, b.radius_br),
        None => (0.0, 0.0, 0.0, 0.0),
    };
    render_rect_shadow(
        canvas,
        canvas_w,
        canvas_h,
        word.x + off_x,
        word.y + off_y,
        word.width,
        word.height,
        pad_x,
        pad_y,
        border_w,
        r_tl,
        r_tr,
        r_bl,
        r_br,
        shadow,
    );
}

/// Signed distance to a rounded rectangle centered at the origin (negative
/// inside). Supports four independent corner radii (tl, tr, bl, br) so the soft
/// shadow silhouette matches Preview's per-corner `border-radius` instead of
/// collapsing to a single averaged radius.
fn rounded_rect_sdf(
    px: f64,
    py: f64,
    w: f64,
    h: f64,
    r_tl: f64,
    r_tr: f64,
    r_bl: f64,
    r_br: f64,
) -> f64 {
    let half_w = w * 0.5;
    let half_h = h * 0.5;
    let max_r = (w.min(h) * 0.5).max(0.0);
    // Pick the corner radius for the quadrant the point lies in (+x right, +y down).
    let r = if px >= 0.0 && py >= 0.0 {
        r_br
    } else if px >= 0.0 && py < 0.0 {
        r_tr
    } else if px < 0.0 && py >= 0.0 {
        r_bl
    } else {
        r_tl
    }
    .clamp(0.0, max_r);
    let qx = px.abs() - (half_w - r);
    let qy = py.abs() - (half_h - r);
    let ax = qx.max(0.0);
    let ay = qy.max(0.0);
    let outside = (ax * ax + ay * ay).sqrt();
    let inside = qx.max(qy).min(0.0);
    outside + inside - r
}

fn render_word_fallback(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    word: &WordLayout,
    opacity: f64,
    off_x: f64,
    off_y: f64,
) {
    let color = parse_color(&word.color).unwrap_or([255, 255, 255, 255]);
    let char_width = word.font_size * 0.6;

    for (i, _ch) in word.text.chars().enumerate() {
        let x = word.x + off_x - word.width * 0.5 + (i as f64 * char_width);
        let y = word.y + off_y - word.height * 0.5;
        let char_w = char_width as i64;
        let char_h = word.font_size as i64;

        // Draw filled rectangle (50% of char bounding box)
        let fill_w = char_w / 2;
        let fill_h = char_h / 2;
        let offset_x = char_w / 4;
        let offset_y = char_h / 4;

        for dy in 0..fill_h {
            for dx in 0..fill_w {
                let px = x as i64 + offset_x + dx;
                let py = y as i64 + offset_y + dy;

                if px < 0 || px >= canvas_w as i64 || py < 0 || py >= canvas_h as i64 {
                    continue;
                }

                let idx = ((py as u32 * canvas_w + px as u32) * 4) as usize;
                if idx + 3 >= canvas.len() {
                    continue;
                }

                let src_a = opacity;
                let dst_a = canvas[idx + 3] as f64 / 255.0;
                let out_a = src_a + dst_a * (1.0 - src_a);
                if out_a > 0.0 {
                    canvas[idx] = ((color[0] as f64 * src_a
                        + canvas[idx] as f64 * dst_a * (1.0 - src_a))
                        / out_a) as u8;
                    canvas[idx + 1] = ((color[1] as f64 * src_a
                        + canvas[idx + 1] as f64 * dst_a * (1.0 - src_a))
                        / out_a) as u8;
                    canvas[idx + 2] = ((color[2] as f64 * src_a
                        + canvas[idx + 2] as f64 * dst_a * (1.0 - src_a))
                        / out_a) as u8;
                    canvas[idx + 3] = (out_a * 255.0) as u8;
                }
            }
        }
    }
}

/// Draw a box-model background at an explicit *content* rect (the inner area
/// the text occupies). Padding + border extend outward from this rect, mirroring
/// Preview's `boxRadius` semantics. Shared by per-word backgrounds and the
/// caption group background (`splitBlocks` / `stackedLines` / `doubleLine`),
/// which paint one box behind the whole container or behind each line.
fn render_box_at(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    box_: &WordBox,
    content_x: f64,
    content_y: f64,
    content_w: f64,
    content_h: f64,
    clip_opacity: f64,
) {
    if !(box_.enabled && box_.opacity > 0.0) {
        return;
    }
    let border_w = box_.border.map_or(0.0, |b| b.width);
    let x = content_x - content_w * 0.5 - box_.padding_x - border_w;
    let y = content_y - content_h * 0.5 - box_.padding_y - border_w;
    let w = content_w + 2.0 * (box_.padding_x + border_w);
    let h = content_h + 2.0 * (box_.padding_y + border_w);

    let x0 = x.floor() as i64;
    let y0 = y.floor() as i64;
    let x1 = (x + w).ceil() as i64;
    let y1 = (y + h).ceil() as i64;

    let radii = css_scaled_radii(
        w,
        h,
        (
            box_.radius_tl,
            box_.radius_tr,
            box_.radius_bl,
            box_.radius_br,
        ),
    );
    let bg_a = box_.opacity * clip_opacity;

    for py in y0..y1 {
        for px in x0..x1 {
            let lx = px as f64 - x;
            let ly = py as f64 - y;
            let cov = rounded_rect_coverage(lx, ly, w, h, radii);
            if cov <= 0.0 {
                continue;
            }
            // Fill: solid box color or box gradient.
            let color = match &box_.gradient {
                Some(g) => box_gradient_at(g, lx, ly, w, h),
                None => box_.color,
            };
            composite_src_over(canvas, canvas_w, canvas_h, px, py, color, bg_a * cov);
        }
    }

    // Border ring: pixels inside the outer rounded rect but outside the inner
    // rect inset by the border width (corner radii shrink accordingly). The
    // ring is anti-aliased with the same subsampled coverage.
    if let Some(b) = &box_.border {
        if b.width > 0.0 {
            let bw = b.width;
            let inner_radii = css_scaled_radii(
                w - 2.0 * bw,
                h - 2.0 * bw,
                (
                    (box_.radius_tl - bw).max(0.0),
                    (box_.radius_tr - bw).max(0.0),
                    (box_.radius_bl - bw).max(0.0),
                    (box_.radius_br - bw).max(0.0),
                ),
            );
            for py in y0..y1 {
                for px in x0..x1 {
                    let lx = px as f64 - x;
                    let ly = py as f64 - y;
                    const OFFS: [(f64, f64); 4] =
                        [(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)];
                    let mut hits = 0u32;
                    for (dx, dy) in OFFS {
                        let sx = lx + dx;
                        let sy = ly + dy;
                        if corner_contains(sx, sy, w, h, radii.0, radii.1, radii.2, radii.3)
                            && !corner_contains(
                                sx - bw,
                                sy - bw,
                                w - 2.0 * bw,
                                h - 2.0 * bw,
                                inner_radii.0,
                                inner_radii.1,
                                inner_radii.2,
                                inner_radii.3,
                            )
                        {
                            hits += 1;
                        }
                    }
                    let cov = hits as f64 / 4.0;
                    if cov > 0.0 {
                        composite_src_over(canvas, canvas_w, canvas_h, px, py, b.color, bg_a * cov);
                    }
                }
            }
        }
    }
}

/// Per-word box-model background (delegates to `render_box_at` with the word's
/// content rect). This is the ONLY per-word background path — bare
/// `background_color` highlights and full `word_box` overrides both route here.
fn render_word_background(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    word: &WordLayout,
    box_: &WordBox,
    clip_opacity: f64,
    off_x: f64,
    off_y: f64,
) {
    ROUTE_WORD_CALLS.with(|c| c.set(c.get() + 1));
    if crate::diag::diag_enabled() {
        debug!(
            "[TEXT_RENDER_ROUTE] ENTER render_word_background (per-word box model) word={} opacity={:.2}",
            word.index, box_.opacity
        );
    }
    render_box_at(
        canvas,
        canvas_w,
        canvas_h,
        box_,
        word.x + off_x,
        word.y + off_y,
        word.width,
        word.height,
        clip_opacity,
    );
}

/// Draw the caption group background for the "boxed" modes (`splitBlocks` /
/// `stackedLines` / `doubleLine`). `splitBlocks` paints ONE box behind the
/// whole caption; `stackedLines` / `doubleLine` paint one per line. The box is
/// the clip-level container box (`EvaluatedTypography.caption_group_box`), which
/// the evaluator resolves from the `box*` details. Drawn behind the words, with
/// per-word backgrounds suppressed for these modes.
fn draw_caption_group_background(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    typography: &EvaluatedTypography,
    group_box: &WordBox,
    clip_opacity: f64,
) {
    ROUTE_GROUP_CALLS.with(|c| c.set(c.get() + 1));
    if crate::diag::diag_enabled() {
        emit_route(format!(
            "[TEXT_RENDER_ROUTE] ENTER draw_caption_group_background (Path A: unified group box) opacity={:.2}",
            group_box.opacity
        ));
    }
    let mode = typography.layout.word_behavior.as_str();
    // Geometry parity: Preview's container is `fit-content` around the WHOLE
    // laid-out block (caption-word-renderer.tsx:1017) — the background strip
    // does NOT shrink to the currently spoken word. Union every word of the
    // block (or of each line for the per-line pill modes); only line-pill
    // VISIBILITY follows karaoke state (`isActive || isAppeared`, :1313).
    let all_words: Vec<&WordLayout> = typography.words.iter().collect();
    if all_words.is_empty() {
        return;
    }

    // Group word content boxes into one or more rects (content area only; the
    // box padding/border extend outward inside `render_box_at`).
    let mut rects: Vec<(f64, f64, f64, f64)> = Vec::new();
    if mode == "splitBlocks" || mode == "plain" {
        // One box spanning the entire run (the whole block for multi-line plain
        // text) — matching Preview's "text run background".
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for w in &all_words {
            x0 = x0.min(w.x - w.width * 0.5);
            y0 = y0.min(w.y - w.height * 0.5);
            x1 = x1.max(w.x + w.width * 0.5);
            y1 = y1.max(w.y + w.height * 0.5);
        }
        rects.push((x0, y0, x1 - x0, y1 - y0));
    } else {
        use std::collections::BTreeMap;
        let mut by_line: BTreeMap<u32, (f64, f64, f64, f64)> = BTreeMap::new();
        let mut line_visible: BTreeMap<u32, bool> = BTreeMap::new();
        for w in &all_words {
            let e = by_line
                .entry(w.line_index)
                .or_insert((f64::MAX, f64::MAX, f64::MIN, f64::MIN));
            e.0 = e.0.min(w.x - w.width * 0.5);
            e.1 = e.1.min(w.y - w.height * 0.5);
            e.2 = e.2.max(w.x + w.width * 0.5);
            e.3 = e.3.max(w.y + w.height * 0.5);
            *line_visible.entry(w.line_index).or_insert(false) |= w.is_active || w.is_appeared;
        }
        for (line_idx, (x0, y0, x1, y1)) in by_line {
            if line_visible.get(&line_idx).copied().unwrap_or(false) {
                rects.push((x0, y0, x1 - x0, y1 - y0));
            }
        }
    }

    // Container animation transform (entrance/pop animations): Preview moves
    // the WHOLE text element (box + glyphs) through one CSS wrapper transform.
    // The native renderer folds it per-word into glyph offsets, so the group
    // box rects must map through the SAME similarity or the box stays behind
    // at the static position while the text flies away from it.
    let container_xf = dynamic_container_xform(typography);

    // Half-leading / ink-center correction: DOM distributes lineHeight
    // half-leading equally above/below the glyph ink, while the native
    // union rect is centered on the line box (w.y ± h/2). The glyph ink
    // center sits slightly above the line-box center (ascent > descent),
    // so a symmetric padded box appears to extend more below the text.
    // Shift the unified box up by a small fraction of fontSize to align
    // the padded box's visual center with the ink center (matches preview).
    let line_h = if typography.line_height > 0.0 {
        typography.line_height
    } else {
        typography.font_size * 1.2
    };
    let _lead = (line_h - typography.font_size).max(0.0);
    // Empirical ink-center offset: ~6% of fontSize for Inter-like metrics
    // (ascent ≈ 0.8*em, descent ≈ 0.2*em). Keeps box visually centered.
    let y_correct = typography.font_size * 0.06;

    for (rx, ry, rw, rh) in rects {
        // Apply vertical centering correction (upwards).
        let ry = ry - y_correct;
        let (rx, ry, rw, rh) = match container_xf {
            Some(ref xf) => {
                // Map the rect center through the similarity; expand
                // half-extents conservatively for scale and rotation so the
                // axis-aligned box still covers its rotated image.
                let (cx_t, cy_t) = apply_container_xform(rx + rw * 0.5, ry + rh * 0.5, xf);
                let (_, _, cos_r, sin_r, scale, _, _) = *xf;
                let s = scale.abs();
                let hw = (rw * 0.5 * cos_r.abs() + rh * 0.5 * sin_r.abs()) * s;
                let hh = (rw * 0.5 * sin_r.abs() + rh * 0.5 * cos_r.abs()) * s;
                (cx_t - hw, cy_t - hh, hw * 2.0, hh * 2.0)
            }
            None => (rx, ry, rw, rh),
        };
        // Drop shadow behind the unified box (the group box carries the
        // clip-level `effects.shadow` / `boxShadow`, attached by the evaluator).
        // Previously `render_box_at` only painted fill+border, so the unified box
        // rendered with no shadow — the per-word legacy path was the only thing
        // drawing it, which over-painted the single box with per-word boxes.
        if let Some(sh) = group_box.shadow {
            let border_w = group_box.border.map_or(0.0, |b| b.width);
            render_rect_shadow(
                canvas,
                canvas_w,
                canvas_h,
                rx + rw * 0.5,
                ry + rh * 0.5,
                rw,
                rh,
                group_box.padding_x,
                group_box.padding_y,
                border_w,
                group_box.radius_tl,
                group_box.radius_tr,
                group_box.radius_bl,
                group_box.radius_br,
                sh,
            );
        }
        render_box_at(
            canvas,
            canvas_w,
            canvas_h,
            group_box,
            rx + rw * 0.5,
            ry + rh * 0.5,
            rw,
            rh,
            clip_opacity,
        );
    }
}

/// Exact CSS border-radius interior test. Radii MUST already be resolved with
/// the S5.5 proportional scale (see below) so adjacent arcs never overlap x
/// under that invariant each corner's arc lives entirely inside its
/// `rr` influence square, and the interior is:
///   outside every influence square ? plain edge/center (inside)
///   inside one influence square    ? inside iff within that corner's circle
///
/// (The previous quadrant-at-w/2,h/2 split was wrong whenever a radius
/// exceeded half the box dimension x e.g. TL=120 on a 148px-tall box: the TL
/// arc sweeps past the mid-line into the "BL quadrant", whose tiny radius
/// then wrongly filled the chopped-off part of the curve.)
fn corner_contains(
    lx: f64,
    ly: f64,
    w: f64,
    h: f64,
    r_tl: f64,
    r_tr: f64,
    r_bl: f64,
    r_br: f64,
) -> bool {
    // Out-of-bounds points are outside the rect. Without this guard the
    // influence checks below silently report "inside" for negative
    // coordinates (e.g. the border ring's inset inner-rect test).
    if lx < 0.0 || ly < 0.0 || lx > w || ly > h {
        return false;
    }
    // TL
    if lx < r_tl && ly < r_tl {
        let dx = lx - r_tl;
        let dy = ly - r_tl;
        return dx * dx + dy * dy <= r_tl * r_tl;
    }
    // TR
    if lx > w - r_tr && ly < r_tr {
        let dx = lx - (w - r_tr);
        let dy = ly - r_tr;
        return dx * dx + dy * dy <= r_tr * r_tr;
    }
    // BL
    if lx < r_bl && ly > h - r_bl {
        let dx = lx - r_bl;
        let dy = ly - (h - r_bl);
        return dx * dx + dy * dy <= r_bl * r_bl;
    }
    // BR
    if lx > w - r_br && ly > h - r_br {
        let dx = lx - (w - r_br);
        let dy = ly - (h - r_br);
        return dx * dx + dy * dy <= r_br * r_br;
    }
    true
}

/// Resolve radii with the CSS S5.5 proportional scale for a `wh` box.
fn css_scaled_radii(w: f64, h: f64, radii: (f64, f64, f64, f64)) -> (f64, f64, f64, f64) {
    let (r_tl, r_tr, r_bl, r_br) = radii;
    let mut f = 1.0f64;
    for (edge, sum) in [
        (w, r_tl + r_tr),
        (w, r_bl + r_br),
        (h, r_tl + r_bl),
        (h, r_tr + r_br),
    ] {
        if sum > edge {
            f = f.min(edge / sum);
        }
    }
    (
        (r_tl * f).max(0.0),
        (r_tr * f).max(0.0),
        (r_bl * f).max(0.0),
        (r_br * f).max(0.0),
    )
}

/// Standard per-corner rounded-rect interior test matching Preview's
/// `boxRadius` semantics (CSS `border-radius`). `radii` is (tl, tr, bl, br)
/// in px.
fn rounded_rect_contains(lx: f64, ly: f64, w: f64, h: f64, radii: (f64, f64, f64, f64)) -> bool {
    if lx < 0.0 || ly < 0.0 || lx > w || ly > h {
        return false;
    }
    let rr = css_scaled_radii(w, h, radii);
    corner_contains(lx, ly, w, h, rr.0, rr.1, rr.2, rr.3)
}

/// Anti-aliased coverage (0..1) of the rounded rect for one pixel whose sample
/// point sits at `(lx, ly)`: 22 rotated-grid subsampling around the point.
/// Binary containment produces staircase curves that survive downscaling as
/// lumpy arcs; Preview (Chrome) renders analytically anti-aliased borders, so
/// the native raster must soften the silhouette the same way.
fn rounded_rect_coverage(lx: f64, ly: f64, w: f64, h: f64, radii: (f64, f64, f64, f64)) -> f64 {
    const OFFSETS: [(f64, f64); 4] = [(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)];
    let mut hits = 0u32;
    for (dx, dy) in OFFSETS {
        if corner_contains(lx + dx, ly + dy, w, h, radii.0, radii.1, radii.2, radii.3) {
            hits += 1;
        }
    }
    hits as f64 / 4.0
}

/// Box background gradient color at a local point (linear/radial, angle, 2
/// stops as CSS strings). Stops are fixed at positions 0.0 and 1.0.
fn box_gradient_at(g: &BoxGradient, x: f64, y: f64, w: f64, h: f64) -> [u8; 4] {
    let color_a = parse_color(&g.color_a).unwrap_or([255, 255, 255, 255]);
    let color_b = parse_color(&g.color_b).unwrap_or([255, 255, 255, 255]);
    let t = match g.kind.as_str() {
        "radial" => {
            let cx = w * 0.5;
            let cy = h * 0.5;
            let r = (w.max(h)).max(1.0) * 0.5;
            ((x - cx).hypot(y - cy) / r).clamp(0.0, 1.0)
        }
        _ => {
            let rad = g.angle.to_radians();
            let (dx, dy) = (rad.cos(), rad.sin());
            let proj = x * dx + y * dy;
            let span = w * dx.abs() + h * dy.abs();
            if span > 0.0 {
                (proj / span).clamp(0.0, 1.0)
            } else {
                0.0
            }
        }
    };
    lerp_color(color_a, color_b, t)
}

/// Source-over composite of a solid color at `(px, py)` with alpha `src_a`.
fn composite_src_over(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    px: i64,
    py: i64,
    color: [u8; 4],
    src_a: f64,
) {
    if px < 0 || px >= canvas_w as i64 || py < 0 || py >= canvas_h as i64 {
        return;
    }
    let idx = ((py as u32 * canvas_w + px as u32) * 4) as usize;
    if idx + 3 >= canvas.len() {
        return;
    }
    let dst_a = canvas[idx + 3] as f64 / 255.0;
    let out_a = src_a + dst_a * (1.0 - src_a);
    if out_a > 0.0 {
        canvas[idx] =
            ((color[0] as f64 * src_a + canvas[idx] as f64 * dst_a * (1.0 - src_a)) / out_a) as u8;
        canvas[idx + 1] = ((color[1] as f64 * src_a
            + canvas[idx + 1] as f64 * dst_a * (1.0 - src_a))
            / out_a) as u8;
        canvas[idx + 2] = ((color[2] as f64 * src_a
            + canvas[idx + 2] as f64 * dst_a * (1.0 - src_a))
            / out_a) as u8;
        canvas[idx + 3] = (out_a * 255.0) as u8;
    }
}

/// Paint one solid decoration rect (alpha-blended source-over). Shared by the
/// per-word decoration pass and the line-continuous run pass so both produce
/// identical pixels for the same geometry.
fn draw_decoration_rect(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    x0: i64,
    x1: i64,
    y_top: i64,
    y_bottom: i64,
    color: [u8; 4],
    opacity: f64,
) {
    for dy in y_top..y_bottom {
        for px in x0..x1 {
            if px < 0 || px >= canvas_w as i64 || dy < 0 || dy >= canvas_h as i64 {
                continue;
            }
            let idx = ((dy as u32 * canvas_w + px as u32) * 4) as usize;
            if idx + 3 >= canvas.len() {
                continue;
            }
            let src_a = opacity;
            let dst_a = canvas[idx + 3] as f64 / 255.0;
            let out_a = src_a + dst_a * (1.0 - src_a);
            if out_a > 0.0 {
                canvas[idx] = ((color[0] as f64 * src_a
                    + canvas[idx] as f64 * dst_a * (1.0 - src_a))
                    / out_a) as u8;
                canvas[idx + 1] = ((color[1] as f64 * src_a
                    + canvas[idx + 1] as f64 * dst_a * (1.0 - src_a))
                    / out_a) as u8;
                canvas[idx + 2] = ((color[2] as f64 * src_a
                    + canvas[idx + 2] as f64 * dst_a * (1.0 - src_a))
                    / out_a) as u8;
                canvas[idx + 3] = (out_a * 255.0) as u8;
            }
        }
    }
}

/// Render underline / overline / line-through for a word.
fn render_word_decoration(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    word: &WordLayout,
    opacity: f64,
    decoration: &str,
    color_str: &str,
    off_x: f64,
    off_y: f64,
    scale: f64,
) {
    let color = parse_color(color_str).unwrap_or([255, 255, 255, 255]);
    let thickness = (word.font_size * 0.08 * scale).max(1.0);
    let x0 = (word.x + off_x - word.width * 0.5) as i64;
    let x1 = (word.x + off_x + word.width * 0.5) as i64;

    let base_y = word.y + off_y + word.height * 0.45;
    let (y_top, y_bottom) = match decoration {
        "underline" => (base_y as i64, (base_y + thickness) as i64),
        "overline" => {
            let top = word.y + off_y - word.height * 0.45;
            (top as i64, (top + thickness) as i64)
        }
        "line-through" => {
            let mid = word.y + off_y;
            (mid as i64, (mid + thickness) as i64)
        }
        _ => return,
    };

    draw_decoration_rect(
        canvas, canvas_w, canvas_h, x0, x1, y_top, y_bottom, color, opacity,
    );
}

/// Draw ONE continuous decoration line spanning `run` — a maximal group of
/// same-line words that share the same effective decoration and are all
/// currently visible. DOM parity: a style-level `textDecoration` on the text
/// div draws a single line across words AND the spaces between them; the old
/// per-word rects left a gap at every space ("broken underline").
///
/// Each entry is `(word, off_x, off_y)` — the same effective offsets the word
/// pass used, so the line lands exactly where the glyph runs render.
/// `clip_opacity` is combined with the first word's own opacity chain (the
/// same value the per-word pass drew with).
fn draw_run_decoration(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    run: &[(&WordLayout, f64, f64)],
    decoration: &str,
    clip_opacity: f64,
) {
    let Some((first, off_x0, off_y0)) = run.first().copied() else {
        return;
    };
    let Some((last, off_x1, _)) = run.last().copied() else {
        return;
    };
    // Style-level decoration paints in the word's own color (CSS: the
    // decoration takes the text color of the decorated box).
    let color = parse_color(&first.color).unwrap_or([255, 255, 255, 255]);
    let scale = 1.0;
    let thickness = (first.font_size * 0.08 * scale).max(1.0);
    let x0 = (first.x + off_x0 - first.width * 0.5) as i64;
    let x1 = (last.x + off_x1 + last.width * 0.5) as i64;
    let opacity = clip_opacity * first.opacity * first.anim_opacity;

    let base_y = first.y + off_y0 + first.height * 0.45;
    let (y_top, y_bottom) = match decoration {
        "underline" => (base_y as i64, (base_y + thickness) as i64),
        "overline" => {
            let top = first.y + off_y0 - first.height * 0.45;
            (top as i64, (top + thickness) as i64)
        }
        "line-through" => (
            (first.y + off_y0) as i64,
            (first.y + off_y0 + thickness) as i64,
        ),
        _ => return,
    };

    draw_decoration_rect(
        canvas, canvas_w, canvas_h, x0, x1, y_top, y_bottom, color, opacity,
    );
}

/// Flush a decoration run: draw one line per decoration token, then clear.
fn flush_deco_run(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    run: &mut Vec<(&WordLayout, f64, f64)>,
    decoration: &str,
    clip_opacity: f64,
) {
    if !run.is_empty() {
        for token in decoration.split_whitespace() {
            draw_run_decoration(canvas, canvas_w, canvas_h, run, token, clip_opacity);
        }
        run.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word_with_blur(blur: f64) -> WordLayout {
        WordLayout {
            text: "Hi".to_string(),
            index: 0,
            line_index: 0,
            position_in_line: 0,
            line_word_count: 1,
            start_ms: 0.0,
            end_ms: f64::MAX,
            // word.x/y are the CENTER of the word. The background rect then
            // spans x = 30-20 .. 30-20+40+8 = 10..58 and y = 20-10 .. 20-10+20+4 = 10..34.
            x: 30.0,
            y: 20.0,
            width: 40.0,
            height: 20.0,
            is_active: true,
            is_appeared: true,
            is_keyword: false,
            is_power: false,
            color: "#ff0000".to_string(),
            opacity: 1.0,
            font_size: 20.0,
            font_weight: 400.0,
            font_family: "Arial".to_string(),
            background_color: Some("#ff0000".to_string()),
            background_opacity: 1.0,
            color_override: None,
            opacity_override: None,
            font_size_override: None,
            font_weight_override: None,
            font_family_override: None,
            background_color_override: None,
            background_opacity_override: None,
            text_align: "center".to_string(),
            animation: None,
            anim_opacity: 1.0,
            anim_offset_x: 0.0,
            anim_offset_y: 0.0,
            anim_scale: 1.0,
            anim_blur: blur,
            anim_rotation: 0.0,
            font_style: "normal".to_string(),
            rotation: 0.0,
            scale: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            skew_x_deg: 0.0,
            skew_y_deg: 0.0,
            anchor_x: 0.5,
            anchor_y: 0.5,
            blur: 0.0,
            word_box: None,
            underline: false,
            strikethrough: false,
            word_shadow: None,
            word_glow: None,
            word_stroke: None,
            outline: None,
            word_gradient: None,
            decoration_override: None,
        }
    }

    fn typo_with(words: Vec<WordLayout>) -> EvaluatedTypography {
        EvaluatedTypography {
            font_family: "Arial".to_string(),
            font_size: 20.0,
            font_weight: 400.0,
            color: "#ff0000".to_string(),
            text_align: "center".to_string(),
            background_color: None,
            background_opacity: 0.0,
            border_radius: 0.0,
            padding: 0.0,
            box_shadow: None,
            stroke: None,
            text_gradient: None,
            glow: None,
            letter_spacing: 0.0,
            line_height: 24.0,
            font_style: "normal".to_string(),
            text_transform: "none".to_string(),
            text_decoration: "none".to_string(),
            word_spacing: 0.0,
            word_break: "normal".to_string(),
            writing_mode: "horizontal-tb".to_string(),
            max_width: 0.0,
            words,
            canonical_words: None,
            dynamic: None,
            stroke_layers: Vec::new(),
            glow_layers: Vec::new(),
            shadow_layers: Vec::new(),
            glyph_shadow_layers: Vec::new(),
            outline_layers: Vec::new(),
            background_gradient: None,
            layout: LayoutResult {
                version: LAYOUT_VERSION,
                box_width: 0.0,
                box_height: 0.0,
                baseline: 0.0,
                content_bounds: Bounds4 {
                    x0: 0.0,
                    y0: 0.0,
                    x1: 0.0,
                    y1: 0.0,
                },
                pivot: Point2D { x: 0.0, y: 0.0 },
                line_metrics: Vec::new(),
                line_count: 0,
                word_count: 0,
                word_behavior: "plain".to_string(),
                layout_hash: String::new(),
            },
            caption_group_box: None,
        }
    }

    fn alpha_at(canvas: &[u8], w: u32, x: i64, y: i64) -> u8 {
        if x < 0 || y < 0 {
            return 0;
        }
        let width = w as usize;
        let height = canvas.len() / (width * 4);
        if x as usize >= width || y as usize >= height {
            return 0;
        }
        canvas[((y as usize) * width + x as usize) * 4 + 3]
    }

    #[test]
    fn style_underline_is_continuous_across_words_and_spaces() {
        // Regression: a style-level underline used to be painted per word,
        // leaving a gap at every space ("broken underline" between two words).
        // DOM parity: one continuous line from the first word's left edge to
        // the last word's right edge, spanning the inter-word gap.
        let mut w1 = word_with_blur(0.0);
        w1.text = "New".to_string();
        w1.x = 60.0;
        w1.y = 30.0;
        w1.width = 40.0;
        w1.height = 20.0;
        w1.background_color = None;
        w1.background_opacity = 0.0;
        w1.word_box = None;
        let mut w2 = w1.clone();
        w2.text = "Text".to_string();
        w2.x = 150.0; // gap 60+20=80 .. 150-20=130 must be bridged
        let mut typo = typo_with(vec![w1, w2]);
        typo.layout.word_behavior = "plain".to_string();
        typo.text_decoration = "underline".to_string();

        let font_store = FontStore::new();
        let (w, h) = (240u32, 80u32);
        let mut canvas = vec![0u8; (w * h * 4) as usize];
        render_text(
            &mut canvas,
            w,
            h,
            &typo,
            1.0,
            &font_store,
            0,
            true,
            "clip-1",
        );

        // Underline row: base_y = y + height*0.45 = 39, thickness ~1.6 → row 39.
        let deco_y = 39i64;
        // Midpoint of the gap between the two words must be painted.
        let mid_gap = alpha_at(&canvas, w, 105, deco_y);
        assert!(
            mid_gap > 200,
            "underline must span the inter-word gap, got {mid_gap} at x=105"
        );
        // Edges of each word must be painted (line covers the full run).
        assert!(
            alpha_at(&canvas, w, 42, deco_y) > 200,
            "underline must start at the first word's left edge"
        );
        assert!(
            alpha_at(&canvas, w, 168, deco_y) > 200,
            "underline must end at the last word's right edge"
        );
    }

    #[test]
    fn style_strike_is_continuous_across_words_and_spaces() {
        let mut w1 = word_with_blur(0.0);
        w1.text = "New".to_string();
        w1.x = 60.0;
        w1.y = 40.0;
        w1.width = 40.0;
        w1.height = 20.0;
        w1.background_color = None;
        w1.background_opacity = 0.0;
        w1.word_box = None;
        let mut w2 = w1.clone();
        w2.text = "Text".to_string();
        w2.x = 150.0;
        let mut typo = typo_with(vec![w1, w2]);
        typo.layout.word_behavior = "plain".to_string();
        typo.text_decoration = "line-through".to_string();

        let font_store = FontStore::new();
        let (w, h) = (240u32, 90u32);
        let mut canvas = vec![0u8; (w * h * 4) as usize];
        render_text(
            &mut canvas,
            w,
            h,
            &typo,
            1.0,
            &font_store,
            0,
            true,
            "clip-1",
        );

        // Line-through row: y = word.y = 40, thickness ~1.6 → row 40.
        let deco_y = 40i64;
        let mid_gap = alpha_at(&canvas, w, 105, deco_y);
        assert!(
            mid_gap > 200,
            "strike must span the inter-word gap, got {mid_gap}"
        );
    }

    #[test]
    fn per_word_blur_softens_edges_without_changing_hard_edges() {
        let w = 80u32;
        let h = 60u32;
        let font_store = FontStore::new();

        // Background rect spans x=10..58, y=10..34 (opaque red).
        let mut sharp = vec![0u8; (w * h * 4) as usize];
        render_text(
            &mut sharp,
            w,
            h,
            &typo_with(vec![word_with_blur(0.0)]),
            1.0,
            &font_store,
            0,
            true,
            "test",
        );
        assert_eq!(
            alpha_at(&sharp, w, 59, 11),
            0,
            "sharp edge must be hard (alpha 0 outside rect)"
        );
        assert!(
            alpha_at(&sharp, w, 25, 25) > 200,
            "inside rect must be opaque"
        );

        let mut soft = vec![0u8; (w * h * 4) as usize];
        render_text(
            &mut soft,
            w,
            h,
            &typo_with(vec![word_with_blur(5.0)]),
            1.0,
            &font_store,
            0,
            true,
            "test",
        );
        let outside = alpha_at(&soft, w, 61, 11);
        assert!(
            outside > 0 && outside < 255,
            "blur must spread a soft edge, got {}",
            outside
        );
        assert!(
            alpha_at(&soft, w, 25, 25) > 200,
            "center must stay opaque after blur"
        );
    }

    #[test]
    fn empty_store_uses_bundled_inter_fallback_and_renders_glyphs() {
        // Regression guard for Phase 1b: get_font must never return None. An
        // empty store previously fell through to TEXT_FALLBACK rectangles (or
        // silent nothing) for any family the project didn't ship bytes for.
        let font_store = FontStore::new();
        let font = font_store.get_font("TotallyUnknownFamily", 400, "normal");
        let font = font.expect("fallback chain must never return None");

        // No background rect in this word, so non-zero alpha can only come from
        // real glyph rasterization of the bundled Inter font.
        let mut word = word_with_blur(0.0);
        word.font_family = "TotallyUnknownFamily".to_string();
        word.background_color = None;
        word.background_opacity = 0.0;

        let w = 200u32;
        let h = 60u32;
        let mut canvas = vec![0u8; (w * h * 4) as usize];
        render_text(
            &mut canvas,
            w,
            h,
            &typo_with(vec![word]),
            1.0,
            &font_store,
            0,
            true,
            "test",
        );

        let alpha_sum: u32 = canvas.chunks_exact(4).map(|px| px[3] as u32).sum();
        assert!(
            alpha_sum > 0,
            "bundled Inter fallback must paint real glyph pixels"
        );
        let _ = font;
    }

    #[test]
    fn caption_group_background_paints_for_boxed_modes() {
        // Two words on the same line, far apart. With a splitBlocks-style
        // container box (stackedLines exercises per-line grouping), the native
        // renderer must paint one continuous background spanning both words,
        // including the gap between them (parity with the preview renderer).
        let font_store = FontStore::new();
        let mut a = word_with_blur(0.0);
        a.x = 40.0;
        let mut b = word_with_blur(0.0);
        b.x = 180.0;
        b.index = 1;
        b.position_in_line = 1;
        let mut typo = typo_with(vec![a, b]);
        typo.layout.word_behavior = "stackedLines".to_string();
        typo.caption_group_box = Some(WordBox {
            enabled: true,
            color: [0, 128, 255, 255],
            opacity: 1.0,
            padding_x: 10.0,
            padding_y: 6.0,
            radius_tl: 0.0,
            radius_tr: 0.0,
            radius_bl: 0.0,
            radius_br: 0.0,
            blur: 0.0,
            border: None,
            shadow: None,
            gradient: None,
        });
        let w = 240u32;
        let h = 80u32;
        let mut canvas = vec![0u8; (w * h * 4) as usize];
        render_text(&mut canvas, w, h, &typo, 1.0, &font_store, 0, true, "test");
        let px = 110i64;
        let py = 20i64;
        let alpha = alpha_at(&canvas, w, px, py);
        assert!(
            alpha > 200,
            "group background should paint between words, got alpha {}",
            alpha
        );
        let idx = ((py as u32 * w + px as u32) * 4) as usize;
        assert!(
            canvas[idx + 2] > 200 && canvas[idx] < 60,
            "group bg should be blue, got rgb=({},{},{})",
            canvas[idx],
            canvas[idx + 1],
            canvas[idx + 2]
        );
    }

    fn word_with_box(box_: WordBox) -> WordLayout {
        let mut w = word_with_blur(0.0);
        w.word_box = Some(box_);
        w
    }

    // -- Path A per-corner geometry (the four-corner probes) ----------------
    // The export diagnostic proved radius=(106,8,8,120) reaches render_text
    // intact, yet the exported frame looked nearly square. These tests pin the
    // actual rasterization: each single-corner case must round ONLY its own
    // corner, and the real asymmetric configuration must show TL+BR rounded
    // with TR+BL square x exactly like Preview.

    /// Render a wide unified group box with the given corner radii and return
    /// (canvas, box alpha bbox). Two words on one line produce a ~320150 box.
    fn render_group_box(radii: (f64, f64, f64, f64)) -> (Vec<u8>, u32, (i64, i64, i64, i64)) {
        let font_store = FontStore::new();
        let mut a = word_with_blur(0.0);
        a.x = 80.0;
        a.y = 80.0;
        a.width = 100.0;
        a.height = 120.0;
        a.font_size = 60.0;
        let mut b = word_with_blur(0.0);
        b.x = 240.0;
        b.y = 80.0;
        b.width = 100.0;
        b.height = 120.0;
        b.font_size = 60.0;
        b.index = 1;
        b.position_in_line = 1;
        let mut typo = typo_with(vec![a, b]);
        typo.layout.word_behavior = "plain".to_string();
        typo.caption_group_box = Some(WordBox {
            enabled: true,
            color: [255, 0, 0, 255],
            opacity: 1.0,
            padding_x: 10.0,
            padding_y: 10.0,
            radius_tl: radii.0,
            radius_tr: radii.1,
            radius_bl: radii.2,
            radius_br: radii.3,
            blur: 0.0,
            border: None,
            shadow: None,
            gradient: None,
        });
        let w = 400u32;
        let h = 200u32;
        let mut canvas = vec![0u8; (w * h * 4) as usize];
        render_text(
            &mut canvas,
            w,
            h,
            &typo,
            1.0,
            &font_store,
            0,
            true,
            "path_a",
        );
        // Glyph pixels pollute a naive alpha bbox; measure only RED box pixels.
        let (mut minx, mut miny, mut maxx, mut maxy) = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
        for y in 0..h as i64 {
            for x in 0..w as i64 {
                let idx = ((y as u32 * w + x as u32) * 4) as usize;
                if canvas[idx] > 200 && canvas[idx + 3] > 200 {
                    minx = minx.min(x);
                    miny = miny.min(y);
                    maxx = maxx.max(x);
                    maxy = maxy.max(y);
                }
            }
        }
        assert!(minx < maxx && miny < maxy, "group box must paint");
        (canvas, w, (minx, miny, maxx, maxy))
    }

    #[test]
    fn path_a_rounds_only_the_single_tl_corner() {
        let (canvas, w, bbox) = render_group_box((100.0, 0.0, 0.0, 0.0));
        // TL extreme corner cut away...
        assert_eq!(
            alpha_at(&canvas, w, bbox.0 + 2, bbox.1 + 2),
            0,
            "TL corner must be transparent with radius=100"
        );
        // ...but the same inset on the other three corners stays filled.
        assert!(
            alpha_at(&canvas, w, bbox.2 - 2, bbox.1 + 2) > 200,
            "TR must stay square"
        );
        assert!(
            alpha_at(&canvas, w, bbox.0 + 2, bbox.3 - 2) > 200,
            "BL must stay square"
        );
        assert!(
            alpha_at(&canvas, w, bbox.2 - 2, bbox.3 - 2) > 200,
            "BR must stay square"
        );
    }

    #[test]
    fn path_a_rounds_only_the_single_tr_corner() {
        let (canvas, w, bbox) = render_group_box((0.0, 100.0, 0.0, 0.0));
        assert_eq!(
            alpha_at(&canvas, w, bbox.2 - 2, bbox.1 + 2),
            0,
            "TR corner cut"
        );
        assert!(
            alpha_at(&canvas, w, bbox.0 + 2, bbox.1 + 2) > 200,
            "TL square"
        );
        assert!(
            alpha_at(&canvas, w, bbox.0 + 2, bbox.3 - 2) > 200,
            "BL square"
        );
        assert!(
            alpha_at(&canvas, w, bbox.2 - 2, bbox.3 - 2) > 200,
            "BR square"
        );
    }

    #[test]
    fn path_a_rounds_only_the_single_bl_corner() {
        let (canvas, w, bbox) = render_group_box((0.0, 0.0, 100.0, 0.0));
        assert_eq!(
            alpha_at(&canvas, w, bbox.0 + 2, bbox.3 - 2),
            0,
            "BL corner cut"
        );
        assert!(
            alpha_at(&canvas, w, bbox.0 + 2, bbox.1 + 2) > 200,
            "TL square"
        );
        assert!(
            alpha_at(&canvas, w, bbox.2 - 2, bbox.1 + 2) > 200,
            "TR square"
        );
        assert!(
            alpha_at(&canvas, w, bbox.2 - 2, bbox.3 - 2) > 200,
            "BR square"
        );
    }

    #[test]
    fn path_a_rounds_only_the_single_br_corner() {
        let (canvas, w, bbox) = render_group_box((0.0, 0.0, 0.0, 100.0));
        assert_eq!(
            alpha_at(&canvas, w, bbox.2 - 2, bbox.3 - 2),
            0,
            "BR corner cut"
        );
        assert!(
            alpha_at(&canvas, w, bbox.0 + 2, bbox.1 + 2) > 200,
            "TL square"
        );
        assert!(
            alpha_at(&canvas, w, bbox.2 - 2, bbox.1 + 2) > 200,
            "TR square"
        );
        assert!(
            alpha_at(&canvas, w, bbox.0 + 2, bbox.3 - 2) > 200,
            "BL square"
        );
    }

    #[test]
    fn path_a_reproduces_the_asymmetric_106_8_8_120_shape() {
        // The real export's configuration. TL and BR must be dramatically
        // rounded while TR and BL remain (nearly) square.
        let (canvas, w, bbox) = render_group_box((106.0, 8.0, 8.0, 120.0));
        assert_eq!(
            alpha_at(&canvas, w, bbox.0 + 2, bbox.1 + 2),
            0,
            "TL rounded away"
        );
        assert_eq!(
            alpha_at(&canvas, w, bbox.2 - 2, bbox.3 - 2),
            0,
            "BR rounded away"
        );
        assert!(
            alpha_at(&canvas, w, bbox.2 - 2, bbox.1 + 2) > 200,
            "TR nearly square"
        );
        assert!(
            alpha_at(&canvas, w, bbox.0 + 2, bbox.3 - 2) > 200,
            "BL nearly square"
        );
    }

    #[test]
    fn group_box_follows_the_container_animation_transform() {
        // Regression: with an entrance/container animation mid-flight,
        // render_text folds the container translate/scale into every WORD's
        // offset x but the unified group box was drawn at the STATIC layout
        // position. Preview moves box and glyphs together through one CSS
        // wrapper transform; export must too.
        let font_store = FontStore::new();
        let mut a = word_with_blur(0.0);
        a.x = 80.0;
        a.y = 80.0;
        a.width = 100.0;
        a.height = 120.0;
        a.font_size = 60.0;
        let mut typo = typo_with(vec![a]);
        typo.layout.word_behavior = "plain".to_string();
        typo.caption_group_box = Some(WordBox {
            enabled: true,
            color: [255, 0, 0, 255],
            opacity: 1.0,
            padding_x: 10.0,
            padding_y: 10.0,
            radius_tl: 40.0,
            radius_tr: 40.0,
            radius_bl: 40.0,
            radius_br: 40.0,
            blur: 0.0,
            border: None,
            shadow: None,
            gradient: None,
        });
        typo.dynamic = Some(TypographyDynamicState {
            container_translate_x: 60.0,
            container_translate_y: 40.0,
            ..Default::default()
        });

        let w = 400u32;
        let h = 260u32;
        let mut canvas = vec![0u8; (w * h * 4) as usize];
        render_text(
            &mut canvas,
            w,
            h,
            &typo,
            1.0,
            &font_store,
            0,
            true,
            "path_a_dyn",
        );

        // Static box would span x[20..140], y[10..150] (center 80,80).
        // With translate (60,40) the transformed box spans [80..220][50..190]
        // (center 140,120). Probe the transformed CENTER (always filled) and
        // the STATIC interior (must be empty now).
        let at = |x: i64, y: i64| alpha_at(&canvas, w, x, y);
        assert_eq!(at(80, 80), 0, "no box may remain at the static position");
        assert!(
            at(140, 120) > 200,
            "box must appear at static position + translate(60,40)"
        );
    }

    #[test]
    fn rounded_rect_background_respects_radius_and_padding() {
        // Word centered at (30,20), size 40x20. Box with 4px padding all
        // around and a 6px corner radius.
        let box_ = WordBox {
            enabled: true,
            color: [255, 0, 0, 255],
            opacity: 1.0,
            padding_x: 4.0,
            padding_y: 4.0,
            radius_tl: 6.0,
            radius_tr: 6.0,
            radius_bl: 6.0,
            radius_br: 6.0,
            blur: 0.0,
            border: None,
            shadow: None,
            gradient: None,
        };
        let mut word = word_with_box(box_);
        word.background_color = None;
        word.background_opacity = 0.0;

        let w = 80u32;
        let h = 60u32;
        let font_store = FontStore::new();
        let mut canvas = vec![0u8; (w * h * 4) as usize];
        render_text(
            &mut canvas,
            w,
            h,
            &typo_with(vec![word]),
            1.0,
            &font_store,
            0,
            true,
            "test",
        );

        // Box spans x = 30-20-4 .. 30-20-4+40+8 = 6..54, y = 20-10-4 .. +28 = 6..34.
        // A corner pixel must be transparent (rounded corner cut).
        assert_eq!(
            alpha_at(&canvas, w, 6, 6),
            0,
            "corner pixel is cut by radius"
        );
        // Center of the box is opaque.
        assert!(
            alpha_at(&canvas, w, 30, 20) > 200,
            "box center must be opaque"
        );
        // Outside the box is transparent.
        assert_eq!(alpha_at(&canvas, w, 56, 20), 0, "outside box right edge");
        // Straight edge (not corner) must be present.
        assert!(
            alpha_at(&canvas, w, 30, 8) > 200,
            "top straight edge must be opaque"
        );
    }

    #[test]
    fn box_shadow_respects_per_corner_radius() {
        // Word centered at (40,40), size 40x20. Box with asymmetric radii
        // (TL/BR rounded, TR/BL square). Shadow is offset down (+40y) and hard
        // (blur 0) so the silhouette is exactly the rounded rect, fully visible
        // below the box fill. This locks in per-corner shadow geometry — the
        // previous code averaged the four radii into one.
        let box_ = WordBox {
            enabled: true,
            color: [255, 0, 0, 255],
            opacity: 1.0,
            padding_x: 0.0,
            padding_y: 0.0,
            radius_tl: 120.0,
            radius_tr: 0.0,
            radius_bl: 0.0,
            radius_br: 120.0,
            blur: 0.0,
            border: None,
            shadow: Some(BoxShadow {
                x: 0.0,
                y: 40.0,
                blur: 0.0,
                color: [0, 0, 0, 255],
            }),
            gradient: None,
        };
        let mut word = word_with_box(box_);
        word.background_color = None;
        word.background_opacity = 0.0;

        let w = 100u32;
        let h = 120u32;
        let font_store = FontStore::new();
        let mut canvas = vec![0u8; (w * h * 4) as usize];
        render_text(
            &mut canvas,
            w,
            h,
            &typo_with(vec![word]),
            1.0,
            &font_store,
            0,
            true,
            "test",
        );

        // Word center is (30,20), box content spans (10,10)-(50,34). The shadow
        // offset (+40y, hard) lands it at (10,50)-(50,70). TL/BR are rounded
        // (120px, clamped to 10px by the small box); TR/BL are square (0).
        // TL corner (10,50) must be rounded away; TR corner (49,50) must be
        // square/opaque; center (30,60) opaque.
        assert_eq!(
            alpha_at(&canvas, w, 10, 50),
            0,
            "TL corner of shadow must be rounded away (per-corner radius)"
        );
        assert_eq!(
            alpha_at(&canvas, w, 49, 69),
            0,
            "BR corner of shadow must be rounded away (per-corner radius)"
        );
        assert!(
            alpha_at(&canvas, w, 49, 50) > 200,
            "TR corner of shadow must be square/opaque (independent radius)"
        );
        assert!(
            alpha_at(&canvas, w, 10, 69) > 200,
            "BL corner of shadow must be square/opaque (independent radius)"
        );
        assert!(
            alpha_at(&canvas, w, 30, 60) > 200,
            "shadow center must be opaque"
        );
    }

    #[test]
    fn box_gradient_fills_background() {
        // Linear gradient from red (A) to blue (B). Left edge = red, right = blue.
        let box_ = WordBox {
            enabled: true,
            color: [255, 0, 0, 255],
            opacity: 1.0,
            padding_x: 0.0,
            padding_y: 0.0,
            radius_tl: 0.0,
            radius_tr: 0.0,
            radius_bl: 0.0,
            radius_br: 0.0,
            blur: 0.0,
            border: None,
            shadow: None,
            gradient: Some(BoxGradient {
                kind: "linear".to_string(),
                angle: 0.0,
                color_a: "#ff0000".to_string(),
                color_b: "#0000ff".to_string(),
            }),
        };
        let mut word = word_with_box(box_);
        word.background_color = None;
        word.background_opacity = 0.0;

        let w = 80u32;
        let h = 60u32;
        let font_store = FontStore::new();
        let mut canvas = vec![0u8; (w * h * 4) as usize];
        render_text(
            &mut canvas,
            w,
            h,
            &typo_with(vec![word]),
            1.0,
            &font_store,
            0,
            true,
            "test",
        );

        // Box spans x=10..50, y=10..30 (no padding).
        let left = canvas[((20 * 80 + 11) * 4) as usize];
        let right = canvas[((20 * 80 + 48) * 4) as usize];
        assert!(left > 200, "left edge is red-ish, got {}", left);
        assert!(right < 80, "right edge is blue-ish, got {}", right);
    }

    #[test]
    fn border_ring_draws_only_on_the_boundary() {
        let box_ = WordBox {
            enabled: true,
            color: [255, 0, 0, 255],
            opacity: 1.0,
            padding_x: 0.0,
            padding_y: 0.0,
            radius_tl: 0.0,
            radius_tr: 0.0,
            radius_bl: 0.0,
            radius_br: 0.0,
            blur: 0.0,
            border: Some(Border {
                width: 2.0,
                color: [0, 255, 0, 255],
            }),
            shadow: None,
            gradient: None,
        };
        let mut word = word_with_box(box_);
        word.background_color = None;
        word.background_opacity = 0.0;

        let w = 80u32;
        let h = 60u32;
        let font_store = FontStore::new();
        let mut canvas = vec![0u8; (w * h * 4) as usize];
        render_text(
            &mut canvas,
            w,
            h,
            &typo_with(vec![word]),
            1.0,
            &font_store,
            0,
            true,
            "test",
        );

        // Box spans x=8..52, y=8..32 (border inset by 2px). The border ring is
        // the outer 2px (lx ∈ [0,2)); interior fill starts at lx=2.
        assert!(
            canvas[((20 * 80 + 9) * 4 + 1) as usize] > 200,
            "border pixel is green"
        );
        // Interior (fill) is red, not green.
        assert!(canvas[((20 * 80 + 40) * 4) as usize] > 200, "fill is red");
        assert!(
            canvas[((20 * 80 + 40) * 4 + 1) as usize] < 80,
            "fill is not green"
        );
    }

    #[test]
    fn per_word_static_transforms_are_folded_into_render() {
        // Static offset_x moves the word right by 10px; verify the box moved.
        let box_ = WordBox {
            enabled: true,
            color: [255, 0, 0, 255],
            opacity: 1.0,
            padding_x: 0.0,
            padding_y: 0.0,
            radius_tl: 0.0,
            radius_tr: 0.0,
            radius_bl: 0.0,
            radius_br: 0.0,
            blur: 0.0,
            border: None,
            shadow: None,
            gradient: None,
        };
        let mut word = word_with_box(box_);
        word.background_color = None;
        word.background_opacity = 0.0;
        word.offset_x = 10.0;

        let w = 80u32;
        let h = 60u32;
        let font_store = FontStore::new();
        let mut canvas = vec![0u8; (w * h * 4) as usize];
        render_text(
            &mut canvas,
            w,
            h,
            &typo_with(vec![word]),
            1.0,
            &font_store,
            0,
            true,
            "test",
        );

        // Box now spans x = 10+10..50+10 = 20..60.
        assert!(
            alpha_at(&canvas, w, 15, 20) == 0,
            "box shifted right — left edge moved"
        );
        assert!(
            alpha_at(&canvas, w, 25, 20) > 200,
            "box shifted right — center present"
        );
    }

    #[test]
    fn property_trace_records_renderer_raster_composite_stages() {
        use ner_forensic::property_trace;

        property_trace::begin_job("trace-stage-test");
        let w = 80u32;
        let h = 60u32;
        let font_store = FontStore::new();

        // A blurred word: the evaluator resolved blur>0, so the Renderer stage
        // plans the blur primitive and Raster confirms the composited pass ran.
        let typo = typo_with(vec![word_with_blur(5.0)]);

        // Renderer stage (the executor calls this right after rasterizing).
        crate::diag::trace_renderer("clip-1", &typo, 1.0);

        // Raster + Composite stages are recorded from inside render_text.
        let mut canvas = vec![0u8; (w * h * 4) as usize];
        render_text(
            &mut canvas,
            w,
            h,
            &typo,
            1.0,
            &font_store,
            0,
            true,
            "clip-1",
        );

        let json = property_trace::drain_json();
        // Tests run in parallel and other render_text callers can record into
        // the process-global job store — select THIS clip instead of assuming
        // clips[0].
        let props = json["clips"]
            .as_array()
            .expect("properties")
            .iter()
            .find(|c| c["clipId"] == "clip-1")
            .and_then(|c| c["properties"].as_array())
            .expect("clip-1 properties");
        let stages_of = |prop: &str| -> Vec<String> {
            props
                .iter()
                .find(|p| p["property"] == prop)
                .map(|p| {
                    p["stages"]
                        .as_object()
                        .expect("stages map")
                        .keys()
                        .cloned()
                        .collect()
                })
                .unwrap_or_default()
        };

        let text_stages = stages_of("canonicalWord.text");
        for stage in ["Renderer", "Raster", "Composite"] {
            assert!(
                text_stages.contains(&stage.to_string()),
                "canonicalWord.text must be recorded at {stage}, got {text_stages:?}"
            );
        }
        // A blurred word also confirms the composited blur pass on both stages.
        for stage in ["Renderer", "Raster"] {
            let blur_stages = stages_of("canonicalWord.blur");
            assert!(
                blur_stages.contains(&stage.to_string()),
                "canonicalWord.blur must be recorded at {stage}, got {blur_stages:?}"
            );
        }
        // Healthy render must not report a false divergence.
        assert!(
            json["clips"][0]["firstDivergence"].is_null(),
            "no false divergence for a healthy render, got {:?}",
            json["clips"][0]["firstDivergence"]
        );
    }

    #[test]
    fn unified_caption_group_box_spans_gap_not_per_word_boxes() {
        // Renderer-consumption regression: with a unified `caption_group_box`, the
        // clip-level `boxColor` the evaluator inherits into every word's
        // `background_color` must NOT repaint one box per word. The renderer must
        // draw a single box spanning the whole run, so the GAP between two words is
        // filled (proving one unified box, not two).
        let make_word = |x: f64, idx: u32| {
            let mut w = word_with_blur(0.0);
            w.index = idx;
            w.x = x;
            w.y = 30.0;
            w.width = 40.0;
            w.height = 20.0;
            // Clip-level boxColor inherited into the per-word background_color —
            // this is exactly what used to repaint per-word boxes.
            w.background_color = Some("#ff0000".to_string());
            w.background_opacity = 1.0;
            w.word_box = None;
            w
        };
        let words = vec![make_word(30.0, 0), make_word(300.0, 1)];
        let mut typo = typo_with(words);
        typo.layout.word_behavior = "plain".to_string();
        typo.caption_group_box = Some(WordBox {
            enabled: true,
            color: [255, 0, 0, 255],
            opacity: 1.0,
            padding_x: 10.0,
            padding_y: 10.0,
            radius_tl: 0.0,
            radius_tr: 0.0,
            radius_bl: 0.0,
            radius_br: 0.0,
            blur: 0.0,
            border: None,
            shadow: None,
            gradient: None,
        });

        let w = 360u32;
        let h = 60u32;
        let font_store = FontStore::new();
        let mut canvas = vec![0u8; (w * h * 4) as usize];
        render_text(
            &mut canvas,
            w,
            h,
            &typo,
            1.0,
            &font_store,
            0,
            true,
            "clip-1",
        );

        // Gap midpoint (x=165) sits between the two words (10..50 and 280..320).
        // Only a unified box spanning 0..330 fills it; per-word boxes leave it empty.
        assert!(
            alpha_at(&canvas, w, 165, 30) > 200,
            "unified group box must span the gap between words (got {})",
            alpha_at(&canvas, w, 165, 30)
        );
        // Word regions are also filled (by the unified box).
        assert!(
            alpha_at(&canvas, w, 30, 30) > 200,
            "word-1 region filled by unified box"
        );
        assert!(
            alpha_at(&canvas, w, 300, 30) > 200,
            "word-2 region filled by unified box"
        );

        // Control: without a group box, per-word legacy backgrounds leave the gap empty.
        let mut typo_pw = typo.clone();
        typo_pw.caption_group_box = None;
        let mut canvas_pw = vec![0u8; (w * h * 4) as usize];
        render_text(
            &mut canvas_pw,
            w,
            h,
            &typo_pw,
            1.0,
            &font_store,
            0,
            true,
            "clip-1",
        );
        assert_eq!(
            alpha_at(&canvas_pw, w, 165, 30),
            0,
            "without group box, gap between per-word boxes must stay empty"
        );
    }

    #[test]
    fn unified_caption_group_box_draws_shadow() {
        // Renderer-consumption regression: the group box shadow (clip-level
        // effects.shadow / boxShadow) must actually be painted. `render_box_at`
        // only draws fill+border, so the shadow used to be dropped entirely.
        let mut word = word_with_blur(0.0);
        word.x = 60.0;
        word.y = 30.0;
        word.width = 40.0;
        word.height = 20.0;
        word.background_color = Some("#ff0000".to_string());
        word.background_opacity = 1.0;
        word.word_box = None;
        let mut typo = typo_with(vec![word]);
        typo.layout.word_behavior = "plain".to_string();
        typo.caption_group_box = Some(WordBox {
            enabled: true,
            color: [255, 0, 0, 255],
            opacity: 1.0,
            padding_x: 10.0,
            padding_y: 10.0,
            radius_tl: 0.0,
            radius_tr: 0.0,
            radius_bl: 0.0,
            radius_br: 0.0,
            blur: 0.0,
            border: None,
            shadow: Some(BoxShadow {
                x: 0.0,
                y: 8.0,
                blur: 6.0,
                color: [0, 0, 0, 180],
            }),
            gradient: None,
        });

        let w = 120u32;
        let h = 80u32;
        let font_store = FontStore::new();
        let mut canvas = vec![0u8; (w * h * 4) as usize];
        render_text(
            &mut canvas,
            w,
            h,
            &typo,
            1.0,
            &font_store,
            0,
            true,
            "clip-1",
        );

        // The shadow is offset +8y and blurred, so a few px below the box (y ~ 60)
        // should carry partial shadow alpha even outside the red fill.
        let shadow_alpha = alpha_at(&canvas, w, 60, 62);
        assert!(
            shadow_alpha > 0,
            "group box shadow must be painted below the box (got {})",
            shadow_alpha
        );
    }

    #[test]
    fn gradient_angle_matches_css_convention() {
        // Red→blue linear gradient over a 100x100 bbox.
        let g = TextGradient {
            kind: "linear".to_string(),
            angle: 90.0,
            stops: vec![(0.0, [255, 0, 0, 255]), (1.0, [0, 0, 255, 255])],
        };
        let bbox = (0.0, 0.0, 100.0, 100.0);
        // 90deg = to right: left edge red (0%), right edge blue (100%).
        let left = gradient_color_at(&g, 0.0, 50.0, bbox);
        let right = gradient_color_at(&g, 100.0, 50.0, bbox);
        assert_eq!(left[0], 255, "90deg left edge must be red");
        assert_eq!(right[2], 255, "90deg right edge must be blue");
        // 0deg = to top: bottom edge red (0%), top edge blue (100%).
        let g0 = TextGradient {
            angle: 0.0,
            ..g.clone()
        };
        let bottom = gradient_color_at(&g0, 50.0, 100.0, bbox);
        let top = gradient_color_at(&g0, 50.0, 0.0, bbox);
        assert_eq!(bottom[0], 255, "0deg bottom edge must be red");
        assert_eq!(top[2], 255, "0deg top edge must be blue");
    }

    /// Phase H: effect-algorithm verification. The `consumption_probe` suite
    /// proves each effect REACHES pixels; this suite locks the ALGORITHM each
    /// effect is rasterized with — direction, falloff profile, geometry —
    /// against Preview semantics. Static claims in the closure matrix
    /// (`text_render_ir::verdict_for`) are cross-checked against these tests.
    mod phase_h_effects {
        use super::*;

        const W: u32 = 220;
        const H: u32 = 160;

        #[test]
        fn word_opacity_scales_all_effect_layers() {
            // Container/animation opacity must dim EVERY layer (glow, shadow,
            // stroke, fill) proportionally — a half-opacity word must paint
            // roughly half the light, not full brightness.
            let total_light = |anim_opacity: f64| {
                let mut word = word_with_blur(0.0);
                word.text = "Hi".to_string();
                word.x = 110.0;
                word.y = 80.0;
                word.width = 40.0;
                word.height = 20.0;
                word.color = "#ffffff".to_string();
                word.background_color = None;
                word.background_opacity = 0.0;
                word.word_box = None;
                word.anim_opacity = anim_opacity;
                let mut typo = typo_with(vec![word]);
                typo.stroke = Some(Stroke {
                    width: 6.0,
                    color: [0, 0, 255, 255],
                });
                typo.glow_layers = vec![Glow {
                    amount: 1.0,
                    radius: 12.0,
                    color: [255, 255, 0, 255],
                }];
                let font_store = FontStore::new();
                let mut canvas = vec![0u8; (W * H * 4) as usize];
                render_text(
                    &mut canvas,
                    W,
                    H,
                    &typo,
                    1.0,
                    &font_store,
                    0,
                    true,
                    "opacity",
                );
                canvas.chunks_exact(4).map(|c| c[3] as u64).sum::<u64>()
            };
            let full = total_light(1.0);
            let half = total_light(0.5);
            eprintln!(
                "[DBG dim] full={} half={} ratio={:.3}",
                full,
                half,
                half as f64 / full as f64
            );
            assert!(half < full, "dimmed word must paint less light");
            let ratio = half as f64 / full as f64;
            assert!(
                (ratio - 0.5).abs() < 0.15,
                "half opacity ≈ half light, got {}",
                ratio
            );
        }

        /// Render a single-word fixture. `mutate_word` runs before
        /// `mutate_typo` so style-level tests can start from a clean word.
        fn render_fx(
            mutate_word: impl FnOnce(&mut WordLayout),
            mutate_typo: impl FnOnce(&mut EvaluatedTypography),
        ) -> Vec<u8> {
            let mut word = word_with_blur(0.0);
            word.text = "Hi".to_string();
            word.x = 110.0;
            word.y = 80.0;
            word.width = 40.0;
            word.height = 20.0;
            word.color = "#ffffff".to_string();
            word.background_color = None;
            word.background_opacity = 0.0;
            word.word_box = None;
            mutate_word(&mut word);
            let mut typo = typo_with(vec![word]);
            mutate_typo(&mut typo);
            let font_store = FontStore::new();
            let mut canvas = vec![0u8; (W * H * 4) as usize];
            render_text(
                &mut canvas,
                W,
                H,
                &typo,
                1.0,
                &font_store,
                0,
                true,
                "phase_h",
            );
            canvas
        }

        fn diff(a: &[u8], b: &[u8]) -> usize {
            a.iter().zip(b.iter()).filter(|(x, y)| x != y).count()
        }

        fn pixel_rgba(canvas: &[u8], x: i64, y: i64) -> (u8, u8, u8, u8) {
            let idx = ((y as usize) * W as usize + x as usize) * 4;
            (
                canvas[idx],
                canvas[idx + 1],
                canvas[idx + 2],
                canvas[idx + 3],
            )
        }

        /// Alpha bbox of non-transparent pixels in a WxH canvas.
        fn alpha_bbox(canvas: &[u8]) -> (i64, i64, i64, i64) {
            let h = canvas.len() / (W as usize * 4);
            let (mut minx, mut miny, mut maxx, mut maxy) = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
            for y in 0..h as i64 {
                for x in 0..W as i64 {
                    if canvas[((y * W as i64 + x) as usize) * 4 + 3] > 0 {
                        if x < minx {
                            minx = x;
                        }
                        if x > maxx {
                            maxx = x;
                        }
                        if y < miny {
                            miny = y;
                        }
                        if y > maxy {
                            maxy = y;
                        }
                    }
                }
            }
            (minx, miny, maxx, maxy)
        }

        // ── H1 gradient ──────────────────────────────────────────────────

        #[test]
        fn gradient_axis_is_monotonic_and_clamped_outside_bbox() {
            let g = TextGradient {
                kind: "linear".to_string(),
                angle: 90.0,
                stops: vec![(0.0, [255, 0, 0, 255]), (1.0, [0, 0, 255, 255])],
            };
            let bbox = (0.0, 0.0, 100.0, 50.0);
            let (mut prev_blue, mut prev_red) = (-1i16, 256i16);
            for x in [0.0, 25.0, 50.0, 75.0, 100.0] {
                let c = gradient_color_at(&g, x, 25.0, bbox);
                assert!(
                    (c[2] as i16) > prev_blue,
                    "blue channel must increase along the axis"
                );
                assert!(
                    (c[0] as i16) < prev_red,
                    "red channel must decrease along the axis"
                );
                prev_blue = c[2] as i16;
                prev_red = c[0] as i16;
            }
            // Values outside the bbox clamp to the end stops (CSS gradient
            // extension), so sampled colors never extrapolate past the stops.
            assert_eq!(
                gradient_color_at(&g, 100.0, 25.0, bbox),
                gradient_color_at(&g, 999.0, 25.0, bbox)
            );
            assert_eq!(
                gradient_color_at(&g, 0.0, 25.0, bbox),
                gradient_color_at(&g, -999.0, 25.0, bbox)
            );
        }

        #[test]
        fn gradient_multi_stop_interpolates_between_adjacent_stops() {
            let g = TextGradient {
                kind: "linear".to_string(),
                angle: 90.0,
                stops: vec![
                    (0.0, [0, 0, 0, 255]),
                    (0.5, [255, 0, 0, 255]),
                    (1.0, [255, 255, 255, 255]),
                ],
            };
            let bbox = (0.0, 0.0, 100.0, 10.0);
            // t = 0.25: midway between stop0 (black, pos 0) and stop1 (red, pos 0.5).
            let c = gradient_color_at(&g, 25.0, 5.0, bbox);
            assert!(
                (c[0] as i16 - 127).unsigned_abs() <= 2,
                "t=0.25 red ≈ 128, got {}",
                c[0]
            );
            assert!(
                c[1] < 2 && c[2] < 2,
                "green/blue stay 0 before the white stop, got {:?}",
                c
            );
        }

        #[test]
        fn gradient_radial_center_is_first_stop_edge_is_last() {
            let g = TextGradient {
                kind: "radial".to_string(),
                angle: 0.0,
                stops: vec![(0.0, [255, 0, 0, 255]), (1.0, [0, 0, 255, 255])],
            };
            let bbox = (0.0, 0.0, 100.0, 40.0);
            let center = gradient_color_at(&g, 50.0, 20.0, bbox);
            assert!(
                center[0] > 250,
                "radial center must be the first stop (red), got {:?}",
                center
            );
            let edge = gradient_color_at(&g, 100.0, 20.0, bbox);
            assert!(
                edge[2] > 200,
                "radial edge must reach the last stop (blue), got {:?}",
                edge
            );
        }

        // ── H2 box shadow ────────────────────────────────────────────────

        #[test]
        fn box_shadow_offset_direction_is_right_and_down() {
            // Hard shadow (+20x, +30y) must land the silhouette right+down from
            // the content box (CSS `box-shadow`; screen +y is down). word is at
            // (110,80) size 40x20, no padding → box spans (90,70)-(130,90).
            let mut word = word_with_blur(0.0);
            word.x = 110.0;
            word.y = 80.0;
            word.width = 40.0;
            word.height = 20.0;
            word.color = "#ff0000".to_string();
            word.background_color = None;
            word.background_opacity = 0.0;
            word.word_box = Some(WordBox {
                enabled: true,
                color: [255, 0, 0, 255],
                opacity: 1.0,
                padding_x: 0.0,
                padding_y: 0.0,
                radius_tl: 0.0,
                radius_tr: 0.0,
                radius_bl: 0.0,
                radius_br: 0.0,
                blur: 0.0,
                border: None,
                shadow: Some(BoxShadow {
                    x: 20.0,
                    y: 30.0,
                    blur: 0.0,
                    color: [0, 0, 0, 255],
                }),
                gradient: None,
            });
            let typo = typo_with(vec![word]);
            let font_store = FontStore::new();
            let mut canvas = vec![0u8; (W * H * 4) as usize];
            render_text(
                &mut canvas,
                W,
                H,
                &typo,
                1.0,
                &font_store,
                0,
                true,
                "phase_h",
            );

            // Shadow silhouette = box shifted (20,30) → (110,100)-(150,120).
            let inside_shadow = alpha_at(&canvas, W, 140, 110);
            assert!(
                inside_shadow > 200,
                "pixel right+down of the box must be the shadow, got {}",
                inside_shadow
            );
            let left_up_gap = alpha_at(&canvas, W, 84, 64);
            assert_eq!(
                left_up_gap, 0,
                "pixel left+up of the box must stay transparent (shadow is NOT mirrored)"
            );
            let between = alpha_at(&canvas, W, 100, 95);
            assert_eq!(
                between, 0,
                "gap between box (ends y=90) and shadow (starts y=100) must be empty"
            );
        }

        #[test]
        fn box_shadow_blur_falls_off_monotonically_with_sigma_half_blur() {
            // blur = 20 → sigma = 10. Walking outward from the box edge the
            // alpha must decay (Gaussian SDF tail) and reach ~e^-2 near 2σ.
            let mut word = word_with_blur(0.0);
            word.x = 110.0;
            word.y = 80.0;
            word.width = 40.0;
            word.height = 20.0;
            word.color = "#ff0000".to_string();
            word.background_color = None;
            word.background_opacity = 0.0;
            word.word_box = Some(WordBox {
                enabled: true,
                color: [255, 0, 0, 255],
                opacity: 1.0,
                padding_x: 0.0,
                padding_y: 0.0,
                radius_tl: 0.0,
                radius_tr: 0.0,
                radius_bl: 0.0,
                radius_br: 0.0,
                blur: 0.0,
                border: None,
                shadow: Some(BoxShadow {
                    x: 0.0,
                    y: 0.0,
                    blur: 20.0,
                    color: [0, 0, 0, 255],
                }),
                gradient: None,
            });
            let typo = typo_with(vec![word]);
            let font_store = FontStore::new();
            let mut canvas = vec![0u8; (W * H * 4) as usize];
            render_text(
                &mut canvas,
                W,
                H,
                &typo,
                1.0,
                &font_store,
                0,
                true,
                "phase_h",
            );

            // Box bottom edge y=90; walk down the shadow axis below the box.
            let near = alpha_at(&canvas, W, 110, 92);
            let mid = alpha_at(&canvas, W, 110, 100);
            let far = alpha_at(&canvas, W, 110, 112);
            assert!(
                near > mid && mid > far && far > 0,
                "shadow alpha must decay monotonically with distance: near={} mid={} far={}",
                near,
                mid,
                far
            );
            // ~2σ = 20px from the edge: exp(-2) ≈ 0.135 → well below mid.
            assert!(
                far < mid / 3,
                "2σ falloff must be steep: mid={} far={}",
                mid,
                far
            );
        }

        // ── H3 text shadow ───────────────────────────────────────────────

        #[test]
        fn text_shadow_direction_extends_silhouette_right_and_down() {
            // CSS text-shadow: +x right, +y down; painted behind the glyph.
            let base = render_fx(|_| {}, |_| {});
            let shadowed = render_fx(
                |w| {
                    w.word_shadow = Some(BoxShadow {
                        x: 12.0,
                        y: 8.0,
                        blur: 0.0,
                        color: [0, 0, 0, 255],
                    });
                },
                |_| {},
            );
            assert!(diff(&base, &shadowed) > 0, "word shadow must change pixels");

            let (bx0, by0, bx1, by1) = alpha_bbox(&base);
            let (sx0, sy0, sx1, sy1) = alpha_bbox(&shadowed);
            assert!(
                sx1 >= bx1 + 4,
                "shadow must extend the silhouette right ({} >= {})",
                sx1,
                bx1 + 4
            );
            assert!(
                sy1 >= by1 + 4,
                "shadow must extend the silhouette down ({} >= {})",
                sy1,
                by1 + 4
            );
            assert!(
                sx0 >= bx0 - 2 && sy0 >= by0 - 2,
                "shadow must NOT extend the silhouette up/left: ({},{}) vs base ({},{})",
                sx0,
                sy0,
                bx0,
                by0
            );
            // The newly-painted fringe is the shadow color (black), not glyph fill.
            let fr = pixel_rgba(&shadowed, bx1 + 2, by1 + 2);
            assert!(
                fr.3 > 0,
                "fringe pixel right+down of the glyph must be painted"
            );
            assert!(
                fr.0 + fr.1 + fr.2 < 60,
                "fringe pixel must be the shadow color (black), got {:?}",
                fr
            );
        }

        // ── H4 stroke ────────────────────────────────────────────────────

        #[test]
        fn stroke_is_centered_dilation_bounded_by_half_width() {
            // Stroke dilates the glyph by width/2 in every direction (canvas
            // strokeText = centered outline). Expansion must appear on all four
            // sides and never exceed the stroke width.
            let base = render_fx(|_| {}, |t| t.stroke = None);
            let stroked = render_fx(
                |_| {},
                |t| {
                    t.stroke = Some(Stroke {
                        width: 8.0,
                        color: [0, 0, 255, 255],
                    })
                },
            );
            assert!(diff(&base, &stroked) > 0, "stroke must change pixels");

            let (bx0, by0, bx1, by1) = alpha_bbox(&base);
            let (sx0, sy0, sx1, sy1) = alpha_bbox(&stroked);
            assert!(sx0 <= bx0 - 1, "stroke must expand left");
            assert!(sy0 <= by0 - 1, "stroke must expand up");
            assert!(sx1 >= bx1 + 1, "stroke must expand right");
            assert!(sy1 >= by1 + 1, "stroke must expand down");
            // Centered: each side grows by ≤ width/2 (+ antialias slack).
            assert!(bx0 - sx0 <= 5, "left growth {} ≤ width/2", bx0 - sx0);
            assert!(sx1 - bx1 <= 5, "right growth {} ≤ width/2", sx1 - bx1);
        }

        #[test]
        fn per_word_stroke_override_beats_style_level_stroke() {
            // word.word_stroke (per-word) must win over typography.stroke
            // (style-level), matching Preview's per-word override precedence.
            let stroked = render_fx(
                |w| {
                    w.word_stroke = Some(Stroke {
                        width: 8.0,
                        color: [0, 0, 255, 255],
                    })
                },
                |t| {
                    t.stroke = Some(Stroke {
                        width: 8.0,
                        color: [255, 0, 0, 255],
                    })
                },
            );
            let bbox = alpha_bbox(&stroked);
            // The outermost painted column is the stroke ring (glyph can't reach
            // it), so its color must be the per-word override (blue), not red.
            let ring = pixel_rgba(&stroked, bbox.0, (bbox.1 + bbox.3) / 2);
            assert_eq!(
                (ring.0, ring.1, ring.2),
                (0, 0, 255),
                "ring pixel {:?} must be the per-word stroke color (blue), the override wins",
                ring
            );
        }

        // ── H5 glow ──────────────────────────────────────────────────────

        #[test]
        fn glow_halo_extends_beyond_glyphs_with_glow_color() {
            let base = render_fx(|_| {}, |_| {});
            let glowing = render_fx(
                |_| {},
                |t| {
                    t.glow = Some(Glow {
                        amount: 1.0,
                        radius: 14.0,
                        color: [255, 255, 0, 255],
                    })
                },
            );
            assert!(diff(&base, &glowing) > 0, "glow must change pixels");

            let (bx0, by0, bx1, by1) = alpha_bbox(&base);
            let (gx0, gy0, gx1, gy1) = alpha_bbox(&glowing);
            assert!(
                gx0 <= bx0 - 2 && gy0 <= by0 - 2 && gx1 >= bx1 + 2 && gy1 >= by1 + 2,
                "glow halo must extend the silhouette on every side: base={:?} glow={:?}",
                (bx0, by0, bx1, by1),
                (gx0, gy0, gx1, gy1)
            );
            // The halo fringe carries the glow color (yellow), not glyph white.
            // Gaussian falloff makes the exact reach row-dependent (inter-glyph
            // gaps push the silhouette inward on some rows), so scan the whole
            // outermost column for its most-opaque pixel instead of probing a
            // single mid-height point.
            let mut fringe = (0u8, 0u8, 0u8, 0u8);
            let mut fringe_best = 0u8;
            for y in gy0..=gy1 {
                let px = pixel_rgba(&glowing, gx1, y);
                if px.3 > fringe_best {
                    fringe_best = px.3;
                    fringe = px;
                }
            }
            assert!(
                fringe.0 > 200 && fringe.2 < 60,
                "halo fringe must be the glow color, got {:?}",
                fringe
            );
        }

        #[test]
        fn large_radius_glow_is_a_smooth_halo_not_ghost_glyphs() {
            // Regression for the "repeated text / white splash" export bug:
            // the old renderer stamped 64+ full-alpha glyph copies on rings,
            // so a large-radius white glow produced hard ghost-glyph edges in
            // the halo band. The alpha-mask gaussian must instead fall off
            // SMOOTHLY x adjacent halo pixels differ gently, and points well
            // beyond the glyphs stay far from full alpha.
            let base = render_fx(|_| {}, |_| {});
            let glowing = render_fx(
                |_| {},
                |t| {
                    t.glow_layers = vec![Glow {
                        amount: 1.0,
                        radius: 60.0,
                        color: [255, 255, 255, 255],
                    }];
                },
            );
            let (bx0, by0, bx1, by1) = alpha_bbox(&base);
            let (gx0, gy0, gx1, gy1) = alpha_bbox(&glowing);
            assert!(
                gx0 < bx0 && gy0 < by0 && gx1 > bx1 && gy1 > by1,
                "halo must extend past glyphs: base={:?} glow={:?}",
                (bx0, by0, bx1, by1),
                (gx0, gy0, gx1, gy1)
            );

            // Scanline through the vertical middle of the right halo band
            // (between glyph edge and silhouette edge): no adjacent-pixel
            // alpha jump larger than 96 (a ghost glyph stamp would jump ~255).
            let y = (by0 + by1) / 2;
            let mut prev_a = pixel_rgba(&glowing, bx1 + 4, y).3;
            for x in (bx1 + 5)..gx1 {
                let a = pixel_rgba(&glowing, x, y).3;
                assert!(
                    (i32::from(a) - i32::from(prev_a)).abs() <= 96,
                    "halo must be smooth at x={x}: alpha {prev_a} -> {a}"
                );
                prev_a = a;
            }
        }

        #[test]
        fn all_glyph_shadow_layers_render_not_just_the_first() {
            // Regression: `effects.shadow` supports multiple layers (Preview
            // paints every layer as a CSS text-shadow); the native evaluator
            // collapsed them to `.first()`, so layers 2..n silently vanished.
            let glowing = render_fx(
                |w| {
                    w.color = "#ffffff".to_string();
                    w.background_color = None;
                    w.background_opacity = 0.0;
                },
                |t| {
                    t.glyph_shadow_layers = vec![
                        BoxShadow {
                            x: 16.0,
                            y: 0.0,
                            blur: 0.0,
                            color: [255, 0, 0, 255],
                        },
                        BoxShadow {
                            x: -16.0,
                            y: 0.0,
                            blur: 0.0,
                            color: [0, 0, 255, 255],
                        },
                    ];
                },
            );
            let mut red_right = 0u32;
            let mut blue_left = 0u32;
            for y in 0..H as i64 {
                for x in 0..W as i64 {
                    let px = pixel_rgba(&glowing, x, y);
                    if px.3 < 200 {
                        continue;
                    }
                    if px.0 > 180 && px.2 < 80 {
                        red_right += 1;
                    }
                    if px.2 > 180 && px.0 < 80 {
                        blue_left += 1;
                    }
                }
            }
            assert!(
                red_right > 20,
                "layer[0] (red, +x) must paint, got {red_right} px"
            );
            assert!(
                blue_left > 20,
                "layer[1] (blue, -x) must paint too, got {blue_left} px"
            );
        }

        #[test]
        fn per_word_shadow_override_beats_multi_layer_style() {
            // Precedence preserved: a per-word shadow replaces the style stack
            // entirely (Preview semantics) even when style layers exist.
            let out = render_fx(
                |w| {
                    w.color = "#ffffff".to_string();
                    w.background_color = None;
                    w.background_opacity = 0.0;
                    w.word_shadow = Some(BoxShadow {
                        x: 10.0,
                        y: 0.0,
                        blur: 0.0,
                        color: [0, 255, 0, 255],
                    });
                },
                |t| {
                    t.glyph_shadow_layers = vec![
                        BoxShadow {
                            x: 16.0,
                            y: 0.0,
                            blur: 0.0,
                            color: [255, 0, 0, 255],
                        },
                        BoxShadow {
                            x: -16.0,
                            y: 0.0,
                            blur: 0.0,
                            color: [0, 0, 255, 255],
                        },
                    ];
                },
            );
            let mut green = 0u32;
            let mut stray_style = 0u32;
            for y in 0..H as i64 {
                for x in 0..W as i64 {
                    let px = pixel_rgba(&out, x, y);
                    if px.3 < 200 {
                        continue;
                    }
                    if px.1 > 180 && px.0 < 80 && px.2 < 80 {
                        green += 1;
                    }
                    let is_red = px.0 > 180 && px.2 < 80 && px.1 < 80;
                    let is_blue = px.2 > 180 && px.0 < 80 && px.1 < 80;
                    if is_red || is_blue {
                        stray_style += 1;
                    }
                }
            }
            assert!(green > 20, "per-word override must paint, got {green} px");
            assert_eq!(
                stray_style, 0,
                "style layers must be fully replaced by the override, got {stray_style} px"
            );
        }

        // ── H6 style-level layer wiring (clip → renderer) ───────────────

        #[test]
        fn style_level_layers_are_consumed_without_per_word_overrides() {
            // The clip-level style surfaces (stroke_layers / glow_layers /
            // shadow_layers / text_gradient) must reach pixels on their own —
            // per-word carriers stay None. shadow_layers binds to box
            // backgrounds (glyph shadows use the text_shadow path).
            let plain_word = |w: &mut WordLayout| {
                w.word_box = Some(WordBox {
                    enabled: true,
                    color: [255, 0, 0, 255],
                    opacity: 1.0,
                    padding_x: 4.0,
                    padding_y: 4.0,
                    radius_tl: 0.0,
                    radius_tr: 0.0,
                    radius_bl: 0.0,
                    radius_br: 0.0,
                    blur: 0.0,
                    border: None,
                    shadow: None,
                    gradient: None,
                })
            };

            let off = render_fx(|w| w.word_stroke = None, |_| {});
            let on_stroke = render_fx(
                |w| w.word_stroke = None,
                |t| {
                    t.stroke_layers = vec![Stroke {
                        width: 6.0,
                        color: [0, 0, 255, 255],
                    }]
                },
            );
            assert!(
                diff(&off, &on_stroke) > 0,
                "style-level stroke_layers must be consumed"
            );

            let off_glow = render_fx(|w| w.word_glow = None, |_| {});
            let on_glow = render_fx(
                |w| w.word_glow = None,
                |t| {
                    t.glow_layers = vec![Glow {
                        amount: 1.0,
                        radius: 10.0,
                        color: [255, 255, 0, 255],
                    }]
                },
            );
            assert!(
                diff(&off_glow, &on_glow) > 0,
                "style-level glow_layers must be consumed"
            );

            let off_shadow = render_fx(plain_word, |_t| {});
            let on_shadow = render_fx(plain_word, |t| {
                t.shadow_layers = vec![BoxShadow {
                    x: 8.0,
                    y: 8.0,
                    blur: 6.0,
                    color: [0, 0, 0, 200],
                }]
            });
            assert!(
                diff(&off_shadow, &on_shadow) > 0,
                "style-level shadow_layers must be consumed on boxes"
            );

            let off_grad = render_fx(|_| {}, |_| {});
            let on_grad = render_fx(
                |_| {},
                |t| {
                    t.text_gradient = Some(TextGradient {
                        kind: "linear".to_string(),
                        angle: 90.0,
                        stops: vec![(0.0, [255, 0, 0, 255]), (1.0, [0, 0, 255, 255])],
                    })
                },
            );
            assert!(
                diff(&off_grad, &on_grad) > 0,
                "style-level text_gradient must be consumed"
            );
        }

        #[test]
        fn caption_group_box_shadow_uses_group_geometry_per_corner() {
            // The unified group box draws ONE shadow around the whole run with
            // the group's per-corner radius (not per-word), honoring blur > 0.
            let make_word = |x: f64, idx: u32| {
                let mut w = word_with_blur(0.0);
                w.index = idx;
                w.x = x;
                w.y = 60.0;
                w.width = 30.0;
                w.height = 20.0;
                w.background_color = Some("#ff0000".to_string());
                w.background_opacity = 1.0;
                w.word_box = None;
                w
            };
            let mut typo = typo_with(vec![make_word(60.0, 0), make_word(130.0, 1)]);
            typo.caption_group_box = Some(WordBox {
                enabled: true,
                color: [255, 0, 0, 255],
                opacity: 1.0,
                padding_x: 8.0,
                padding_y: 8.0,
                radius_tl: 10.0,
                radius_tr: 10.0,
                radius_bl: 10.0,
                radius_br: 10.0,
                blur: 0.0,
                border: None,
                shadow: Some(BoxShadow {
                    x: 0.0,
                    y: 10.0,
                    blur: 8.0,
                    color: [0, 0, 0, 255],
                }),
                gradient: None,
            });
            let font_store = FontStore::new();
            let mut canvas = vec![0u8; (W * H * 4) as usize];
            render_text(
                &mut canvas,
                W,
                H,
                &typo,
                1.0,
                &font_store,
                0,
                true,
                "phase_h",
            );

            // Group run spans x≈45..153; the shadow (y+10, blurred) must be
            // visible beneath the GROUP's gap (x≈92) — one shadow, not two.
            let under_gap = alpha_at(&canvas, W, 95, 82);
            assert!(
                under_gap > 40,
                "shadow must be present under the gap between the two words, got {}",
                under_gap
            );
            let beyond_edge = alpha_at(&canvas, W, 95, 105);
            assert_eq!(
                beyond_edge, 0,
                "far below the blurred shadow tail nothing may be painted"
            );
        }
    }

    /// Consumption-probe suite (P0 audit): for each visual feature, render the
    /// caption with the feature OFF vs ON and diff the rasters. A zero diff
    /// proves the renderer NEVER reads the value (a dead path); a non-zero diff
    /// proves it is consumed by `render_text`. This is the "did it reach
    /// pixels?" proof that the Snapshot→Eval parity matrix cannot provide.
    mod consumption_probe {
        use super::*;

        fn render_variant(
            word: WordLayout,
            mutate_typo: impl FnOnce(&mut EvaluatedTypography),
        ) -> Vec<u8> {
            let mut typo = typo_with(vec![word]);
            mutate_typo(&mut typo);
            let w = 220u32;
            let h = 160u32;
            let font_store = FontStore::new();
            let mut canvas = vec![0u8; (w * h * 4) as usize];
            render_text(&mut canvas, w, h, &typo, 1.0, &font_store, 0, true, "probe");
            canvas
        }

        fn diff_count(a: &[u8], b: &[u8]) -> usize {
            a.iter().zip(b.iter()).filter(|(x, y)| x != y).count()
        }

        /// Count non-transparent pixels in an RGBA raster — the RasterOutput
        /// stage summary used by the consumption audit (proves the renderer
        /// produced visible pixels for the stage under test).
        fn raster_nonempty_count(canvas: &[u8]) -> usize {
            canvas.chunks_exact(4).filter(|px| px[3] > 0).count()
        }

        #[test]
        fn raster_output_is_nonempty_for_boxed_text() {
            // RasterOutput stage: a boxed caption must yield visible pixels.
            let box_ = WordBox {
                enabled: true,
                color: [255, 0, 0, 255],
                opacity: 1.0,
                padding_x: 4.0,
                padding_y: 4.0,
                radius_tl: 0.0,
                radius_tr: 0.0,
                radius_bl: 0.0,
                radius_br: 0.0,
                blur: 0.0,
                border: None,
                shadow: None,
                gradient: None,
            };
            let canvas = render_variant(word_with_box(box_), |_| {});
            let nonempty = raster_nonempty_count(&canvas);
            assert!(
                nonempty > 100,
                "RasterOutput must contain visible pixels (got {})",
                nonempty
            );
            // GPUTransformOutput (text_<id>_f0_transform.png) is source * |scale|,
            // verified separately from the transform PNG dimensions.
        }

        // ── P1 (done): formerly-DEAD paths now change pixels (renderer reads them) ──

        #[test]
        fn letter_spacing_consumed() {
            let mut base = word_with_blur(0.0);
            base.color = "#ffffff".to_string();
            let off = render_variant(base.clone(), |t| t.letter_spacing = 0.0);
            let on = render_variant(base.clone(), |t| t.letter_spacing = 80.0);
            assert!(
                diff_count(&off, &on) > 0,
                "letter_spacing must change pixels (now consumed)"
            );
        }

        #[test]
        fn word_spacing_consumed() {
            let mut base = word_with_blur(0.0);
            base.color = "#ffffff".to_string();
            base.text = "a b".to_string(); // word_spacing only affects inter-word gaps
            let off = render_variant(base.clone(), |t| t.word_spacing = 0.0);
            let on = render_variant(base.clone(), |t| t.word_spacing = 80.0);
            assert!(
                diff_count(&off, &on) > 0,
                "word_spacing must change pixels (now consumed)"
            );
        }

        #[test]
        fn color_override_consumed() {
            let mut base = word_with_blur(0.0);
            base.color = "#ffffff".to_string();
            let off = render_variant(base.clone(), |_| {});
            base.color_override = Some([0u8, 255, 0, 255]);
            let on = render_variant(base.clone(), |_| {});
            assert!(
                diff_count(&off, &on) > 0,
                "color_over­ride must change pixels (now consumed)"
            );
        }

        #[test]
        fn font_weight_override_consumed() {
            let mut base = word_with_blur(0.0);
            base.color = "#ffffff".to_string();
            base.font_weight = 400.0;
            let off = render_variant(base.clone(), |_| {});
            base.font_weight_override = Some(900.0);
            let on = render_variant(base.clone(), |_| {});
            assert!(
                diff_count(&off, &on) > 0,
                "font_weight_override must change pixels (now consumed)"
            );
        }

        #[test]
        fn background_color_override_consumed() {
            // No word_box: the legacy background (word.background_color) is what
            // the renderer draws, so the override must change its pixels.
            let mut base = word_with_blur(0.0);
            base.color = "#ffffff".to_string();
            base.background_color = Some("#808080".to_string());
            let off = render_variant(base.clone(), |_| {});
            base.background_color_override = Some("#00ff00".to_string());
            let on = render_variant(base.clone(), |_| {});
            assert!(
                diff_count(&off, &on) > 0,
                "background_color_override must change pixels (now consumed)"
            );
        }

        #[test]
        fn skew_x_deg_consumed() {
            let mut base = word_with_blur(0.0);
            base.color = "#ffffff".to_string();
            let off = render_variant(base.clone(), |_| {});
            base.skew_x_deg = 45.0;
            let on = render_variant(base.clone(), |_| {});
            assert!(
                diff_count(&off, &on) > 0,
                "skew_x_deg must change pixels (now consumed)"
            );
        }

        // ── CONSUMED paths: feature changes pixels → renderer reads it ──

        #[test]
        fn glow_consumed() {
            let base = word_with_blur(0.0);
            let off = render_variant(base.clone(), |t| t.glow = None);
            let on = render_variant(base.clone(), |t| {
                t.glow = Some(Glow {
                    amount: 1.0,
                    radius: 14.0,
                    color: [255, 255, 0, 255],
                })
            });
            assert!(
                diff_count(&off, &on) > 0,
                "glow must change pixels (consumed)"
            );
        }

        #[test]
        fn text_shadow_consumed() {
            let mut base = word_with_blur(0.0);
            let off = render_variant(base.clone(), |_| {});
            base.word_shadow = Some(BoxShadow {
                x: 14.0,
                y: 14.0,
                blur: 8.0,
                color: [0, 0, 0, 255],
            });
            let on = render_variant(base.clone(), |_| {});
            assert!(
                diff_count(&off, &on) > 0,
                "per-word text shadow must change pixels (consumed)"
            );
        }

        #[test]
        fn stroke_consumed() {
            let mut base = word_with_blur(0.0);
            let off = render_variant(base.clone(), |_| {});
            base.word_stroke = Some(Stroke {
                width: 6.0,
                color: [0, 0, 255, 255],
            });
            let on = render_variant(base.clone(), |_| {});
            assert!(
                diff_count(&off, &on) > 0,
                "per-word stroke must change pixels (consumed)"
            );
        }

        #[test]
        fn box_shadow_consumed() {
            let box_ = WordBox {
                enabled: true,
                color: [255, 0, 0, 255],
                opacity: 1.0,
                padding_x: 4.0,
                padding_y: 4.0,
                radius_tl: 0.0,
                radius_tr: 0.0,
                radius_bl: 0.0,
                radius_br: 0.0,
                blur: 0.0,
                border: None,
                shadow: None,
                gradient: None,
            };
            let base = word_with_box(box_);
            let off = render_variant(base.clone(), |_| {});
            let mut on_word = base.clone();
            on_word.word_box.as_mut().unwrap().shadow = Some(BoxShadow {
                x: 20.0,
                y: 20.0,
                blur: 12.0,
                color: [0, 0, 0, 255],
            });
            let on = render_variant(on_word, |_| {});
            assert!(
                diff_count(&off, &on) > 0,
                "box shadow must change pixels (consumed)"
            );
        }

        #[test]
        fn text_gradient_consumed() {
            let base = word_with_blur(0.0);
            let off = render_variant(base.clone(), |t| t.text_gradient = None);
            let on = render_variant(base.clone(), |t| {
                t.text_gradient = Some(TextGradient {
                    kind: "linear".to_string(),
                    angle: 0.0,
                    stops: vec![(0.0, [255, 0, 0, 255]), (1.0, [0, 0, 255, 255])],
                })
            });
            assert!(
                diff_count(&off, &on) > 0,
                "text gradient must change pixels (consumed)"
            );
        }

        /// Run `f` with an in-memory tracing subscriber that captures every
        /// Run `f` with the per-thread route sink installed so the
        /// TEXT_RENDER_ROUTE diagnostic lines are captured into a fresh buffer,
        /// returned for assertions. EXPORT_DIAG is set here so any sibling
        /// diagnostics in `f` also fire during the test.
        fn with_route_logs<F: FnOnce()>(f: F) -> std::sync::Arc<std::sync::Mutex<Vec<String>>> {
            use std::sync::{Arc, Mutex};
            std::env::set_var("EXPORT_DIAG", "1");
            let logs = Arc::new(Mutex::new(Vec::<String>::new()));
            set_route_sink(Some(logs.clone()));
            f();
            set_route_sink(None);
            logs
        }

        fn route_summary(logs: &[String]) -> String {
            logs.iter()
                .find(|l| l.contains("TEXT_RENDER_ROUTE_SUMMARY"))
                .cloned()
                .unwrap_or_else(|| {
                    panic!("expected a TEXT_RENDER_ROUTE_SUMMARY line, got: {:?}", logs)
                })
        }

        #[test]
        fn text_render_route_trace_reports_unified_group_box_path() {
            // A plain text layer with a clip-level box MUST draw through the
            // unified caption_group_box path (Path A) and suppress the per-word
            // legacy path. The diagnostic must report group>0, per-word==0, OK.
            let logs = with_route_logs(|| {
                let mut w = word_with_blur(0.0);
                w.word_box = None;
                w.background_color = None;
                w.background_opacity = 0.0;
                let mut typo = typo_with(vec![w]);
                typo.caption_group_box = Some(WordBox {
                    enabled: true,
                    color: [255, 0, 0, 255],
                    opacity: 0.8,
                    padding_x: 8.0,
                    padding_y: 4.0,
                    radius_tl: 0.0,
                    radius_tr: 0.0,
                    radius_bl: 0.0,
                    radius_br: 0.0,
                    blur: 0.0,
                    border: None,
                    shadow: None,
                    gradient: None,
                });
                let font_store = FontStore::new();
                let mut canvas = vec![0u8; 200 * 200 * 4];
                render_text(
                    &mut canvas,
                    200,
                    200,
                    &typo,
                    1.0,
                    &font_store,
                    0,
                    true,
                    "test_clip",
                );
            });
            let summary = route_summary(&logs.lock().unwrap());
            assert!(
                summary.contains("group_box_draw_calls=1"),
                "Path A (group box) must fire: {}",
                summary
            );
            assert!(
                summary.contains("per_word_box_draw_calls=0"),
                "per-word path must be suppressed: {}",
                summary
            );
            assert!(
                summary.contains("OK:"),
                "verdict must be OK (unified path): {}",
                summary
            );
        }

        #[test]
        fn text_render_route_trace_reports_unified_per_word_path() {
            // With NO caption_group_box but a per-word background_color, the box
            // now renders through the SINGLE unified `render_box_at` (Path B was
            // deleted — see the bare-background branch in `render_word_block`).
            // The diagnostic must report group==0, per-word>0, and an OK verdict
            // (the per-word box is correct, no longer the "invisible box" BUG).
            let logs = with_route_logs(|| {
                // word_with_blur already carries background_color + opacity=1.0 and
                // word_box=None, so the unified per-word path is the only one active.
                let typo = typo_with(vec![word_with_blur(0.0)]);
                let font_store = FontStore::new();
                let mut canvas = vec![0u8; 200 * 200 * 4];
                render_text(
                    &mut canvas,
                    200,
                    200,
                    &typo,
                    1.0,
                    &font_store,
                    0,
                    true,
                    "test_clip",
                );
            });
            let summary = route_summary(&logs.lock().unwrap());
            assert!(
                summary.contains("group_box_draw_calls=0"),
                "group path must NOT fire when caption_group_box is absent: {}",
                summary
            );
            assert!(
                summary.contains("per_word_box_draw_calls=")
                    && !summary.contains("per_word_box_draw_calls=0"),
                "per-word (unified) path must fire: {}",
                summary
            );
            assert!(
                summary.contains("OK:"),
                "verdict must be OK (unified per-word box path): {}",
                summary
            );
        }

        /// Bounding box (in canvas pixels) of all non-transparent alpha. Used to
        /// prove a raster is glyph-shaped rather than a filled-opaque canvas.
        fn alpha_bbox(canvas: &[u8], w: u32) -> (i64, i64, i64, i64) {
            let h = canvas.len() / (w as usize * 4);
            let mut minx = i64::MAX;
            let mut miny = i64::MAX;
            let mut maxx = i64::MIN;
            let mut maxy = i64::MIN;
            for y in 0..h as i64 {
                for x in 0..w as i64 {
                    let a = canvas[((y * w as i64 + x) as usize) * 4 + 3];
                    if a > 0 {
                        if x < minx {
                            minx = x;
                        }
                        if x > maxx {
                            maxx = x;
                        }
                        if y < miny {
                            miny = y;
                        }
                        if y > maxy {
                            maxy = y;
                        }
                    }
                }
            }
            if minx == i64::MAX {
                (0, 0, -1, -1)
            } else {
                (minx, miny, maxx, maxy)
            }
        }

        /// Helper: two plain words with no box, on a transparent canvas.
        fn plain_words_no_box() -> Vec<WordLayout> {
            let mut a = word_with_blur(0.0);
            a.text = "New".to_string();
            a.x = 50.0;
            a.y = 40.0;
            a.width = 60.0;
            a.height = 30.0;
            a.background_color = None;
            a.background_opacity = 0.0;
            a.word_box = None;
            let mut b = word_with_blur(0.0);
            b.text = "Text".to_string();
            b.x = 170.0;
            b.y = 40.0;
            b.index = 1;
            b.position_in_line = 1;
            b.width = 60.0;
            b.height = 30.0;
            b.background_color = None;
            b.background_opacity = 0.0;
            b.word_box = None;
            vec![a, b]
        }

        #[test]
        fn text_raster_without_box_is_transparent_with_glyph_alpha() {
            // Regression for the "near-white / opaque raster" symptom: a plain text
            // layer with NO box must produce a mostly-transparent raster containing
            // only glyph pixels — never a filled-opaque canvas.
            let font_store = FontStore::new();
            let w = 240u32;
            let h = 90u32;
            let typo = typo_with(plain_words_no_box());
            let mut canvas = vec![0u8; (w * h * 4) as usize];
            render_text(&mut canvas, w, h, &typo, 1.0, &font_store, 0, true, "test");

            let total = (w * h) as usize;
            let transparent = canvas.chunks_exact(4).filter(|px| px[3] == 0).count();
            let alpha_sum: u32 = canvas.chunks_exact(4).map(|px| px[3] as u32).sum();
            assert!(alpha_sum > 0, "glyphs must paint non-zero alpha");
            assert!(
                transparent as f64 / total as f64 > 0.8,
                "raster must be mostly transparent, got {}/{} transparent",
                transparent,
                total
            );
            // Alpha must be glyph-shaped: non-empty and NOT spanning the whole canvas.
            let (minx, miny, maxx, maxy) = alpha_bbox(&canvas, w);
            assert!(maxx > minx && maxy > miny, "alpha bbox must be non-empty");
            assert!(
                maxx - minx < w as i64 - 4 && maxy - miny < h as i64 - 4,
                "alpha must not fill the entire canvas (got bbox {:?} in {}x{})",
                (minx, miny, maxx, maxy),
                w,
                h
            );
        }

        #[test]
        fn text_raster_with_group_box_adds_exactly_box_region() {
            // Plain text + one unified group box (radius=118, the real export's
            // corner setting). The raster must gain opaque box pixels over the
            // no-box baseline — proving the box is actually drawn, not skipped.
            let font_store = FontStore::new();
            let w = 240u32;
            let h = 90u32;

            let base = {
                let mut canvas = vec![0u8; (w * h * 4) as usize];
                render_text(
                    &mut canvas,
                    w,
                    h,
                    &typo_with(plain_words_no_box()),
                    1.0,
                    &font_store,
                    0,
                    true,
                    "test",
                );
                canvas
            };

            let mut boxed = vec![0u8; (w * h * 4) as usize];
            let mut typo = typo_with(plain_words_no_box());
            typo.caption_group_box = Some(WordBox {
                enabled: true,
                color: [234, 15, 15, 255],
                opacity: 0.8,
                padding_x: 16.0,
                padding_y: 8.0,
                radius_tl: 118.0,
                radius_tr: 118.0,
                radius_bl: 118.0,
                radius_br: 118.0,
                blur: 0.0,
                border: None,
                shadow: None,
                gradient: None,
            });
            render_text(
                &mut boxed,
                w,
                h,
                &typo,
                1.0,
                &font_store,
                0,
                true,
                "test_clip",
            );

            // The group box must add opaque box pixels over the no-box baseline.
            // (Path A firing is independently asserted by
            // `text_render_route_trace_reports_unified_group_box_path`; here we prove
            // the box is actually rasterized — including at the real export's
            // radius=118 corner setting.)
            let added: u32 = boxed
                .chunks_exact(4)
                .zip(base.chunks_exact(4))
                .map(|(c, b)| (c[3].saturating_sub(b[3])) as u32)
                .sum();
            assert!(
                added > 0,
                "group box must add opaque box pixels over the no-box baseline"
            );
        }
    }

    #[test]
    fn canonical_family_key_variants_collapse_only_style_suffixes() {
        let a = crate::text_renderer::canonical_family_key("Anonymous Pro");
        let b = crate::text_renderer::canonical_family_key("AnonymousPro-BoldItalic");
        let c = crate::text_renderer::canonical_family_key("Anonymous Pro Italic");
        assert_eq!(a, "anonymouspro");
        assert_eq!(b, "anonymouspro");
        assert_eq!(c, "anonymouspro");
        assert_ne!(
            crate::text_renderer::canonical_family_key("Proxima Nova"),
            crate::text_renderer::canonical_family_key("Proxima Nova Condensed")
        );
        assert_ne!(
            crate::text_renderer::canonical_family_key("Inter"),
            crate::text_renderer::canonical_family_key("Inter Variable")
        );
        assert_eq!(
            crate::text_renderer::canonical_family_key("InstrumentSerifItalic"),
            "instrumentserif"
        );
        assert_eq!(
            crate::text_renderer::canonical_family_key("InstrumentSerif-Italic"),
            "instrumentserif"
        );
    }

    #[test]
    fn clip_wide_shadow_does_not_cover_earlier_glyph() {
        // w1 at 80, w2 at 120, w2 shadow -40 lands exactly on w1. With clip-wide, w1 fill must be on top at its center.
        let mut w1 = word_with_blur(0.0);
        w1.text = "H".into();
        w1.x = 80.0;
        w1.y = 100.0;
        w1.width = 50.0;
        w1.height = 40.0;
        w1.font_family = "Inter".into();
        w1.color = "#ffffff".into();
        w1.font_size = 60.0;
        w1.word_shadow = None;
        let mut w2 = word_with_blur(0.0);
        w2.text = "H".into();
        w2.x = 120.0;
        w2.y = 100.0;
        w2.width = 50.0;
        w2.height = 40.0;
        w2.font_family = "Inter".into();
        w2.color = "#ffffff".into();
        w2.font_size = 60.0;
        w2.word_shadow = Some(BoxShadow {
            x: -40.0,
            y: 0.0,
            blur: 0.0,
            color: [255, 0, 0, 255],
        });
        w2.index = 1;
        let mut typo = typo_with(vec![w1, w2]);
        typo.glyph_shadow_layers = Vec::new();
        let store = FontStore::new();
        let mut canvas = vec![0u8; 300 * 200 * 4];
        render_text(
            &mut canvas,
            300,
            200,
            &typo,
            1.0,
            &store,
            0,
            true,
            "shadow_test",
        );
        // Center of w1 (80,100) should be white interior, not red. With per-word old order red would be on top.
        let idx = (100 * 300 + 80) * 4;
        let (r, g, b, a) = (
            canvas[idx],
            canvas[idx + 1],
            canvas[idx + 2],
            canvas[idx + 3],
        );
        assert!(a > 200, "center of w1 must be opaque, got a={}", a);
        // White fill should dominate; red shadow behind must not make pixel red.
        assert!(
            r > 200 && g > 200 && b > 200,
            "clip-wide: w1 center must be white, got r={} g={} b={}",
            r,
            g,
            b
        );
    }

    #[test]
    fn composited_word_keeps_atomic_stacking_between_direct_words() {
        let mut w1 = word_with_blur(0.0);
        w1.text = "A".into();
        w1.x = 60.0;
        w1.y = 100.0;
        w1.width = 30.0;
        w1.height = 30.0;
        w1.font_family = "Inter".into();
        w1.color = "#ffffff".into();
        let mut w2 = word_with_blur(0.0);
        w2.text = "B".into();
        w2.x = 120.0;
        w2.y = 100.0;
        w2.width = 30.0;
        w2.height = 30.0;
        w2.font_family = "Inter".into();
        w2.color = "#ffffff".into();
        w2.word_shadow = Some(BoxShadow {
            x: -50.0,
            y: 0.0,
            blur: 0.0,
            color: [0, 255, 0, 255],
        });
        w2.rotation = 15.0;
        w2.index = 1;
        let mut w3 = word_with_blur(0.0);
        w3.text = "C".into();
        w3.x = 180.0;
        w3.y = 100.0;
        w3.width = 30.0;
        w3.height = 30.0;
        w3.font_family = "Inter".into();
        w3.color = "#ffffff".into();
        w3.index = 2;
        let mut typo = typo_with(vec![w1, w2, w3]);
        typo.glyph_shadow_layers = Vec::new();
        let store = FontStore::new();
        let mut canvas = vec![0u8; 300 * 200 * 4];
        render_text(
            &mut canvas,
            300,
            200,
            &typo,
            1.0,
            &store,
            0,
            true,
            "composited_test",
        );
        let alpha = |x: usize, y: usize| canvas[(y * 300 + x) * 4 + 3];
        assert!(
            alpha(120, 100) > 0 || alpha(115, 100) > 0,
            "composited word B must paint"
        );
    }

    #[test]
    fn route_sink_installation_does_not_change_rendered_pixels() {
        use std::sync::{Arc, Mutex};

        let mut word = word_with_blur(0.0);
        word.text = "Route".to_string();
        word.x = 80.0;
        word.y = 50.0;
        word.width = 90.0;
        word.height = 30.0;
        let typo = typo_with(vec![word]);
        let store = FontStore::new();
        let (w, h) = (240u32, 120u32);

        let mut plain = vec![0u8; (w * h * 4) as usize];
        render_text(
            &mut plain,
            w,
            h,
            &typo,
            1.0,
            &store,
            0,
            false,
            "route-parity",
        );

        let logs = Arc::new(Mutex::new(Vec::<String>::new()));
        set_route_sink(Some(logs.clone()));
        assert!(
            route_diagnostics_enabled(),
            "an installed route sink must enable route diagnostics"
        );
        let mut routed = vec![0u8; (w * h * 4) as usize];
        render_text(
            &mut routed,
            w,
            h,
            &typo,
            1.0,
            &store,
            0,
            false,
            "route-parity",
        );
        set_route_sink(None);

        assert_eq!(
            routed, plain,
            "installing the diagnostic route sink must not change pixels"
        );
        assert!(
            logs.lock()
                .unwrap()
                .iter()
                .any(|line| line.contains("TEXT_RENDER_ROUTE_SUMMARY")),
            "an installed sink must still receive the route summary"
        );
    }
}
