//! The authored `appearance.wallpaper` string, classified into something the
//! native raster can actually paint.
//!
//! The preview hands the field straight to CSS as the `background` of the
//! wallpaper div (`player/items/screen-recording-layer.tsx`) and only paints it
//! when `resolveWallpaperBackground` (`recordly/frame.ts`) returns non-null, so
//! the accept / reject *order* below is that function's, verbatim: a gradient,
//! then `url()`, then a bare `http(s)` origin (which the preview wraps as a
//! `url()`), then `#hex`, then a colour function. Anything else — including the
//! shipped default `"color:#0B0B0F"`, which matches none of those forms — paints
//! nothing in the DOM and therefore must paint nothing here.
//!
//! What CSS can paint and a CPU raster cannot:
//!
//! * `url()` / bare-http wallpaper — an image needs a decode path, and nothing
//!   in the renderer resolves an arbitrary wallpaper string to a project asset,
//!   so it reports [`Backdrop::Unsupported`] and paints nothing.
//! * `radial-gradient()` / `conic-gradient()` — no sampler for those; likewise
//!   [`Backdrop::Unsupported`], reported rather than guessed.
//! * `linear-gradient()` — supported: [`Backdrop::Linear`] carries the
//!   direction and positioned stops, and `super::frame_paint` samples it with
//!   the CSS gradient-line geometry.
//!
//! Channels stay 0..255 floats so the paint path can hand them to the same
//! blend the rest of the renderer uses; alpha is 0..1.

/// A CSS colour reduced to sRGB channels and one alpha.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stop {
    pub rgb: [f64; 3],
    /// 0..1 alpha.
    pub a: f64,
}

impl Stop {
    fn opaque(rgb: [f64; 3]) -> Self {
        Self { rgb, a: 1.0 }
    }
}

/// One positioned gradient stop (`position` already resolved, 0..1 along the
/// gradient line).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GradientStop {
    pub color: Stop,
    pub position: f64,
}

/// The gradient's direction. CSS measures angles clockwise from "up"; a corner
/// keyword (`to top right`) instead points at a corner of the *box*, so it can
/// only become an angle once the box is known — hence the variant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum GradientDirection {
    /// An explicit `<angle>` (deg / turn / rad).
    Angle(f64),
    /// `to <side>`: the same as an angle, already converted.
    Side(f64),
    /// `to <corner>`: resolved against the box at paint time.
    Corner { up: bool, right: bool },
}

impl GradientDirection {
    /// The angle in degrees for a box of `width × height`. Only the corner
    /// keywords need the box: CSS points the gradient line at that corner from
    /// the centre, which for a non-square box is not a 45° diagonal.
    pub(crate) fn angle_deg(self, width: f64, height: f64) -> f64 {
        match self {
            Self::Angle(deg) | Self::Side(deg) => deg,
            Self::Corner { up, right } => {
                if !(width.is_finite() && height.is_finite()) || width <= 0.0 || height <= 0.0 {
                    return if up {
                        if right {
                            45.0
                        } else {
                            315.0
                        }
                    } else if right {
                        135.0
                    } else {
                        225.0
                    };
                }
                let dx = if right { width } else { -width };
                let dy = if up { -height } else { height };
                // Clockwise from up, in a y-down space: `atan2(x, -y)`.
                dx.atan2(-dy).to_degrees().rem_euclid(360.0)
            }
        }
    }
}

/// A CSS `linear-gradient()` reduced to what a raster sampler needs.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LinearGradient {
    pub direction: GradientDirection,
    pub stops: Vec<GradientStop>,
}

/// The paintable form of one wallpaper value.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Backdrop {
    /// A flat colour.
    Solid(Stop),
    /// A linear gradient.
    Linear(LinearGradient),
    /// A CSS value the native raster cannot sample; paints nothing.
    Unsupported(&'static str),
}

fn is_ascii_hex(c: u8) -> bool {
    c.is_ascii_digit() || (c as char).to_ascii_lowercase().is_ascii_hexdigit()
}

/// `resolveWallpaperBackground` plus the paintability split, with
/// `removeBackground` folded in: the preview skips the whole wallpaper element
/// in that case, so nothing may be painted for it either.
pub(crate) fn resolve(raw: &str, remove_background: bool) -> Option<Backdrop> {
    if remove_background {
        return None;
    }
    let value = raw.trim();
    if value.is_empty() {
        return None;
    }
    let lower = value.to_ascii_lowercase();
    if lower.starts_with("linear-gradient(") {
        return match parse_gradient(value) {
            Some(gradient) => Some(Backdrop::Linear(gradient)),
            None => Some(Backdrop::Unsupported("unparseable linear-gradient")),
        };
    }
    if lower.starts_with("radial-gradient(") {
        return Some(Backdrop::Unsupported("radial-gradient has no sampler"));
    }
    if lower.starts_with("conic-gradient(") {
        return Some(Backdrop::Unsupported("conic-gradient has no sampler"));
    }
    if lower.starts_with("url(") || lower.starts_with("http://") || lower.starts_with("https://")
    {
        return Some(Backdrop::Unsupported("image wallpaper needs a decode path"));
    }
    if value.starts_with('#') {
        let bytes = value.as_bytes();
        let hex_part = &bytes[1..];
        let bare = matches!(hex_part.len(), 3 | 4 | 6 | 8) && hex_part.iter().all(|c| is_ascii_hex(*c));
        return if bare {
            parse_hex(value).map(Backdrop::Solid)
        } else {
            None
        };
    }
    if lower.starts_with("rgb(")
        || lower.starts_with("rgba(")
        || lower.starts_with("hsl(")
        || lower.starts_with("hsla(")
    {
        return parse_function_color(value).map(Backdrop::Solid);
    }
    None
}

/// A single CSS colour token: hex, a colour function, or one of the handful of
/// names a wallpaper field realistically carries. An unlisted name paints
/// nothing rather than a guessed colour, in both engines.
pub(crate) fn css_color(raw: &str) -> Option<Stop> {
    let value = raw.trim();
    if value.is_empty() {
        return None;
    }
    if value.starts_with('#') {
        return parse_hex(value);
    }
    let lower = value.to_ascii_lowercase();
    if lower.starts_with("rgb(")
        || lower.starts_with("rgba(")
        || lower.starts_with("hsl(")
        || lower.starts_with("hsla(")
    {
        return parse_function_color(value);
    }
    NAMED_COLORS
        .iter()
        .find(|(name, _)| *name == lower.as_str())
        .map(|(_, stop)| *stop)
}

/// The CSS names this port accepts. `black` / `white` / `transparent` cover the
/// documented presets; anything else reports unsupported rather than guessed.
const NAMED_COLORS: &[(&str, Stop)] = &[
    ("black", Stop::opaque([0.0, 0.0, 0.0])),
    ("white", Stop::opaque([255.0, 255.0, 255.0])),
    (
        "transparent",
        Stop {
            rgb: [0.0, 0.0, 0.0],
            a: 0.0,
        },
    ),
];

/// `#RGB`, `#RGBA`, `#RRGGBB`, `#RRGGBBAA` (case-insensitive).
fn parse_hex(value: &str) -> Option<Stop> {
    let digits = value.strip_prefix('#')?;
    let chars: Vec<char> = digits.chars().collect();
    if chars.iter().any(|c| !is_ascii_hex(*c as u8)) {
        return None;
    }
    let pair = |i: usize| -> Option<f64> {
        Some(f64::from(chars[i].to_digit(16)? * 16 + chars[i + 1].to_digit(16)?))
    };
    let single = |i: usize| -> Option<f64> { Some(f64::from(chars[i].to_digit(16)? * 0x11)) };
    let (r, g, b, a) = match chars.len() {
        3 => (single(0)?, single(1)?, single(2)?, 1.0),
        4 => (
            single(0)?,
            single(1)?,
            single(2)?,
            (single(3)? / 255.0).clamp(0.0, 1.0),
        ),
        6 => (pair(0)?, pair(2)?, pair(4)?, 1.0),
        8 => (
            pair(0)?,
            pair(2)?,
            pair(4)?,
            (pair(6)? / 255.0).clamp(0.0, 1.0),
        ),
        _ => return None,
    };
    Some(Stop {
        rgb: [r, g, b],
        a,
    })
}

/// One component: a number or a percentage (`scale` is the 100% value).
fn parse_number(token: &str, scale: f64) -> Option<f64> {
    let token = token.trim();
    if token.is_empty() {
        return None;
    }
    if let Some(percent) = token.strip_suffix('%') {
        let value: f64 = percent.trim().parse().ok()?;
        return Some(value / 100.0 * scale);
    }
    let value: f64 = token.parse().ok()?;
    if value.is_finite() {
        Some(value)
    } else {
        None
    }
}

/// The components of `rgb()` / `hsl()` — channels 0..255 for rgb, degrees and
/// percentages for hsl.
fn parse_function_color(raw: &str) -> Option<Stop> {
    let lower = raw.to_ascii_lowercase();
    let is_hsl = lower.starts_with("hsl");
    let inner = strip_function(&lower)?;
    let args = split_arguments(inner);
    if args.len() < 3 {
        return None;
    }
    let alpha = match args.get(3) {
        Some(token) => parse_number(token, 1.0)?.clamp(0.0, 1.0),
        None => 1.0,
    };
    let first = parse_number(args[0], 1.0)?;
    let second = parse_number(args[1], 100.0)?;
    let third = parse_number(args[2], if is_hsl { 100.0 } else { 255.0 })?;
    if is_hsl {
        let (r, g, b) = hsl_to_rgb(first, second, third);
        return Some(Stop {
            rgb: [r, g, b],
            a: alpha,
        });
    }
    Some(Stop {
        rgb: [
            first.clamp(0.0, 255.0),
            second.clamp(0.0, 255.0),
            third.clamp(0.0, 255.0),
        ],
        a: alpha,
    })
}

/// `name(a, b, c)` → the argument list, tolerating a missing closing paren.
fn strip_function(lower: &str) -> Option<&str> {
    let open = lower.find('(')?;
    let rest = &lower[open + 1..];
    let end = rest.rfind(')')?;
    Some(&rest[..end])
}

/// Split a function's arguments: on commas when present, otherwise on
/// whitespace (the modern CSS syntax, which separates the alpha with `/`).
fn split_arguments(inner: &str) -> Vec<&str> {
    if inner.contains(',') {
        return inner
            .split(',')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect();
    }
    let mut tokens: Vec<&str> = Vec::new();
    for token in inner.split_whitespace() {
        if token == "/" {
            continue;
        }
        match token.split_once('/') {
            Some((before, after)) => {
                if !before.is_empty() {
                    tokens.push(before);
                }
                if !after.is_empty() {
                    tokens.push(after);
                }
            }
            None => tokens.push(token),
        }
    }
    tokens
}

/// CSS `hsl()` → sRGB 0..255 (`h` in degrees, `s` / `l` already percentages).
fn hsl_to_rgb(h: f64, s: f64, l: f64) -> [f64; 3] {
    let sn = (s / 100.0).clamp(0.0, 1.0);
    let ln = (l / 100.0).clamp(0.0, 1.0);
    let c = (1.0 - (2.0 * ln - 1.0).abs()) * sn;
    let hp = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (hp.rem_euclid(2.0) - 1.0).abs());
    let (r1, g1, b1) = match hp as i64 {
        0..1 => (c, x, 0.0),
        1..2 => (x, c, 0.0),
        2..3 => (0.0, c, x),
        3..4 => (0.0, x, c),
        4..5 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = ln - c / 2.0;
    [
        ((r1 + m) * 255.0).clamp(0.0, 255.0),
        ((g1 + m) * 255.0).clamp(0.0, 255.0),
        ((b1 + m) * 255.0).clamp(0.0, 255.0),
    ]
}

/// `linear-gradient([<direction>,] <stop>, …)` — two stops minimum, like CSS.
fn parse_gradient(value: &str) -> Option<LinearGradient> {
    let inner = strip_function(value)?;
    let mut parts = split_top_level(inner);
    if parts.len() < 2 {
        return None;
    }
    let direction = match parse_direction(parts[0]) {
        Some(parsed) => {
            parts.remove(0);
            parsed
        }
        None => GradientDirection::Angle(180.0),
    };
    if parts.len() < 2 {
        return None;
    }
    let stops = parse_stops(&parts)?;
    Some(LinearGradient { direction, stops })
}

/// The leading direction clause: an angle or a `to <side / corner>`.
fn parse_direction(token: &str) -> Option<GradientDirection> {
    let token = token.trim().to_ascii_lowercase();
    for (suffix, factor) in [("deg", 1.0), ("turn", 360.0), ("rad", 180.0 / std::f64::consts::PI)]
    {
        if let Some(rest) = token.strip_suffix(suffix) {
            let value: f64 = rest.trim().parse().ok()?;
            return if value.is_finite() {
                Some(GradientDirection::Angle(value * factor))
            } else {
                None
            };
        }
    }
    let rest = token.strip_prefix("to ")?;
    let names: Vec<&str> = rest.split_whitespace().collect();
    let angle = match names.as_slice() {
        ["top"] => GradientDirection::Side(0.0),
        ["bottom"] => GradientDirection::Side(180.0),
        ["right"] => GradientDirection::Side(90.0),
        ["left"] => GradientDirection::Side(270.0),
        ["top", "right"] | ["right", "top"] => GradientDirection::Corner {
            up: true,
            right: true,
        },
        ["top", "left"] | ["left", "top"] => GradientDirection::Corner {
            up: true,
            right: false,
        },
        ["bottom", "right"] | ["right", "bottom"] => GradientDirection::Corner {
            up: false,
            right: true,
        },
        ["bottom", "left"] | ["left", "bottom"] => GradientDirection::Corner {
            up: false,
            right: false,
        },
        _ => return None,
    };
    Some(angle)
}

/// Comma-separated items at depth zero, so a nested `rgb()` stays one item.
fn split_top_level(inner: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut current = String::new();
    for ch in inner.chars() {
        match ch {
            '(' => {
                depth += 1;
                current.push(ch);
            }
            ')' => {
                depth -= 1;
                current.push(ch);
            }
            ',' if depth <= 0 => out.push(std::mem::take(&mut current)),
            _ => current.push(ch),
        }
    }
    if !current.trim().is_empty() {
        out.push(current);
    }
    out
}

fn parse_stops(parts: &[String]) -> Option<Vec<GradientStop>> {
    let mut raw: Vec<(Stop, Option<f64>)> = Vec::with_capacity(parts.len());
    for part in parts {
        raw.push(parse_stop(part)?);
    }
    let count = raw.len();
    Some(
        raw.into_iter()
            .enumerate()
            .map(|(index, (color, position))| GradientStop {
                color,
                position: position.unwrap_or_else(|| match index {
                    // CSS: unpositioned stops distribute evenly between the
                    // anchored ones; the endpoints are 0% and 100%.
                    0 => 0.0,
                    _ if index + 1 == count => 1.0,
                    _ => f64::from(index) / f64::from(count - 1),
                }),
            })
            .collect(),
    )
}

/// `<color> [<percentage>]`, the whole token first so `rgb(0, 0, 0)` keeps its
/// own commas.
fn parse_stop(part: &str) -> Option<(Stop, Option<f64>)> {
    let part = part.trim();
    if let Some(color) = css_color(part) {
        return Some((color, None));
    }
    let split_at = part
        .char_indices()
        .rev()
        .find(|(_, c)| c.is_ascii_whitespace())?
        .0;
    let (head, tail) = part.split_at(split_at);
    let position = parse_number(tail, 1.0)? / 100.0;
    Some((css_color(head)?, Some(position.clamp(0.0, 1.0))))
}
