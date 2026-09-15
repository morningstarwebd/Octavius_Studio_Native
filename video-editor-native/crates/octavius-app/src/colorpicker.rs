//! Color-picker utility ports — TS-EXACT behavior, `components/color-picker/utils/*`.
//!
//! TS sources (audited 2026-09-15):
//! - hexToRgba.ts: 6-digit hex parse; 3-digit expands by char duplication;
//!   opacity NaN→100; output `rgba(r, g, b, a/100)`.
//! - rgbaToHex.ts: array length 3–4; per-part (+e).toString(16), pad single
//!   digit with 0; any "NaN" → "".
//! - rgbaToArray.ts: falsy→None; "transparent"→[0,0,0,0]; "#…" shorter than 7
//!   expands to 8 chars; a>7 parses alpha/255; "rgb…" appends ",1" and grabs
//!   all numeric runs.
//! - isValidHex.ts: /^#([0-9a-f]{8}|{6}|{4}|{3})$/i
//! - getHexAlpha.ts: empty→{#ffffff,100}; invalid/gradient→default; valid→
//!   tinycolor toHexString + round(alpha*100).
//! - checkFormat.ts: rgb|hsl|hex (hex8 when alpha≠100), default "".
//! - validGradient.ts: bracket-enclosed gradient search; per-stop color →
//!   toRgbString; positions required else "Not correct position".
//! - helpers.ts: getAlphaValue, onlyDigits(0..3 non-digits stripped),
//!   onlyLatins (first 7 chars).
//! - constants.ts: DEFAULT_COLORS (12 solids + 12 gradients), RADIALS_POS (9).
//!
//! tinycolor2 coverage here is the input set these utils actually use:
//! hex3/4/6/8, rgb()/rgba(), hsl()/hsla(), the CSS named-color table, and
//! "transparent". Output string forms mirror tinycolor (lowercase hex,
//! `rgba(r, g, b, a)` with rounded alpha to 2, hsl `h, s%, l%`).

use serde::{Deserialize, Serialize};

/// Minimal tinycolor: parse → RGBA (r,g,b 0..255, a 0..1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: f64,
}

impl Color {
    /// tinycolor(value).isValid() / parse. Supports hex, rgb(a), hsl(a),
    /// named colors, transparent.
    pub fn parse(input: &str) -> Option<Color> {
        let s = input.trim().to_lowercase();
        if s == "transparent" {
            return Some(Color {
                r: 0,
                g: 0,
                b: 0,
                a: 0.0,
            });
        }
        if let Some(hex) = s.strip_prefix('#') {
            return parse_hex(hex);
        }
        if s.starts_with("rgb") || s.starts_with("hsl") {
            return parse_fn_color(&s);
        }
        named(&s).map(|(r, g, b)| Color { r, g, b, a: 1.0 })
    }

    pub fn is_valid(input: &str) -> bool {
        Self::parse(input).is_some()
    }

    pub fn to_hex(&self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    /// tinycolor toHex8: always 8 hex digits including alpha byte.
    pub fn to_hex8(&self) -> String {
        format!(
            "#{:02x}{:02x}{:02x}{:02x}",
            self.r,
            self.g,
            self.b,
            (self.a * 255.0).round() as u8
        )
    }

    /// tinycolor toRgbString: `rgb(r, g, b)` at a≥1 else `rgba(r, g, b, a)`.
    pub fn to_rgb_string(&self) -> String {
        if self.a >= 1.0 {
            format!("rgb({}, {}, {})", self.r, self.g, self.b)
        } else {
            format!(
                "rgba({}, {}, {}, {})",
                self.r,
                self.g,
                self.b,
                fmt_alpha(self.a)
            )
        }
    }

    /// tinycolor toHslString: `hsl(h, s%, l%)` / `hsla(h, s%, l%, a)`;
    /// h/s/l rounded to integers as tinycolor does for string output.
    pub fn to_hsl_string(&self) -> String {
        let (h, s, l) = rgb_to_hsl(self.r, self.g, self.b);
        let hs = format!("round100");
        let _ = hs;
        if self.a >= 1.0 {
            format!("hsl({}, {}%, {}%)", h.round(), s.round(), l.round())
        } else {
            format!(
                "hsla({}, {}%, {}%, {})",
                h.round(),
                s.round(),
                l.round(),
                fmt_alpha(self.a)
            )
        }
    }

    pub fn alpha_percent(&self) -> f64 {
        self.a * 100.0
    }
}

fn fmt_alpha(a: f64) -> String {
    // tinycolor getAlpha round(a*100)/100 → at most 2 decimals, no trailing zeros beyond %.
    let v = (a * 100.0).round() / 100.0;
    let mut s = format!("{:.2}", v);
    while s.ends_with('0') && !s.ends_with(".00") {
        s.pop();
    }
    if s.ends_with('.') {
        s.pop();
    }
    s
}

fn parse_hex(hex: &str) -> Option<Color> {
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let v = |s: &str| u8::from_str_radix(s, 16).ok();
    match hex.len() {
        3 => {
            let (r, g, b) = (v(&hex[0..1])?, v(&hex[1..2])?, v(&hex[2..3])?);
            Some(Color {
                r: r * 17,
                g: g * 17,
                b: b * 17,
                a: 1.0,
            })
        }
        4 => {
            let (r, g, b) = (v(&hex[0..1])?, v(&hex[1..2])?, v(&hex[2..3])?);
            let a = v(&hex[3..4])? * 17;
            Some(Color {
                r: r * 17,
                g: g * 17,
                b: b * 17,
                a: a as f64 / 255.0,
            })
        }
        6 => Some(Color {
            r: v(&hex[0..2])?,
            g: v(&hex[2..4])?,
            b: v(&hex[4..6])?,
            a: 1.0,
        }),
        8 => {
            let a = v(&hex[6..8])?;
            Some(Color {
                r: v(&hex[0..2])?,
                g: v(&hex[2..4])?,
                b: v(&hex[4..6])?,
                a: a as f64 / 255.0,
            })
        }
        _ => None,
    }
}

fn parse_fn_color(s: &str) -> Option<Color> {
    let nums = numeric_runs(s);
    if s.starts_with("hsl") {
        if nums.len() < 3 {
            return None;
        }
        let h = nums[0] % 360.0;
        let sat = nums[1] / 100.0;
        let lig = nums[2] / 100.0;
        let (r, g, b) = hsl_to_rgb(h, sat, lig);
        let a = nums.get(3).copied().unwrap_or(1.0);
        return Some(Color { r, g, b, a });
    }
    // rgb / rgba
    if nums.len() < 3 {
        return None;
    }
    let c = |x: f64| x.clamp(0.0, 255.0).round() as u8;
    let a = nums.get(3).copied().unwrap_or(1.0);
    Some(Color {
        r: c(nums[0]),
        g: c(nums[1]),
        b: c(nums[2]),
        a,
    })
}

/// Extract numeric runs like `color.match(/[\.\d]+/g)` (percent signs drop
/// the % but the number remains — same as tinycolor percent handling where
/// rgb percentages multiply; utils pass raw digits to rgbaToHex/toArray).
fn numeric_runs(s: &str) -> Vec<f64> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in s.chars() {
        if ch.is_ascii_digit() || ch == '.' {
            cur.push(ch);
        } else {
            if !cur.is_empty() {
                if let Ok(v) = cur.parse::<f64>() {
                    out.push(v);
                }
                cur.clear();
            }
        }
    }
    if !cur.is_empty() {
        if let Ok(v) = cur.parse::<f64>() {
            out.push(v);
        }
    }
    out
}

fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (f64, f64, f64) {
    let rf = r as f64 / 255.0;
    let gf = g as f64 / 255.0;
    let bf = b as f64 / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let l = (max + min) / 2.0;
    if (max - min).abs() < f64::EPSILON {
        return (0.0, 0.0, l * 100.0);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if max == rf {
        (gf - bf) / d + if gf < bf { 6.0 } else { 0.0 }
    } else if max == gf {
        (bf - rf) / d + 2.0
    } else {
        (rf - gf) / d + 4.0
    };
    (h * 60.0, s * 100.0, l * 100.0)
}

fn hsl_to_rgb(h: f64, s: f64, l: f64) -> (u8, u8, u8) {
    let h = h / 360.0;
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let f = |t: f64| {
        let mut t = t;
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        let v = if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 1.0 / 2.0 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        };
        (v * 255.0).round() as u8
    };
    (f(h + 1.0 / 3.0), f(h), f(h - 1.0 / 3.0))
}

/// CSS named colors used by the TS palette (tinycolor CSS_COLOR_NAMES core).
fn named(name: &str) -> Option<(u8, u8, u8)> {
    Some(match name {
        "white" => (255, 255, 255),
        "black" => (0, 0, 0),
        "red" => (255, 0, 0),
        "green" => (0, 128, 0),
        "blue" => (0, 0, 255),
        "yellow" => (255, 255, 0),
        "cyan" | "aqua" => (0, 255, 255),
        "magenta" | "fuchsia" => (255, 0, 255),
        "gray" | "grey" => (128, 128, 128),
        "silver" => (192, 192, 192),
        "maroon" => (128, 0, 0),
        "olive" => (128, 128, 0),
        "lime" => (0, 255, 0),
        "teal" => (0, 128, 128),
        "navy" => (0, 0, 128),
        "orange" => (255, 165, 0),
        "purple" => (128, 0, 128),
        "pink" => (255, 192, 203),
        "brown" => (165, 42, 42),
        "gold" => (255, 215, 0),
        "indigo" => (75, 0, 130),
        "violet" => (238, 130, 238),
        "coral" => (255, 127, 80),
        "salmon" => (250, 128, 114),
        "khaki" => (240, 230, 140),
        "plum" => (221, 160, 221),
        "orchid" => (218, 112, 214),
        "beige" => (245, 245, 220),
        "ivory" => (255, 255, 240),
        "lavender" => (230, 230, 250),
        "turquoise" => (64, 224, 208),
        "azure" => (240, 255, 255),
        "limegreen" => (50, 205, 50),
        "tomato" => (255, 99, 71),
        "orangered" => (255, 69, 0),
        "crimson" => (220, 20, 60),
        "darkred" => (139, 0, 0),
        "darkgreen" => (0, 100, 0),
        "darkblue" => (0, 0, 139),
        "darkcyan" => (0, 139, 139),
        "darkmagenta" => (139, 0, 139),
        "darkorange" => (255, 140, 0),
        "deeppink" => (255, 20, 147),
        "deepskyblue" => (0, 191, 255),
        "royalblue" => (65, 105, 225),
        "dodgerblue" => (30, 144, 255),
        "mediumseagreen" => (60, 179, 113),
        "forestgreen" => (34, 139, 34),
        "chocolate" => (210, 105, 30),
        "goldenrod" => (218, 165, 32),
        "slateblue" => (106, 90, 205),
        "steelblue" => (70, 130, 180),
        "skyblue" => (135, 206, 235),
        "seagreen" => (46, 139, 87),
        "hotpink" => (255, 105, 180),
        "rebeccapurple" => (102, 51, 153),
        _ => return None,
    })
}

// ---------------------------------------------------------------- hexToRgba

/// TS `hexToRgba(hexVal, opacityVal)`.
pub fn hex_to_rgba(hex_val: &str, opacity_val: f64) -> String {
    let opacity = if opacity_val.is_nan() {
        100.0
    } else {
        opacity_val
    };
    let hex = hex_val.replace('#', "");
    let (r, g, b) = if hex.len() == 6 {
        (
            u32::from_str_radix(&hex[0..2], 16).unwrap_or(0),
            u32::from_str_radix(&hex[2..4], 16).unwrap_or(0),
            u32::from_str_radix(&hex[4..6], 16).unwrap_or(0),
        )
    } else {
        // TS duplicates chars 0..3 individually; emulate for shorter input.
        let g = |i: usize| -> u32 {
            let c = hex.as_bytes().get(i).copied().unwrap_or(b'0');
            let d = (c as char).to_string();
            let pair = format!("{d}{d}");
            u32::from_str_radix(&pair, 16).unwrap_or(0)
        };
        (g(0), g(1), g(2))
    };
    format!("rgba({r}, {g}, {b}, {})", opacity / 100.0)
}

// ---------------------------------------------------------------- rgbaToHex

/// TS `rgbaToHex(params: Array<string|number>)` → Option<String> (None ≡ "").
pub fn rgba_to_hex(params: &[f64]) -> Option<String> {
    if params.len() < 3 || params.len() > 4 {
        return None;
    }
    let mut parts = Vec::new();
    for e in params {
        let i = e.round() as i64;
        let mut s = format!("{:x}", i);
        if s.chars().count() == 1 {
            s = format!("0{s}");
        }
        if s.contains("nan") || i < 0 {
            return None;
        }
        parts.push(s);
    }
    Some(format!("#{}", parts.concat()))
}

/// TS `isValidRgba(rgba)` — truthy rgbaToHex.
pub fn is_valid_rgba(params: &[f64]) -> bool {
    rgba_to_hex(params).is_some()
}

// -------------------------------------------------------------- rgbaToArray

/// TS `rgbaToArray(color)` → Option<[f64;4]> (a normalized 0..1).
pub fn rgba_to_array(color: &str) -> Option<[f64; 4]> {
    if color.is_empty() {
        return None;
    }
    if color.to_lowercase() == "transparent" {
        return Some([0.0, 0.0, 0.0, 0.0]);
    }
    if color.starts_with('#') {
        let mut c = color.to_string();
        if c.len() < 7 {
            let b = c.as_bytes();
            let dup = |i: usize| -> char { b.get(i).copied().unwrap_or(b'0') as char };
            c = format!(
                "#{}{}{}{}{}{}{}",
                dup(1),
                dup(1),
                dup(2),
                dup(2),
                dup(3),
                dup(3),
                if b.len() > 4 {
                    format!("{}{}", dup(4), dup(4))
                } else {
                    String::new()
                }
            );
        }
        let hex: String = c.chars().skip(1).collect();
        let p = |a: usize, len: usize| -> f64 {
            u32::from_str_radix(&hex[a..a + len], 16).unwrap_or(0) as f64
        };
        return Some([
            p(0, 2),
            p(2, 2),
            p(4, 2),
            if hex.len() > 6 { p(6, 2) / 255.0 } else { 1.0 },
        ]);
    }
    if color.starts_with("rgb") {
        let s = format!("{color},1");
        let nums = numeric_runs(&s);
        if nums.len() >= 4 {
            return Some([nums[0], nums[1], nums[2], nums[3]]);
        }
        return None;
    }
    None
}

/// TS `isValidHex(hex)`.
pub fn is_valid_hex(hex: &str) -> bool {
    let body = hex.strip_prefix('#');
    let Some(body) = body else { return false };
    let n = body.len();
    (n == 3 || n == 4 || n == 6 || n == 8) && body.chars().all(|c| c.is_ascii_hexdigit())
}

/// TS `getHexAlpha(value)` → { hex, alpha } (defaults #ffffff/100).
pub fn get_hex_alpha(value: &str) -> (String, f64) {
    let mut out = ("#ffffff".to_string(), 100.0);
    if !value.is_empty() {
        if let Some(c) = Color::parse(value) {
            let t = value.trim();
            if !t.starts_with("radial-gradient") && !t.starts_with("linear-gradient") {
                out = (c.to_hex(), c.alpha_percent().round());
            }
        }
    }
    out
}

/// TS `checkFormat(color, format, stateColorAlpha?)`.
pub fn check_format(color: &str, format: &str, state_color_alpha: Option<f64>) -> String {
    let Some(c) = Color::parse(color) else {
        return String::new();
    };
    let alpha_value = state_color_alpha.unwrap_or(c.alpha_percent());
    match format {
        "rgb" => c.to_rgb_string(),
        "hsl" => c.to_hsl_string(),
        "hex" => {
            if alpha_value != 100.0 {
                c.to_hex8()
            } else {
                c.to_hex()
            }
        }
        _ => String::new(),
    }
}

/// TS `helpers.getAlphaValue(value)` (string alpha input from the UI input).
/// TS branch order: ① "0"+digits → strip leading zero ② ≥100 → 100 ③ numeric.
pub fn get_alpha_value(value: &str) -> Option<i64> {
    let v = value.replace('%', "");
    if v.starts_with('0') && v.chars().count() > 1 {
        return v[1..].parse::<i64>().ok();
    }
    let n: f64 = v.parse().ok()?;
    if n >= 100.0 {
        return Some(100);
    }
    Some(n as i64)
}

/// TS `helpers.onlyDigits(string)` → substring(0,3) then strip non-digits.
pub fn only_digits(s: &str) -> String {
    s.chars().take(3).filter(|c| c.is_ascii_digit()).collect()
}

/// TS `helpers.onlyLatins(string)` → first 7 chars.
pub fn only_latins(s: &str) -> String {
    s.chars().take(7).collect()
}

// -------------------------------------------------------------- DEFAULT_COLORS

/// constants.ts DEFAULT_COLORS — EXACT order + values (count test enforced).
pub fn default_colors() -> Vec<&'static str> {
    vec![
        "#FF6900",
        "#FCB900",
        "#7BDCB5",
        "#00D084",
        "#8ED1FC",
        "#0693E3",
        "#ABB8C3",
        "#607d8b",
        "#EB144C",
        "#F78DA7",
        "#ba68c8",
        "#9900EF",
        "linear-gradient(0deg, rgb(255, 177, 153) 0%, rgb(255, 8, 68) 100%)",
        "linear-gradient(270deg, rgb(251, 171, 126) 8.00%, rgb(247, 206, 104) 92.00%)",
        "linear-gradient(315deg, rgb(150, 230, 161) 8.00%, rgb(212, 252, 121) 92.00%)",
        "linear-gradient(to left, rgb(249, 240, 71) 0%, rgb(15, 216, 80) 100%)",
        "linear-gradient(315deg, rgb(194, 233, 251) 8.00%, rgb(161, 196, 253) 92.00%)",
        "linear-gradient(0deg, rgb(0, 198, 251) 0%, rgb(0, 91, 234) 100%)",
        "linear-gradient(0deg, rgb(167, 166, 203) 0%, rgb(137, 137, 186) 51.00%, rgb(137, 137, 186) 100%)",
        "linear-gradient(0deg, rgb(80, 82, 133) 0%, rgb(88, 94, 146) 15.0%, rgb(101, 104, 159) 28.00%, rgb(116, 116, 176) 43.00%, rgb(126, 126, 187) 57.00%, rgb(131, 137, 199) 71.00%, rgb(151, 149, 212) 82.00%, rgb(162, 161, 220) 92.00%, rgb(181, 174, 228) 100%)",
        "linear-gradient(270deg, rgb(255, 126, 179) 0%, rgb(255, 117, 140) 100%)",
        "linear-gradient(90deg, rgb(120, 115, 245) 0%, rgb(236, 119, 171) 100%)",
        "linear-gradient(45deg, #2e266f 0.00%, #9664dd38 100.00%)",
        "radial-gradient(circle at center, yellow 0%, #009966 50%, purple 100%)",
    ]
}

/// constants.ts RADIALS_POS — (pos, css, active) ×9.
pub fn radials_pos() -> Vec<(&'static str, &'static str, bool)> {
    vec![
        ("tl", "circle at left top", false),
        ("tm", "circle at center top", false),
        ("tr", "circle at right top", false),
        ("l", "circle at left", false),
        ("m", "circle at center", true),
        ("r", "circle at right", false),
        ("bl", "circle at left bottom", false),
        ("bm", "circle at center bottom", false),
        ("br", "circle at right bottom", false),
    ]
}

/// Gradient stop (validGradient.ts IGradientStop).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GradientStop {
    pub color: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<f64>,
}

/// TS `validGradient(input)` result (string errors mapped to Err).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParsedGradient {
    pub stops: Vec<GradientStop>,
    pub angle: String,
    pub line: String,
    pub original: String,
    #[serde(default)]
    pub side_corner: Option<String>,
    #[serde(default)]
    pub parse_warning: Option<bool>,
}

/// Extracts the bracket-enclosed gradient + stops. Returns Err("Failed to
/// find gradient") / Err("Not correct position") mirroring the TS strings.
pub fn valid_gradient(input: &str) -> Result<ParsedGradient, String> {
    let start = input
        .find("gradient")
        .ok_or_else(|| "Failed to find gradient".to_string())?;
    let open = input[start..]
        .find('(')
        .ok_or_else(|| "Failed to find gradient".to_string())?;
    let rest = &input[start + open + 1..];
    let close = rest
        .rfind(')')
        .ok_or_else(|| "Failed to find gradient".to_string())?;
    let body = &rest[..close];
    // line (before first comma outside parens) + stops
    let split = body.find(", ").or_else(|| body.find(',')).map(|i| {
        (
            body[..i].trim().to_string(),
            body[i + 1..].trim().to_string(),
        )
    });
    let (line, stops_src) = split.unwrap_or_else(|| (String::new(), body.to_string()));
    let mut result = ParsedGradient {
        stops: Vec::new(),
        angle: String::new(),
        line: line.clone(),
        original: input.to_string(),
        side_corner: None,
        parse_warning: None,
    };
    if line.ends_with("deg") {
        result.angle = line.clone();
    } else {
        result.side_corner = Some(line.clone());
    }
    // split stops on commas not inside parens
    let mut depth = 0i32;
    let mut cur = String::new();
    let mut parts: Vec<String> = Vec::new();
    for ch in stops_src.chars() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(cur.trim().to_string());
                cur.clear();
                continue;
            }
            _ => {}
        }
        cur.push(ch);
    }
    if !cur.trim().is_empty() {
        parts.push(cur.trim().to_string());
    }
    for part in parts {
        let mut val = part.as_str();
        let mut pos: Option<f64> = None;
        if let Some(idx) = val.rfind(' ') {
            let tail = &val[idx + 1..];
            if tail.ends_with('%') {
                if let Ok(p) = tail.trim_end_matches('%').parse::<f64>() {
                    pos = Some(((p / 100.0).powi(2) * 100.0).round() / 100.0);
                    val = val[..idx].trim();
                }
            }
        }
        let c = Color::parse(val).ok_or("Not correct position")?;
        result.stops.push(GradientStop {
            color: c.to_rgb_string(),
            position: pos,
        });
    }
    if result.stops.iter().any(|s| s.position.is_none()) {
        return Err("Not correct position".to_string());
    }
    Ok(result)
}

/// getIndexActiveTag (helper.ts): "solid" | "gradient".
pub fn index_active_tag(value: &str) -> &'static str {
    if value.is_empty() {
        return "solid";
    }
    if value == "transparent" {
        return "solid";
    }
    if let Some(c) = Color::parse(value) {
        let t = value.trim();
        if !t.starts_with("radial-gradient") && !t.starts_with("linear-gradient") {
            let _ = c;
            return "solid";
        }
    }
    if let Some(arr) = rgba_to_array(value) {
        if is_valid_rgba(&arr[..3]) {
            return "solid";
        }
    }
    "gradient"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_colors_count_exact_24() {
        assert_eq!(default_colors().len(), 24);
        assert_eq!(default_colors()[0], "#FF6900");
        assert_eq!(
            default_colors()[23],
            "radial-gradient(circle at center, yellow 0%, #009966 50%, purple 100%)"
        );
    }
    #[test]
    fn radials_pos_count_9_and_active_center() {
        let r = radials_pos();
        assert_eq!(r.len(), 9);
        assert_eq!(r[4], ("m", "circle at center", true));
    }
    #[test]
    fn hex_to_rgba_six_digit() {
        assert_eq!(hex_to_rgba("#ff6900", 100.0), "rgba(255, 105, 0, 1)");
        assert_eq!(hex_to_rgba("#000000", 50.0), "rgba(0, 0, 0, 0.5)");
    }
    #[test]
    fn hex_to_rgba_three_digit_expands() {
        assert_eq!(hex_to_rgba("#f00", 100.0), "rgba(255, 0, 0, 1)");
    }
    #[test]
    fn rgba_to_hex_pads_single_digits() {
        assert_eq!(rgba_to_hex(&[0.0, 255.0, 16.0]).as_deref(), Some("#00ff10"));
        assert_eq!(rgba_to_hex(&[1.0, 2.0, 3.0]).as_deref(), Some("#010203"));
        assert_eq!(rgba_to_hex(&[1.0]), None);
        assert_eq!(rgba_to_hex(&[1.0, 2.0, 3.0, 4.0, 5.0]), None);
    }
    #[test]
    fn rgba_to_array_transparent_and_shorthand() {
        assert_eq!(rgba_to_array("transparent"), Some([0.0, 0.0, 0.0, 0.0]));
        assert_eq!(rgba_to_array("#f00"), Some([255.0, 0.0, 0.0, 1.0]));
        assert_eq!(
            rgba_to_array("rgba(10, 20, 30, 0.5)"),
            Some([10.0, 20.0, 30.0, 0.5])
        );
    }
    #[test]
    fn is_valid_hex_shapes() {
        assert!(is_valid_hex("#fff"));
        assert!(is_valid_hex("#ffff"));
        assert!(is_valid_hex("#ffffff"));
        assert!(is_valid_hex("#ffffffff"));
        assert!(!is_valid_hex("#ff"));
        assert!(!is_valid_hex("ffffff"));
    }
    #[test]
    fn get_hex_alpha_defaults_and_round() {
        assert_eq!(get_hex_alpha(""), ("#ffffff".to_string(), 100.0));
        assert_eq!(get_hex_alpha("#ff6900"), ("#ff6900".to_string(), 100.0));
        // gradient strings stay default
        assert_eq!(
            get_hex_alpha("linear-gradient(0deg, red 0%, blue 100%)"),
            ("#ffffff".to_string(), 100.0)
        );
    }
    #[test]
    fn check_format_variants() {
        assert_eq!(check_format("#ff6900", "rgb", None), "rgb(255, 105, 0)");
        assert_eq!(check_format("#ff690080", "hex", None), "#ff690080");
        assert_eq!(check_format("#ff690080", "hex", Some(100.0)), "#ff6900");
        assert_eq!(check_format("#ff690080", "hex", Some(50.0)), "#ff690080");
    }
    #[test]
    fn alpha_and_digit_helpers() {
        assert_eq!(get_alpha_value("50%"), Some(50));
        assert_eq!(get_alpha_value("150"), Some(100));
        // TS substring(0,3) FIRST, then strip non-digits: "12a" → "12"
        assert_eq!(only_digits("12ab3"), "12");
        // TS substring(0,7) of "#abcdef123" is 7 chars: "#abcdef"
        assert_eq!(only_latins("#abcdef123"), "#abcdef");
    }
    #[test]
    fn hsl_roundtrip_sanity() {
        let red = Color::parse("#ff0000").unwrap();
        assert_eq!(red.to_hsl_string(), "hsl(0, 100%, 50%)");
        let back = Color::parse("hsl(0, 100%, 50%)").unwrap();
        assert_eq!(back, red);
    }
    #[test]
    fn valid_gradient_stops_positions_rgb_normalized() {
        let g = valid_gradient("linear-gradient(0deg, red 0%, #00ff00 100%)").unwrap();
        assert_eq!(g.stops.len(), 2);
        assert_eq!(g.stops[0].color, "rgb(255, 0, 0)");
        assert_eq!(g.stops[1].color, "rgb(0, 255, 0)");
        assert_eq!(g.stops[1].position, Some(1.0));
        assert_eq!(g.angle, "0deg");
    }
    #[test]
    fn valid_gradient_missing_positions_rejected() {
        let e = valid_gradient("linear-gradient(0deg, red, blue)").unwrap_err();
        assert_eq!(e, "Not correct position");
    }
    #[test]
    fn index_active_tag_solid_vs_gradient() {
        assert_eq!(index_active_tag("transparent"), "solid");
        assert_eq!(index_active_tag("#f00"), "solid");
        assert_eq!(
            index_active_tag("linear-gradient(0deg, red 0%, blue 100%)"),
            "gradient"
        );
    }
}
