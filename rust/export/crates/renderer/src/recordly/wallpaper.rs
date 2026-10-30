//! Wallpaper resolution: the CSS `background` value of the recording's backdrop
//! layer, parsed into something a CPU raster can paint.
//!
//! The preview hands the string straight to CSS (`screen-recording-layer.tsx`
//! sets `background: wallpaper`), so the *classification* here is the contract:
//! `resolveWallpaperBackground` in `recordly/frame.ts` decides which authored
//! values paint and which paint nothing, and that decision is mirrored
//! field-for-field — including the fact that the shipped default
//! `"color:#0B0B0F"` matches none of the accepted forms, so a recording with the
//! default appearance draws no backdrop in either renderer.
//!
//! What this raster can paint without a second authority:
//! * `#rgb` / `#rgba` / `#rrggbb` / `#rrggbbaa`, `rgb()` / `rgba()`,
//!   `hsl()` / `hsla()` — a solid fill;
//! * `linear-gradient(…)` with a `deg`/`grad`/`rad`/`turn` angle or a
//!   `to <side|corner>` direction and plain colour stops (optionally `%`
//!   positioned) — an interpolated fill.
//!
//! What it deliberately does **not** paint: `radial-gradient`, `conic-gradient`,
//! `url(…)` and bare `http(s)://` image wallpapers. They are recognised (so the
//! classification cannot drift from the preview) but there is no image decode
//! path reachable from the timeline compositor for a wallpaper asset, and
//! inventing one would be a second media authority. They therefore paint
//! nothing, which is what an unparseable value does here too.

/// One gradient colour stop; `at` is a fraction of the gradient line (0..1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stop {
    pub at: f64,
    pub color: [u8; 4],
}

/// A parsed `linear-gradient(…)`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LinearGradient {
    /// CSS angle: 0 points up, clockwise, in a y-down coordinate space.
    pub angle_deg: f64,
    pub stops: Vec<Stop>,
}

/// A backdrop the renderer knows how to paint.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Wallpaper {
    Solid([u8; 4]),
    Linear(LinearGradient),
    /// A CSS form the preview would accept that needs a decode or a gradient
    /// model this compositor does not have. Paints nothing.
    Unsupported(&'static str),
}

/// `resolveWallpaperBackground` plus the `removeBackground` gate: `None` means
/// the preview mounts no backdrop element at all.
pub(crate) fn resolve_wallpaper(raw: &str, remove_background: bool) -> Option<Wallpaper> {
    if remove_background {
        return None;
    }
    let value = raw.trim();
    if value.is_empty() {
        return None;
    }
    let lowered = value.to_ascii_lowercase();
    if let Some(inner) = strip_function(&lowered, "linear-gradient") {
        return Some(parse_gradient(inner).unwrap_or(Wallpaper::Unsupported("linear-gradient")));
    }
    for (name, reason) in [
        ("radial-gradient", "radial-gradient"),
        ("conic-gradient", "conic-gradient"),
        ("url", "url"),
    ] {
        if strip_function(&lowered, name).is_some() {
            return Some(Wallpaper::Unsupported(reason));
        }
    }
    if lowered.starts_with("http://") || lowered.starts_with("https://") {
        return Some(Wallpaper::Unsupported("image url"));
    }
    if lowered.starts_with('#') {
        // `^#[0-9a-f]{3,8}$` — the accepted shape; 3/4/6/8 digits are the ones
        // CSS itself can read, the rest fall back to "no colour".
        let digits = &lowered[1..];
        if digits.len() >= 3 && digits.len() <= 8 && digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return parse_hex(&lowered).map(Wallpaper::Solid);
        }
        return None;
    }
    for name in ["rgba", "rgb", "hsla", "hsl"] {
        if let Some(inner) = strip_function(&lowered, name) {
            return parse_function_color(name, inner).map(Wallpaper::Solid);
        }
    }
    None
}

/// `name(…)` → the inner text of the *lowered* string it was found in.
fn strip_function<'a>(lowered: &'a str, name: &str) -> Option<&'a str> {
    let rest = lowered.strip_prefix(name)?.strip_prefix('(')?;
    let end = rest.rfind(')')?;
    Some(rest[..end].trim())
}

/// `linear-gradient([angle | to direction,] colour [position], …)`.
fn parse_gradient(inner: &str) -> Option<Wallpaper> {
    let args = split_arguments(inner);
    if args.len() < 2 {
        return None;
    }
    let mut angle_deg = 180.0; // CSS default: `to bottom`.
    let mut first_stop = 0usize;
    if let Some(parsed) = parse_direction(args[0].trim()) {
        angle_deg = parsed;
        first_stop = 1;
    }
    let raw: Vec<Option<(f64, [u8; 4])>> = args[first_stop..]
        .iter()
        .map(|arg| parse_stop(arg.trim()))
        .collect();
    if raw.iter().any(Option::is_none) {
        return None;
    }
    let stops_owned: Vec<(f64, [u8; 4])> = raw.into_iter().map(Option::unwrap).collect();
    if stops_owned.len() < 2 {
        return None;
    }
    let count = stops_owned.len() - 1;
    let stops = stops_owned
        .into_iter()
        .enumerate()
        .map(|(index, (at, color))| Stop {
            // `NaN` marks "no position authored"; CSS then distributes the
            // stops evenly, first at 0 and last at 1.
            at: if at.is_nan() {
                if count > 0 {
                    index as f64 / count as f64
                } else {
                    0.0
                }
            } else {
                at
            },
            color,
        })
        .collect();
    Some(Wallpaper::Linear(LinearGradient { angle_deg, stops }))
}

/// The optional leading argument: an angle or a `to …` direction.
fn parse_direction(text: &str) -> Option<f64> {
    if let Some(rest) = text.strip_prefix("to ") {
        let angle = match rest.trim() {
            "top" => 0.0,
            "right" => 90.0,
            "bottom" => 180.0,
            "left" => 270.0,
            "top right" | "right top" => 45.0,
            "bottom right" | "right bottom" => 135.0,
            "bottom left" | "left bottom" => 225.0,
            "top left" | "left top" => 315.0,
            _ => return None,
        };
        return Some(angle);
    }
    let split = text.find(|c: char| !c.is_ascii_digit() && c != '.')?;
    let value: f64 = text[..split].trim().parse().ok()?;
    if !value.is_finite() {
        return None;
    }
    match text[split..].trim() {
        "deg" => Some(value.rem_euclid(360.0)),
        "turn" => Some((value * 360.0).rem_euclid(360.0)),
        "grad" => Some((value * 0.9).rem_euclid(360.0)),
        "rad" => Some(value.to_degrees().rem_euclid(360.0)),
        _ => None,
    }
}

/// A colour with an optional trailing percentage position.
fn parse_stop(text: &str) -> Option<(f64, [u8; 4])> {
    if let Some(color) = css_color(text) {
        return Some((f64::NAN, color));
    }
    let (head, tail) = text.rsplit_once(|c: char| c.is_whitespace())?;
    let position: f64 = tail.trim_end_matches('%').trim().parse().ok()?;
    if !position.is_finite() {
        return None;
    }
    Some((position.clamp(0.0, 100.0) / 100.0, css_color(head)?))
}

/// Split on commas that are not nested inside parentheses.
fn split_arguments(inner: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    for (index, byte) in inner.bytes().enumerate() {
        match byte {
            b'(' => depth += 1,
            b')' => depth -= 1,
            b',' if depth <= 0 => {
                parts.push(inner[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    let tail = inner[start..].trim();
    if !tail.is_empty() {
        parts.push(tail);
    }
    parts
}

/// One CSS colour: `#rgb(a)` / `#rrggbb(aa)`, `rgb()`/`rgba()`, `hsl()`/`hsla()`.
pub(crate) fn css_color(text: &str) -> Option<[u8; 4]> {
    let text = text.trim();
    if text.starts_with('#') {
        return parse_hex(text);
    }
    let lowered = text.to_ascii_lowercase();
    for name in ["rgba", "rgb", "hsla", "hsl"] {
        if let Some(inner) = strip_function(&lowered, name) {
            return parse_function_color(name, inner);
        }
    }
    None
}

/// `rgb`/`rgba`/`hsl`/`hsla` with either the comma or the space syntax.
fn parse_function_color(name: &str, inner: &str) -> Option<[u8; 4]> {
    let flattened = inner.replace(',', " ").replace('/', " ");
    let fields: Vec<&str> = flattened.split_whitespace().collect();
    if name.starts_with("hsl") {
        parse_hsl(&fields)
    } else {
        parse_rgb(&fields)
    }
}

fn parse_rgb(fields: &[&str]) -> Option<[u8; 4]> {
    if fields.len() < 3 {
        return None;
    }
    let channel =
        |text: &str| parse_number(text).map(|value| value.round().clamp(0.0, 255.0) as u8);
    let alpha = if fields.len() > 3 {
        parse_number(fields[3]).unwrap_or(1.0).clamp(0.0, 1.0)
    } else {
        1.0
    };
    Some([
        channel(fields[0])?,
        channel(fields[1])?,
        channel(fields[2])?,
        (alpha * 255.0).round() as u8,
    ])
}

fn parse_hsl(fields: &[&str]) -> Option<[u8; 4]> {
    if fields.len() < 3 {
        return None;
    }
    let hue = parse_number(fields[0])?.rem_euclid(360.0);
    let saturation = (parse_number(fields[1])? / 100.0).clamp(0.0, 1.0);
    let lightness = (parse_number(fields[2])? / 100.0).clamp(0.0, 1.0);
    let alpha = if fields.len() > 3 {
        parse_number(fields[3]).unwrap_or(1.0).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let (r, g, b) = hsl_to_rgb(hue, saturation, lightness);
    Some([r, g, b, (alpha * 255.0).round() as u8])
}

fn parse_number(text: &str) -> Option<f64> {
    let trimmed = text.trim();
    let core = trimmed
        .strip_suffix('%')
        .or_else(|| trimmed.strip_suffix("deg"))
        .unwrap_or(trimmed);
    core.trim()
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
}

fn hsl_to_rgb(h: f64, s: f64, l: f64) -> (u8, u8, u8) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match h {
        v if v < 60.0 => (c, x, 0.0),
        v if v < 120.0 => (x, c, 0.0),
        v if v < 180.0 => (0.0, c, x),
        v if v < 240.0 => (0.0, x, c),
        v if v < 300.0 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (
        ((r + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

/// `#R[G[B[A]]]` — 3, 4, 6 and 8 digits expand the way CSS expands them.
fn parse_hex(text: &str) -> Option<[u8; 4]> {
    let digits = text.trim().strip_prefix('#')?;
    if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let pair = |a: char, b: char| u8::from_str_radix(&format!("{a}{b}"), 16).ok();
    let chars: Vec<char> = digits.chars().collect();
    let (r, g, b, a) = match chars.len() {
        3 => (
            pair(chars[0], chars[0])?,
            pair(chars[1], chars[1])?,
            pair(chars[2], chars[2])?,
            255,
        ),
        4 => (
            pair(chars[0], chars[0])?,
            pair(chars[1], chars[1])?,
            pair(chars[2], chars[2])?,
            pair(chars[3], chars[3])?,
        ),
        6 => (
            pair(chars[0], chars[1])?,
            pair(chars[2], chars[3])?,
            pair(chars[4], chars[5])?,
            255,
        ),
        8 => (
            pair(chars[0], chars[1])?,
            pair(chars[2], chars[3])?,
            pair(chars[4], chars[5])?,
            pair(chars[6], chars[7])?,
        ),
        _ => return None,
    };
    Some([r, g, b, a])
}
