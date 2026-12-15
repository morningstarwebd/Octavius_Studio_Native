//! word_resolve.rs — Rust port of the caption color/opacity resolution and
//! canonical word emission (Phase 2 TS `caption-word-evaluator.ts`).
//!
//! Responsibilities (evaluator only — renderers never duplicate these):
//!  - `parse_color`: exact port of the TS `parseColor` (canonical RGBA).
//!  - `resolve_word_color` / `resolve_word_opacity`: headless ports of the
//!    preview caption renderer's `getWordColor` / `getWordOpacity`.
//!  - `resolve_canonical_words`: map a resolved caption layout (the Rust
//!    `WordLayout` list) to fully-populated `CanonicalWord`s with a key-set
//!    identical to the TS serializer (asserted by the inventory gate).

use ner_snapshot::Clip;

use std::collections::HashMap;

use super::canonical::{
    CanonicalAnimOutput, CanonicalAnimationMeta, CanonicalColor, CanonicalGlow, CanonicalGradient,
    CanonicalGradientStop, CanonicalShadow, CanonicalStroke, CanonicalWord, CanonicalWordInput,
};
use super::types::{Border, BoxGradient, TypographyStyle, WordBox, WordLayout};
use super::word_animation::{self, evaluate_word_animation_at_frame};

const WHITE: CanonicalColor = CanonicalColor {
    r: 255,
    g: 255,
    b: 255,
    a: 255,
};

fn clamp_channel(n: f64) -> u8 {
    n.round().clamp(0.0, 255.0) as u8
}

/// Exact port of the TS `parseColor`. Accepts `#rgb`, `#rrggbb`, `#rrggbbaa`
/// and `rgb()/rgba()`; anything unrecognized resolves to opaque white (the
/// frozen resolved default).
pub fn parse_color(color: &str) -> CanonicalColor {
    let value = color.trim();

    if let Some(hex) = value.strip_prefix('#') {
        let chars: Vec<char> = hex.chars().collect();
        let pair = |c1: char, c2: char| {
            let mut buf = [0u8; 2];
            let s = c1.encode_utf8(&mut buf);
            let mut buf2 = [0u8; 2];
            let s2 = c2.encode_utf8(&mut buf2);
            u8::from_str_radix(&format!("{s}{s2}"), 16).ok()
        };
        let parsed = match chars.len() {
            3 => pair(chars[0], chars[0]).and_then(|r| {
                pair(chars[1], chars[1]).and_then(|g| {
                    pair(chars[2], chars[2]).map(|b| CanonicalColor { r, g, b, a: 255 })
                })
            }),
            6 => pair(chars[0], chars[1]).and_then(|r| {
                pair(chars[2], chars[3]).and_then(|g| {
                    pair(chars[4], chars[5]).map(|b| CanonicalColor { r, g, b, a: 255 })
                })
            }),
            8 => pair(chars[0], chars[1]).and_then(|r| {
                pair(chars[2], chars[3]).and_then(|g| {
                    pair(chars[4], chars[5]).and_then(|b| {
                        pair(chars[6], chars[7]).map(|a| CanonicalColor { r, g, b, a })
                    })
                })
            }),
            _ => None,
        };
        if let Some(color) = parsed {
            return color;
        }
        return WHITE;
    }

    if let Some(color) = parse_rgba(value) {
        return color;
    }

    WHITE
}

/// Port of the TS `rgba?\(\s*([0-9.]+)[,\s]+([0-9.]+)[,\s]+([0-9.]+)(?:[,\s/]+([0-9.]+))?\s*\)`
/// parser. The 4th channel is optional and scaled to 0..255.
fn parse_rgba(value: &str) -> Option<CanonicalColor> {
    let lower = value.to_ascii_lowercase();
    let open = lower.find('(')?;
    if !lower.starts_with("rgb") {
        return None;
    }
    if !lower.ends_with(')') {
        return None;
    }
    let inner = &lower[open + 1..lower.len() - 1];
    let parts: Vec<&str> = inner
        .split(|c: char| c == ',' || c == '/' || c.is_whitespace())
        .filter(|s| !s.is_empty())
        .collect();
    if parts.len() < 3 {
        return None;
    }
    let num = |s: &str| s.parse::<f64>().ok();
    let r = num(parts[0])?;
    let g = num(parts[1])?;
    let b = num(parts[2])?;
    let alpha = if parts.len() >= 4 {
        num(parts[3])?
    } else {
        1.0
    };
    Some(CanonicalColor {
        r: clamp_channel(r),
        g: clamp_channel(g),
        b: clamp_channel(b),
        a: clamp_channel(alpha * 255.0),
    })
}

// ─── Word behavior + color/opacity resolution ──────────────────────────────

/// The `details.wordBehavior` object (only the fields the evaluator needs).
#[derive(Debug, Clone, Default)]
pub struct WordBehavior {
    pub mode: String,
    pub active_word_color: Option<String>,
    pub inactive_word_opacity: Option<f64>,
}

/// Resolved color defaults for a caption clip.
pub struct WordBehaviorDefaults {
    pub color: String,
    pub active_color: String,
    pub appeared_color: String,
    pub is_keyword_color: String,
}

pub fn read_word_behavior(clip: &Clip) -> WordBehavior {
    let wb = clip.details.get("wordBehavior").and_then(|v| v.as_object());
    WordBehavior {
        mode: wb
            .and_then(|o| o.get("mode"))
            .and_then(|v| v.as_str())
            .unwrap_or("plain")
            .to_string(),
        active_word_color: wb
            .and_then(|o| o.get("activeWordColor"))
            .and_then(|v| v.as_str())
            .map(String::from),
        inactive_word_opacity: wb
            .and_then(|o| o.get("inactiveWordOpacity"))
            .and_then(|v| v.as_f64()),
    }
}

/// Resolved color defaults for a caption clip (`color`, `activeColor`,
/// `appearedColor`, `isKeywordColor`), mirroring the TS evaluator's defaults.
pub fn read_word_defaults(clip: &Clip) -> WordBehaviorDefaults {
    let details = &clip.details;
    WordBehaviorDefaults {
        color: details
            .get("color")
            .and_then(|v| v.as_str())
            .unwrap_or("#FFFFFF")
            .to_string(),
        active_color: details
            .get("activeColor")
            .and_then(|v| v.as_str())
            .unwrap_or("#FFD700")
            .to_string(),
        appeared_color: details
            .get("appearedColor")
            .and_then(|v| v.as_str())
            .unwrap_or("#FFFFFF")
            .to_string(),
        is_keyword_color: details
            .get("isKeywordColor")
            .and_then(|v| v.as_str())
            .unwrap_or("transparent")
            .to_string(),
    }
}

/// Port of the preview renderer's `getWordColor` (as exported by the TS
/// evaluator's `resolveWordColor`). Per-word color overrides are applied by
/// the layout layer before this runs.
pub fn resolve_word_color(
    is_keyword: bool,
    is_active: bool,
    is_appeared: bool,
    word_behavior: &WordBehavior,
    defaults: &WordBehaviorDefaults,
) -> String {
    match word_behavior.mode.as_str() {
        "keywordHighlight" => {
            if is_keyword {
                if defaults.is_keyword_color != "transparent" {
                    defaults.is_keyword_color.clone()
                } else {
                    word_behavior
                        .active_word_color
                        .clone()
                        .unwrap_or_else(|| defaults.active_color.clone())
                }
            } else {
                defaults.color.clone()
            }
        }
        "currentWord" => {
            if is_active {
                word_behavior
                    .active_word_color
                    .clone()
                    .unwrap_or_else(|| defaults.active_color.clone())
            } else if is_appeared {
                defaults.appeared_color.clone()
            } else {
                defaults.color.clone()
            }
        }
        "bubbleHighlight" | "singleWordPunch" => {
            if is_keyword {
                word_behavior
                    .active_word_color
                    .clone()
                    .unwrap_or_else(|| "#FFFFFF".to_string())
            } else {
                defaults.color.clone()
            }
        }
        "blurInactive" | "glass" => defaults.color.clone(),
        // plain, doubleLine, stackedLines, splitBlocks, retroPixel
        _ => {
            if is_active {
                word_behavior
                    .active_word_color
                    .clone()
                    .unwrap_or_else(|| defaults.active_color.clone())
            } else if is_appeared {
                defaults.appeared_color.clone()
            } else {
                defaults.color.clone()
            }
        }
    }
}

/// Port of the preview renderer's `getWordOpacity` (as exported by the TS
/// evaluator's `resolveWordOpacity`).
pub fn resolve_word_opacity(
    mode: &str,
    is_active: bool,
    is_appeared: bool,
    anim_opacity: f64,
    inactive_word_opacity: Option<f64>,
) -> f64 {
    match mode {
        "blurInactive" => {
            // Respect the entry animation while running (wordReveal etc).
            // Once it settles, future words are dim, past/active full opacity.
            if anim_opacity < 1.0 {
                anim_opacity
            } else if !is_appeared {
                inactive_word_opacity.unwrap_or(0.4)
            } else {
                anim_opacity
            }
        }
        "glass" => {
            if is_active {
                1.0
            } else {
                0.7
            }
        }
        _ => anim_opacity,
    }
}

/// Port of the preview caption renderer's container-box background for the
/// "boxed" caption modes (`splitBlocks`, `stackedLines`, `doubleLine`). The
/// browser paints ONE background from the clip-level `box*` fields — a single
/// unified box for `splitBlocks`, one per line for `stackedLines` /
/// `doubleLine` (see `caption-word-renderer.tsx`). Returns `None` when no
/// container box is enabled, so the per-word `WordLayout.word_box` path stays
/// authoritative for every other mode.
///
/// The resolved box mirrors `resolve_word_box`'s `WordBox` shape (solid color,
/// gradient, or glass) with the same padding/radius/border defaults the
/// preview uses (`boxPaddingX` 16, `boxPaddingY` 8, `boxRadius` 8). Per the
/// preview fallback path, the container box carries no shadow or blur.
pub fn caption_group_box_for(clip: &Clip) -> Option<WordBox> {
    let d = &clip.details;
    let enabled = d
        .get("boxBackgroundEnabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if !enabled {
        return None;
    }
    let color_str = d
        .get("boxColor")
        .and_then(|v| v.as_str())
        .unwrap_or("transparent");
    if color_str == "transparent" || color_str.trim().is_empty() {
        return None;
    }
    let box_style = d
        .get("boxStyle")
        .and_then(|v| v.as_str())
        .unwrap_or("solid");
    let (color, opacity) = if box_style == "glass" {
        let op = d.get("boxOpacity").and_then(|v| v.as_f64()).unwrap_or(0.8);
        ([255u8, 255u8, 255u8, 255u8], op * 0.15)
    } else {
        let c = parse_color(color_str);
        let op = d.get("boxOpacity").and_then(|v| v.as_f64()).unwrap_or(0.8);
        ([c.r, c.g, c.b, c.a], op)
    };
    let radius = d.get("boxRadius").and_then(|v| v.as_f64()).unwrap_or(8.0);
    let pad_x = d
        .get("boxPaddingX")
        .and_then(|v| v.as_f64())
        .unwrap_or(16.0);
    let pad_y = d.get("boxPaddingY").and_then(|v| v.as_f64()).unwrap_or(8.0);
    let border_w = d
        .get("boxBorderWidth")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let border_color = d
        .get("boxBorderColor")
        .and_then(|v| v.as_str())
        .map(|s| {
            let c = parse_color(s);
            [c.r, c.g, c.b, c.a]
        })
        .unwrap_or([255, 255, 255, 255]);
    let gradient = if box_style == "gradient" {
        Some(BoxGradient {
            kind: d
                .get("boxGradientType")
                .and_then(|v| v.as_str())
                .unwrap_or("linear")
                .to_string(),
            angle: d
                .get("boxGradientAngle")
                .and_then(|v| v.as_f64())
                .unwrap_or(90.0),
            color_a: d
                .get("boxGradientColorA")
                .and_then(|v| v.as_str())
                .unwrap_or("#ffffff")
                .to_string(),
            color_b: d
                .get("boxGradientColorB")
                .and_then(|v| v.as_str())
                .unwrap_or("#c4b5fd")
                .to_string(),
        })
    } else {
        None
    };
    Some(WordBox {
        enabled: true,
        color,
        opacity,
        padding_x: pad_x,
        padding_y: pad_y,
        radius_tl: radius,
        radius_tr: radius,
        radius_bl: radius,
        radius_br: radius,
        blur: 0.0,
        border: if border_w > 0.0 {
            Some(Border {
                width: border_w,
                color: border_color,
            })
        } else {
            None
        },
        shadow: None,
        gradient,
    })
}

/// Resolve the clip-level container background for a plain-text run (or any
/// non-caption mode). This is the unified "text run background" Preview draws
/// around the whole phrase — one continuous box, NOT one per word.
///
/// Returns `None` when any word carries its own per-word background override
/// (`wordBackgroundColor` etc.), so per-word backgrounds keep working and only
/// the clip-level box is unified. Resolution uses [`resolve_word_box`] so it
/// inherits full fidelity (per-corner radius, border, gradient, glass) and the
/// camelCase/snake_case keypath tolerance from the per-word path.
pub fn resolve_text_group_box(
    clip: &Clip,
    bg_fallback: (Option<&str>, f64),
    has_per_word_bg: bool,
) -> Option<WordBox> {
    if has_per_word_bg {
        return None;
    }
    crate::typography_eval::resolve_word_box(&clip.details, 0, bg_fallback)
}

// ─── Style → canonical decoration conversions ──────────────────────────────

pub fn color_from_rgba(c: [u8; 4]) -> CanonicalColor {
    CanonicalColor {
        r: c[0],
        g: c[1],
        b: c[2],
        a: c[3],
    }
}

pub fn canonical_shadow(style: &TypographyStyle) -> Option<CanonicalShadow> {
    style.box_shadow.map(|s| CanonicalShadow {
        x: s.x,
        y: s.y,
        blur: s.blur,
        color: color_from_rgba(s.color),
    })
}

pub fn canonical_stroke(style: &TypographyStyle) -> Option<CanonicalStroke> {
    style.stroke.map(|s| CanonicalStroke {
        width: s.width,
        color: color_from_rgba(s.color),
    })
}

pub fn canonical_glow(style: &TypographyStyle) -> Option<CanonicalGlow> {
    style.glow.map(|g| CanonicalGlow {
        amount: g.amount,
        radius: g.radius,
        color: color_from_rgba(g.color),
    })
}

pub fn canonical_gradient(style: &TypographyStyle) -> Option<CanonicalGradient> {
    style.text_gradient.as_ref().map(|g| CanonicalGradient {
        angle: g.angle,
        stops: g
            .stops
            .iter()
            .map(|(pos, c)| CanonicalGradientStop {
                position: *pos,
                color: color_from_rgba(*c),
            })
            .collect(),
    })
}

/// Convert the box background gradient (2 color stops as CSS strings) to the
/// canonical shape: angle + two stops at positions 0.0 and 1.0. The linear/
/// radial kind is not carried in the canonical gradient.
pub fn canonical_box_gradient(g: &BoxGradient) -> CanonicalGradient {
    CanonicalGradient {
        angle: g.angle,
        stops: vec![
            CanonicalGradientStop {
                position: 0.0,
                color: parse_color(&g.color_a),
            },
            CanonicalGradientStop {
                position: 1.0,
                color: parse_color(&g.color_b),
            },
        ],
    }
}

fn font_style_static(s: &str) -> &'static str {
    match s {
        "italic" => "italic",
        "oblique" => "oblique",
        _ => "normal",
    }
}

// ─── Details-derived canonical state (F3 contract) ─────────────────────────
//
// The canonical schema describes RESOLVED per-word state, not the renderer's
// internal grouping. Contract (see specs/canonical-text-schema/CONTRACT.md):
//
//   1. Glyph paint (stroke/glow/shadow/fillGradient) is materialized on every
//      word from clip-level keys — identical values, because rendering is
//      per-glyph and consumers must not re-derive inheritance rules.
//   2. Box/background state is per-word only when the box is actually
//      word-scoped: `boxBackgroundEnabled` or an explicit per-word override.
//      A bare legacy `backgroundColor` stays container-only (word field null).
//   3. `canonicalTypography` mirrors ONLY the legacy text keys; caption box*
//      keys surface there solely via `backgroundGradient`.
//
// Both helpers are exact ports of the TS chains in
// `caption-word-evaluator.ts:resolvedWordToCanonical` and
// `canonical-parity-utils.ts:typographyInputFromDetails`.

/// Glyph paint resolved from clip-level details (identical on every word).
#[derive(Debug, Clone, Default)]
pub(crate) struct GlyphPaint {
    pub stroke: Option<CanonicalStroke>,
    pub glow: Option<CanonicalGlow>,
    pub shadow: Option<CanonicalShadow>,
    pub fill_gradient: Option<CanonicalGradient>,
}

pub(crate) fn glyph_paint_from_details(details: &HashMap<String, serde_json::Value>) -> GlyphPaint {
    let get_obj = |key: &str| details.get(key).and_then(|v| v.as_object()).cloned();

    // Stroke: effects.stroke.layers[0] (enabled) else borderWidth/borderColor.
    let stroke = get_obj("effects")
        .and_then(|e| e.get("stroke").map(|s| s.clone()))
        .and_then(|s| s.as_object().cloned())
        .filter(|s| s.get("enabled").and_then(|v| v.as_bool()) == Some(true))
        .and_then(|s| {
            s.get("layers")
                .and_then(|v| v.as_array())
                .and_then(|l| l.first())
                .and_then(|l| l.as_object())
                .map(|layer| {
                    let width = layer.get("width").and_then(|v| v.as_f64()).unwrap_or(1.0);
                    let color = parse_color(
                        layer
                            .get("color")
                            .and_then(|v| v.as_str())
                            .unwrap_or("#000000"),
                    );
                    let opacity = layer.get("opacity").and_then(|v| v.as_f64()).unwrap_or(1.0);
                    CanonicalStroke {
                        width,
                        color: with_alpha(color, opacity),
                    }
                })
        })
        .or_else(|| {
            let bw = details
                .get("borderWidth")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            (bw > 0.0).then(|| CanonicalStroke {
                width: bw,
                color: parse_color(
                    details
                        .get("borderColor")
                        .and_then(|v| v.as_str())
                        .unwrap_or("#000000"),
                ),
            })
        });

    // Glow: details.glow {enabled,...} or effects.glow.layers[0].
    let glow_from_obj = |o: &serde_json::Map<String, serde_json::Value>| {
        o.get("enabled").and_then(|v| v.as_bool()) == Some(true)
    };
    let glow = get_obj("glow")
        .filter(|g| glow_from_obj(g))
        .map(|g| CanonicalGlow {
            amount: g.get("opacity").and_then(|v| v.as_f64()).unwrap_or(1.0),
            radius: g.get("blur").and_then(|v| v.as_f64()).unwrap_or(18.0),
            color: parse_color(g.get("color").and_then(|v| v.as_str()).unwrap_or("#c4b5fd")),
        })
        .or_else(|| {
            get_obj("effects")
                .and_then(|e| e.get("glow").cloned())
                .and_then(|g| g.as_object().cloned())
                .filter(|g| glow_from_obj(g))
                .and_then(|g| {
                    g.get("layers")
                        .and_then(|v| v.as_array())
                        .and_then(|l| l.first())
                        .and_then(|l| l.as_object())
                        .map(|layer| CanonicalGlow {
                            amount: layer.get("opacity").and_then(|v| v.as_f64()).unwrap_or(1.0),
                            radius: layer.get("blur").and_then(|v| v.as_f64()).unwrap_or(18.0),
                            color: parse_color(
                                layer
                                    .get("color")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("#ffffff"),
                            ),
                        })
                })
        });

    // Shadow: boxShadow2 gated on explicit enabled:true, else legacy boxShadow.
    let shadow = get_obj("boxShadow2")
        .filter(|s| s.get("enabled").and_then(|v| v.as_bool()) == Some(true))
        .map(|s| {
            let color = parse_color(s.get("color").and_then(|v| v.as_str()).unwrap_or("#000000"));
            let opacity = s.get("opacity").and_then(|v| v.as_f64()).unwrap_or(1.0);
            CanonicalShadow {
                x: s.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0),
                y: s.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0),
                blur: s.get("blur").and_then(|v| v.as_f64()).unwrap_or(0.0),
                color: with_alpha(color, opacity),
            }
        })
        .or_else(|| {
            get_obj("boxShadow").map(|s| CanonicalShadow {
                x: s.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0),
                y: s.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0),
                blur: s.get("blur").and_then(|v| v.as_f64()).unwrap_or(0.0),
                color: parse_color(s.get("color").and_then(|v| v.as_str()).unwrap_or("#000000")),
            })
        });

    // Fill gradient: textGradient.enabled → multi-stop or colorA/colorB pair.
    let fill_gradient = get_obj("textGradient")
        .filter(|t| t.get("enabled").and_then(|v| v.as_bool()) == Some(true))
        .map(|t| {
            let stops: Vec<CanonicalGradientStop> = t
                .get("stops")
                .and_then(|v| v.as_array())
                .filter(|a| !a.is_empty())
                .map(|a| {
                    a.iter()
                        .map(|s| {
                            let o = s.as_object();
                            CanonicalGradientStop {
                                position: o
                                    .and_then(|o| o.get("position"))
                                    .and_then(|v| v.as_f64())
                                    .unwrap_or(0.0),
                                color: parse_color(
                                    o.and_then(|o| o.get("color"))
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("#ffffff"),
                                ),
                            }
                        })
                        .collect()
                })
                .unwrap_or_else(|| {
                    vec![
                        CanonicalGradientStop {
                            position: 0.0,
                            color: parse_color(
                                t.get("colorA")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("#ffffff"),
                            ),
                        },
                        CanonicalGradientStop {
                            position: 1.0,
                            color: parse_color(
                                t.get("colorB")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("#c4b5fd"),
                            ),
                        },
                    ]
                });
            CanonicalGradient {
                angle: t.get("angle").and_then(|v| v.as_f64()).unwrap_or(90.0),
                stops,
            }
        });

    GlyphPaint {
        stroke,
        glow,
        shadow,
        fill_gradient,
    }
}

fn with_alpha(color: CanonicalColor, opacity: f64) -> CanonicalColor {
    if opacity >= 1.0 {
        return color;
    }
    let clamped = opacity.clamp(0.0, 1.0);
    CanonicalColor {
        a: ((color.a as f64 * clamped).round() as u8).clamp(0, 255),
        ..color
    }
}

/// Resolved per-word box/background state (F3 contract item 2).
#[derive(Debug, Clone)]
pub(crate) struct WordBoxState {
    pub background_color: Option<String>,
    pub background_opacity: f64,
    pub border_radius: f64,
    pub padding: f64,
    pub border: Option<crate::canonical::CanonicalBorder>,
    pub background_gradient: Option<CanonicalGradient>,
}

pub(crate) fn word_box_state_from_details(
    details: &HashMap<String, serde_json::Value>,
    index: usize,
) -> WordBoxState {
    let overrides = details
        .get("wordBoxes")
        .and_then(|v| v.as_object())
        .cloned()
        .or_else(|| {
            details
                .get("wordBackgrounds")
                .and_then(|v| v.as_object())
                .cloned()
        });
    let wo = overrides
        .as_ref()
        .and_then(|o| o.get(&index.to_string()))
        .and_then(|v| v.as_object());

    fn str_of<'a>(
        o: Option<&'a serde_json::Map<String, serde_json::Value>>,
        key: &str,
    ) -> Option<&'a str> {
        o.and_then(|o| o.get(key)).and_then(|v| v.as_str())
    }
    fn num_of(o: Option<&serde_json::Map<String, serde_json::Value>>, key: &str) -> Option<f64> {
        o.and_then(|o| o.get(key)).and_then(|v| v.as_f64())
    }
    let det_num = |key: &str| details.get(key).and_then(|v| v.as_f64());
    let det_str = |key: &str| details.get(key).and_then(|v| v.as_str());

    let box_enabled = details
        .get("boxBackgroundEnabled")
        .and_then(|v| v.as_bool())
        == Some(true);

    // Color chain + visibility gate: box-scoped only.
    let raw = str_of(wo, "color")
        .map(|s| s.to_string())
        .or_else(|| {
            if box_enabled {
                Some(det_str("boxColor").unwrap_or("transparent").to_string())
            } else {
                None
            }
        })
        .or_else(|| det_str("backgroundColor").map(|s| s.to_string()));
    let background_on = raw
        .as_deref()
        .map(|c| !c.is_empty() && c != "transparent" && (box_enabled || wo.is_some()))
        .unwrap_or(false);
    let background_color = if background_on { raw } else { None };

    let background_opacity = num_of(wo, "opacity")
        .or_else(|| det_num("boxOpacity"))
        .or_else(|| det_num("backgroundOpacity"))
        .unwrap_or(0.0);

    let border_radius = num_of(wo, "radius")
        .or_else(|| det_num("boxRadius"))
        .or_else(|| det_num("borderRadius"))
        .unwrap_or(0.0);

    // TXT-016 (D4): canonical word scalar. With a per-word entry it is
    // quantity C resolved from that entry only (padding ?? boxPaddingX
    // ?? 8) — clip container padding never leaks into a word pill.
    // Without an entry it is the derived clip scalar (resolved A padX:
    // box ?? container ?? padding ?? 16), matching IR/canonical typography.
    let padding = if wo.is_some() {
        num_of(wo, "padding")
            .or_else(|| num_of(wo, "boxPaddingX"))
            .or_else(|| num_of(wo, "box_padding_x"))
            .unwrap_or(8.0)
    } else {
        det_num("boxPaddingX")
            .or_else(|| det_num("box_padding_x"))
            .or_else(|| det_num("containerPaddingX"))
            .or_else(|| det_num("padding"))
            .unwrap_or(16.0)
    };

    let border_width = num_of(wo, "borderWidth")
        .or_else(|| det_num("boxBorderWidth"))
        .unwrap_or(0.0);
    let border = (border_width > 0.0).then(|| crate::canonical::CanonicalBorder {
        width: border_width,
        color: parse_color(
            str_of(wo, "borderColor")
                .or(det_str("boxBorderColor"))
                .unwrap_or("#ffffff"),
        ),
    });

    // Box gradient: explicit per-word entry wins, else clip-level
    // boxGradientType keys (mirror of TS lines 1087-1099).
    let background_gradient = wo
        .and_then(|o| o.get("boxGradientType").and_then(|v| v.as_str()))
        .map(|_| box_gradient_from_details(wo.map(|o| o.clone()).as_ref(), details))
        .or_else(|| {
            details
                .get("boxGradientType")
                .and_then(|v| v.as_str())
                .map(|_| box_gradient_from_details(None, details))
        });

    WordBoxState {
        background_color,
        background_opacity,
        border_radius,
        padding,
        border,
        background_gradient,
    }
}

fn box_gradient_from_details(
    _wo: Option<&serde_json::Map<String, serde_json::Value>>,
    details: &HashMap<String, serde_json::Value>,
) -> CanonicalGradient {
    let det_num = |key: &str| details.get(key).and_then(|v| v.as_f64());
    let det_str = |key: &str| details.get(key).and_then(|v| v.as_str());
    CanonicalGradient {
        angle: det_num("boxGradientAngle").unwrap_or(90.0),
        stops: vec![
            CanonicalGradientStop {
                position: 0.0,
                color: parse_color(det_str("boxGradientColorA").unwrap_or("#000000")),
            },
            CanonicalGradientStop {
                position: 1.0,
                color: parse_color(det_str("boxGradientColorB").unwrap_or("#000000")),
            },
        ],
    }
}

fn text_align_static(s: &str) -> &'static str {
    match s {
        "left" => "left",
        "right" => "right",
        "justify" => "justify",
        _ => "center",
    }
}

// ─── Canonical emission ────────────────────────────────────────────────────

/// Emit fully-populated canonical words for a caption clip from its resolved
/// layout. The animation metadata mirrors the TS `resolvedWordToCanonical`
/// exactly: kind/phase/progress from the frame-based evaluator, delay from
/// `perWordStaggerMs × index`, duration from `details.animationDuration`.
pub fn resolve_canonical_words(
    clip: &Clip,
    style: &TypographyStyle,
    words: &[WordLayout],
    time_ms: f64,
    fps: f64,
) -> Vec<CanonicalWord> {
    let details = &clip.details;
    let animation_key = details
        .get("animation")
        .and_then(|v| v.as_str())
        .unwrap_or("none")
        .to_string();
    let animation_duration_ms = details
        .get("animationDuration")
        .and_then(|v| v.as_f64())
        .unwrap_or(200.0);
    let animation_duration_sec = animation_duration_ms / 1000.0;
    let per_word_stagger_ms = details
        .get("perWordStaggerMs")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);

    let frame = (time_ms / 1000.0 * fps).round();

    words
        .iter()
        .map(|word| {
            let anim = evaluate_word_animation_at_frame(
                word.start_ms,
                word.end_ms,
                word.index,
                frame,
                fps,
                &animation_key,
                per_word_stagger_ms,
                animation_duration_sec,
            );
            let kind = word_animation::animation_kind_for(&animation_key);
            let animation = if kind == "none" {
                None
            } else {
                Some(CanonicalAnimationMeta {
                    kind,
                    name: if animation_key == "none" {
                        None
                    } else {
                        Some(animation_key.clone())
                    },
                    phase: if anim.is_active { "in" } else { "loop" },
                    progress: anim.progress,
                    easing: "ease-out",
                    delay_ms: per_word_stagger_ms * word.index as f64,
                    duration_ms: animation_duration_ms,
                    order: word.position_in_line,
                })
            };

            let paint = glyph_paint_from_details(details);
            let box_state = word_box_state_from_details(details, word.index as usize);

            let input = CanonicalWordInput {
                index: word.index,
                text: word.text.clone(),
                start_ms: word.start_ms,
                end_ms: word.end_ms,
                x: word.x,
                y: word.y,
                width: word.width,
                height: word.height,
                line_index: word.line_index,
                position_in_line: word.position_in_line,
                line_word_count: word.line_word_count,
                font_family: word.font_family.clone(),
                font_size: word.font_size,
                font_weight: word.font_weight,
                font_style: font_style_static(&word.font_style),
                // Effective letter-spacing (retroPixel forces 2px when the
                // clip spacing is unset) — mirrors TS resolvedLetterSpacing.
                letter_spacing: {
                    let raw = if style.letter_spacing.is_finite() {
                        style.letter_spacing
                    } else {
                        0.0
                    };
                    let mode = details
                        .get("wordBehavior")
                        .and_then(|v| v.as_object())
                        .and_then(|o| o.get("mode"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("plain");
                    if raw == 0.0 && mode == "retroPixel" {
                        2.0
                    } else {
                        raw
                    }
                },
                line_height: word.height,
                word_spacing: if style.word_spacing.is_finite() {
                    style.word_spacing
                } else {
                    0.0
                },
                text_align: text_align_static(&word.text_align),
                underline: style.text_decoration.contains("underline"),
                strikethrough: style.text_decoration.contains("line-through"),
                fill_color: parse_color(&word.color),
                fill_gradient: paint.fill_gradient,
                stroke: paint.stroke,
                shadow: paint.shadow,
                glow: paint.glow,
                background_color: box_state.background_color,
                background_opacity: box_state.background_opacity,
                border_radius: box_state.border_radius,
                padding: box_state.padding,
                border: box_state.border,
                opacity: word.opacity,
                rotation_deg: 0.0,
                scale: anim.scale,
                offset_x: anim.translate_x,
                offset_y: anim.translate_y,
                skew_x_deg: 0.0,
                skew_y_deg: 0.0,
                anchor_x: 0.5,
                anchor_y: 0.5,
                blur: anim.blur,
                is_active: word.is_active,
                is_appeared: word.is_appeared,
                is_keyword: word.is_keyword || word.is_power,
                is_power: word.is_power,
                highlight: None,
                reveal: None,
                blend_mode: "normal",
                clip_opacity: 1.0,
                clip_transform: crate::canonical::CanonicalTransform2D {
                    x: 0.0,
                    y: 0.0,
                    scale_x: 1.0,
                    scale_y: 1.0,
                    rotate: 0.0,
                    anchor_x: 0.5,
                    anchor_y: 0.5,
                    flip_x: false,
                    flip_y: false,
                },
                animation,
                anim_output: CanonicalAnimOutput {
                    opacity: anim.opacity,
                    offset_x: anim.translate_x,
                    offset_y: anim.translate_y,
                    scale: anim.scale,
                    rotation_deg: 0.0,
                    blur: anim.blur,
                },
                background_gradient: box_state.background_gradient,
            };

            CanonicalWord::from_input(input)
        })
        .collect()
}

// ─── Tests ──────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::HeuristicTextMeasurer;
    use ner_snapshot::Clip;

    use std::collections::HashMap;

    fn clip_with_details(details: serde_json::Value) -> Clip {
        let mut map = HashMap::new();
        if let serde_json::Value::Object(obj) = details {
            map.extend(obj.into_iter());
        }
        let clip = Clip {
            id: "c1".to_string(),
            name: "c1".to_string(),
            clip_type: ner_snapshot::ClipType::Caption,
            track_id: String::new(),
            display: ner_protocol::snapshot::TimeRange {
                from: 0.0,
                to: 4000.0,
            },
            trim: ner_protocol::snapshot::TimeRange {
                from: 0.0,
                to: 4000.0,
            },
            transform: ner_protocol::snapshot::Transform::default(),
            details: map,
            effects: Vec::new(),
            keyframe_ids: Vec::new(),
            source_fps: None,
            source_duration: None,
            is_merged: false,
            merged_clip_data: Vec::new(),
            colormatte_color: None,
        };
        clip
    }

    fn style_for(details: &serde_json::Value) -> TypographyStyle {
        let clip = clip_with_details(details.clone());
        crate::typography_eval::parse_typography_style(&clip, 1920.0)
    }

    #[test]
    fn parse_color_matches_ts() {
        assert_eq!(
            parse_color("#fff"),
            CanonicalColor {
                r: 255,
                g: 255,
                b: 255,
                a: 255
            }
        );
        assert_eq!(
            parse_color("#ff0000"),
            CanonicalColor {
                r: 255,
                g: 0,
                b: 0,
                a: 255
            }
        );
        assert_eq!(
            parse_color("#ff000080"),
            CanonicalColor {
                r: 255,
                g: 0,
                b: 0,
                a: 128
            }
        );
        assert_eq!(
            parse_color("rgba(10, 20, 30, 0.5)"),
            CanonicalColor {
                r: 10,
                g: 20,
                b: 30,
                a: 128
            }
        );
        assert_eq!(
            parse_color("rgb(1.5, 2.5, 3.5)"),
            CanonicalColor {
                r: 2,
                g: 3,
                b: 4,
                a: 255
            }
        );
        // Unknown → white (frozen resolved default).
        assert_eq!(parse_color("transparent"), WHITE);
        assert_eq!(parse_color("banana"), WHITE);
        assert_eq!(parse_color(""), WHITE);
    }

    #[test]
    fn caption_group_box_for_resolves_container_box() {
        // Enabled container box with a solid color resolves to a WordBox.
        let clip = clip_with_details(serde_json::json!({
            "boxBackgroundEnabled": true,
            "boxColor": "#3366ff",
            "boxOpacity": 0.9,
            "boxRadius": 12.0,
            "boxPaddingX": 20.0,
            "boxPaddingY": 10.0,
        }));
        let box_ = caption_group_box_for(&clip).expect("container box should resolve");
        assert!(box_.enabled);
        assert_eq!(box_.color, [0x33, 0x66, 0xff, 0xff]);
        assert!((box_.opacity - 0.9).abs() < 1e-6);
        assert_eq!(box_.radius_tl, 12.0);
        assert_eq!(box_.padding_x, 20.0);
        assert_eq!(box_.padding_y, 10.0);

        // Disabled box → no group box.
        let disabled = clip_with_details(serde_json::json!({
            "boxBackgroundEnabled": false,
            "boxColor": "#3366ff",
        }));
        assert!(caption_group_box_for(&disabled).is_none());

        // Transparent color → no group box.
        let transparent = clip_with_details(serde_json::json!({
            "boxBackgroundEnabled": true,
            "boxColor": "transparent",
        }));
        assert!(caption_group_box_for(&transparent).is_none());
    }

    #[test]
    fn txt016_canonical_word_padding_isolates_per_word_entry() {
        // Quantity C: a per-word entry without padding resolves scalar 8
        // (C X-default) — clip boxPaddingX must not leak into the word.
        let clip = clip_with_details(serde_json::json!({
            "boxBackgroundEnabled": true,
            "boxColor": "#112233",
            "boxPaddingX": 16.0,
            "wordBackgrounds": {"0": {"boxBackgroundEnabled": true}}
        }));
        let state = word_box_state_from_details(&clip.details, 0);
        assert_eq!(state.padding, 8.0);

        // Explicit per-word X wins.
        let clip = clip_with_details(serde_json::json!({
            "boxBackgroundEnabled": true,
            "boxColor": "#112233",
            "boxPaddingX": 16.0,
            "wordBackgrounds": {"0": {"boxBackgroundEnabled": true, "boxPaddingX": 3.0}}
        }));
        let state = word_box_state_from_details(&clip.details, 0);
        assert_eq!(state.padding, 3.0);

        // No per-word entry: derived clip scalar (resolved A padX).
        let clip = clip_with_details(serde_json::json!({
            "boxBackgroundEnabled": true,
            "boxColor": "#112233",
            "boxPaddingX": 16.0
        }));
        let state = word_box_state_from_details(&clip.details, 0);
        assert_eq!(state.padding, 16.0);
    }

    #[test]
    fn resolve_text_group_box_unifies_plain_text_run() {
        // (WS-2) Plain text with a clip-level box resolves onto the unified
        // group-box path (one continuous box around the run), just like the
        // caption boxed modes — Preview draws a single "text run background".
        let clip = clip_with_details(serde_json::json!({
            "boxBackgroundEnabled": true,
            "boxColor": "#ff0000",
            "boxOpacity": 1.0,
            "boxRadius": 16.0,
            "boxPaddingX": 24.0,
            "boxPaddingY": 12.0,
            "wordBehavior": { "mode": "plain" },
        }));
        let box_ = resolve_text_group_box(&clip, (None, 0.0), /* has_per_word_bg */ false)
            .expect("plain-text run box should resolve");
        assert!(box_.enabled);
        assert_eq!(box_.color, [0xff, 0x00, 0x00, 0xff]);
        assert_eq!(box_.radius_tl, 16.0);
        assert_eq!(box_.padding_x, 24.0);

        // When a word carries its own background override we keep the per-word
        // path (no unified group box) — e.g. caption word-highlight.
        let per_word = clip_with_details(serde_json::json!({
            "boxBackgroundEnabled": true,
            "boxColor": "#ff0000",
            "wordBoxes": { "0": { "boxBackgroundEnabled": true, "boxColor": "#00ff00" } },
        }));
        assert!(
            resolve_text_group_box(&per_word, (None, 0.0), true).is_none(),
            "per-word background override must suppress the unified group box"
        );

        // No clip-level box configured → no group box (per-word path instead).
        let no_box = clip_with_details(serde_json::json!({ "wordBehavior": { "mode": "plain" } }));
        assert!(resolve_text_group_box(&no_box, (None, 0.0), false).is_none());
    }

    #[test]
    fn resolve_word_color_keyword_highlight() {
        let wb = WordBehavior {
            mode: "keywordHighlight".to_string(),
            ..Default::default()
        };
        let defaults = WordBehaviorDefaults {
            color: "#ffffff".to_string(),
            active_color: "#ffd700".to_string(),
            appeared_color: "#ffffff".to_string(),
            is_keyword_color: "#ff0000".to_string(),
        };
        assert_eq!(
            resolve_word_color(true, false, false, &wb, &defaults),
            "#ff0000"
        );
        // Non-keyword words keep the base color.
        assert_eq!(
            resolve_word_color(false, false, false, &wb, &defaults),
            "#ffffff"
        );
        // Transparent isKeywordColor falls back to activeColor.
        let transparent = WordBehaviorDefaults {
            is_keyword_color: "transparent".to_string(),
            ..defaults
        };
        assert_eq!(
            resolve_word_color(true, false, false, &wb, &transparent),
            "#ffd700"
        );
    }

    #[test]
    fn resolve_word_color_current_word() {
        let wb = WordBehavior {
            mode: "currentWord".to_string(),
            ..Default::default()
        };
        let defaults = WordBehaviorDefaults {
            color: "#000000".to_string(),
            active_color: "#ff0000".to_string(),
            appeared_color: "#888888".to_string(),
            is_keyword_color: "transparent".to_string(),
        };
        assert_eq!(
            resolve_word_color(false, true, true, &wb, &defaults),
            "#ff0000"
        );
        assert_eq!(
            resolve_word_color(false, false, true, &wb, &defaults),
            "#888888"
        );
        assert_eq!(
            resolve_word_color(false, false, false, &wb, &defaults),
            "#000000"
        );
    }

    #[test]
    fn resolve_word_color_bubble_and_plain() {
        let bubble = WordBehavior {
            mode: "bubbleHighlight".to_string(),
            ..Default::default()
        };
        let defaults = WordBehaviorDefaults {
            color: "#ffffff".to_string(),
            active_color: "#ffd700".to_string(),
            appeared_color: "#ffffff".to_string(),
            is_keyword_color: "transparent".to_string(),
        };
        assert_eq!(
            resolve_word_color(true, false, false, &bubble, &defaults),
            "#FFFFFF"
        );

        let plain = WordBehavior::default();
        assert_eq!(
            resolve_word_color(false, true, false, &plain, &defaults),
            "#ffd700"
        );
        assert_eq!(
            resolve_word_color(false, false, true, &plain, &defaults),
            "#ffffff"
        );
    }

    #[test]
    fn resolve_word_opacity_modes() {
        // plain → anim opacity.
        assert_eq!(resolve_word_opacity("plain", true, true, 0.5, None), 0.5);
        // glass → active 1, otherwise 0.7.
        assert_eq!(resolve_word_opacity("glass", true, true, 1.0, None), 1.0);
        assert_eq!(resolve_word_opacity("glass", false, true, 1.0, None), 0.7);
        // blurInactive: respect running entry animation.
        assert_eq!(
            resolve_word_opacity("blurInactive", false, false, 0.3, None),
            0.3
        );
        // blurInactive settled: future words dim.
        assert_eq!(
            resolve_word_opacity("blurInactive", false, false, 1.0, None),
            0.4
        );
        assert_eq!(
            resolve_word_opacity("blurInactive", false, false, 1.0, Some(0.6)),
            0.6
        );
        assert_eq!(
            resolve_word_opacity("blurInactive", false, true, 1.0, None),
            1.0
        );
    }

    #[test]
    fn canonical_words_emit_full_key_set_matching_inventory() {
        let details = serde_json::json!({
            "text": "Hello world",
            "animation": "fadeIn",
            "animationDuration": 200.0,
            "perWordStaggerMs": 0.0,
            "words": [
                {"word": "Hello", "start": 0.0, "end": 2000.0},
                {"word": "world", "start": 0.0, "end": 2000.0}
            ],
            "wordBehavior": {"mode": "plain"},
            "color": "#ffffff",
            "activeColor": "#ffd700"
        });
        let clip = clip_with_details(details.clone());
        let style = style_for(&details);
        let words = crate::typography_eval::layout_with_style(
            "",
            &style,
            1920.0,
            1080.0,
            &clip,
            &HeuristicTextMeasurer,
            0.0,
            30.0,
        );
        assert_eq!(words.len(), 2);

        let canonical = resolve_canonical_words(&clip, &style, &words, 0.0, 30.0);
        assert_eq!(canonical.len(), 2);

        let json = serde_json::to_value(&canonical[0]).expect("word serializes");
        let actual: std::collections::BTreeSet<String> =
            json.as_object().unwrap().keys().cloned().collect();

        // Gate: key-set identical to field-inventory.json wordFields.
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let inv_path = manifest_dir
            .join("../../../..")
            .join("specs")
            .join("canonical-text-schema")
            .join("field-inventory.json");
        let raw = std::fs::read_to_string(inv_path).expect("field-inventory.json");
        let inv: serde_json::Value = serde_json::from_str(&raw).expect("valid JSON");
        let expected: std::collections::BTreeSet<String> = inv["wordFields"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["name"].as_str().unwrap().to_string())
            .collect();

        assert_eq!(
            actual,
            expected,
            "canonical word key-set must match field-inventory.json (missing: {:?}, extra: {:?})",
            expected.difference(&actual).collect::<Vec<_>>(),
            actual.difference(&expected).collect::<Vec<_>>()
        );
    }

    #[test]
    fn canonical_word_animation_metadata_matches_ts() {
        let details = serde_json::json!({
            "text": "Hello",
            "animation": "fadeIn",
            "animationDuration": 200.0,
            "perWordStaggerMs": 50.0,
            "words": [
                {"word": "Hello", "start": 1000.0, "end": 2000.0}
            ]
        });
        let clip = clip_with_details(details.clone());
        let style = style_for(&details);
        let words = crate::typography_eval::layout_with_style(
            "",
            &style,
            1920.0,
            1080.0,
            &clip,
            &HeuristicTextMeasurer,
            1000.0,
            30.0,
        );
        let canonical = resolve_canonical_words(&clip, &style, &words, 1000.0, 30.0);
        let meta = canonical[0].animation.as_ref().expect("animation present");
        assert_eq!(meta.kind, "fade-in");
        assert_eq!(meta.name.as_deref(), Some("fadeIn"));
        assert_eq!(meta.phase, "in");
        assert_eq!(meta.delay_ms, 0.0);
        assert_eq!(meta.duration_ms, 200.0);
        assert!(meta.progress >= 0.0 && meta.progress < 1.0);
        assert!(
            canonical[0].anim_output.opacity < 1.0,
            "mid-entry opacity is partial"
        );
        assert!(canonical[0].opacity < 1.0);
    }

    #[test]
    fn canonical_none_animation_emits_no_meta() {
        let details = serde_json::json!({
            "text": "Hello",
            "words": [
                {"word": "Hello", "start": 0.0, "end": 2000.0}
            ]
        });
        let clip = clip_with_details(details.clone());
        let style = style_for(&details);
        let words = crate::typography_eval::layout_with_style(
            "",
            &style,
            1920.0,
            1080.0,
            &clip,
            &HeuristicTextMeasurer,
            500.0,
            30.0,
        );
        let canonical = resolve_canonical_words(&clip, &style, &words, 500.0, 30.0);
        assert!(canonical[0].animation.is_none());
        assert_eq!(canonical[0].opacity, 1.0);
        assert_eq!(canonical[0].anim_output.opacity, 1.0);
        assert_eq!(canonical[0].anim_output.blur, 0.0);
    }
}
