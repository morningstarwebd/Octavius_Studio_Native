use std::collections::HashMap;

use ner_protocol::snapshot::TimeRange;
use ner_snapshot::Clip;

use crate::animation_eval::{self, AnimationConfig, GalleryAnimation};
use crate::types::*;
use crate::word_animation;
use crate::word_resolve;
use super::*;

/// Parse a CSS color `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, or
/// `rgb(r,g,b)` / `rgba(r,g,b,a)`.
pub(crate) fn parse_css_color(hex: &str) -> [u8; 4] {
    let trimmed = hex.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("rgba(") || lower.starts_with("rgb(") {
        let is_alpha = lower.starts_with("rgba(");
        let open = trimmed.find('(').map(|i| i + 1).unwrap_or(0);
        let close = trimmed.rfind(')').unwrap_or(trimmed.len());
        let parts: Vec<f64> = trimmed[open..close]
            .split(',')
            .map(|p| {
                let p = p.trim();
                if let Some(num) = p.strip_suffix('%') {
                    num.trim().parse::<f64>().unwrap_or(0.0) * 255.0 / 100.0
                } else {
                    p.parse::<f64>().unwrap_or(255.0)
                }
            })
            .collect();
        if parts.len() >= 3 {
            let clamp_channel = |v: f64| v.round().clamp(0.0, 255.0) as u8;
            let a = if is_alpha {
                parts
                    .get(3)
                    .map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
                    .unwrap_or(255)
            } else {
                255
            };
            return [
                clamp_channel(parts[0]),
                clamp_channel(parts[1]),
                clamp_channel(parts[2]),
                a,
            ];
        }
    }
    let hex = hex.trim_start_matches('#');
    let parse_pair = |s: &str| u8::from_str_radix(s, 16).unwrap_or(255);
    match hex.len() {
        3 => [
            parse_pair(&hex[0..1].repeat(2)),
            parse_pair(&hex[1..2].repeat(2)),
            parse_pair(&hex[2..3].repeat(2)),
            255,
        ],
        4 => [
            parse_pair(&hex[0..1].repeat(2)),
            parse_pair(&hex[1..2].repeat(2)),
            parse_pair(&hex[2..3].repeat(2)),
            parse_pair(&hex[3..4].repeat(2)),
        ],
        6 => [
            parse_pair(&hex[0..2]),
            parse_pair(&hex[2..4]),
            parse_pair(&hex[4..6]),
            255,
        ],
        8 => [
            parse_pair(&hex[0..2]),
            parse_pair(&hex[2..4]),
            parse_pair(&hex[4..6]),
            parse_pair(&hex[6..8]),
        ],
        _ => [255, 255, 255, 255],
    }
}

