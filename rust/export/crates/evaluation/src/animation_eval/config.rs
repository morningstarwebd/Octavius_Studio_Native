//! Gallery animation configuration parsed from clip details.

use ner_snapshot::Clip;

/// The unified gallery animation config parsed from `clip.details`.
/// Source of truth keys:
///   gallery: `animations.{in,out,loop}`, `animDurationMs`, `perWordStaggerMs`,
///            `animatedWordIndices`, `impactIntensity`, `motionVariability`
///   template: `animation`, `animationDuration`
/// When both exist, `animations.*` takes precedence.
#[derive(Debug, Clone, Default)]
pub struct AnimationConfig {
    pub gallery: Option<GalleryAnimation>,
    pub template: TemplateAnimation,
}

/// Gallery animation presets (the `animations.*` schema).
#[derive(Debug, Clone, Default)]
pub struct GalleryAnimation {
    pub in_name: Option<String>,
    pub in_direction_reverse: bool,
    pub out_name: Option<String>,
    pub loop_name: Option<String>,
    pub duration_ms: Option<f64>,
    pub per_word_stagger_ms: Option<f64>,
    pub animated_word_indices: Vec<u64>,
    pub impact_intensity: f64,
    pub motion_variability: f64,
}

/// Template (caption-preset) animation schema.
#[derive(Debug, Clone)]
pub struct TemplateAnimation {
    pub kind: String,
    pub duration_ms: f64,
    pub per_word_stagger_ms: f64,
}

impl Default for TemplateAnimation {
    fn default() -> Self {
        Self {
            kind: "none".to_string(),
            duration_ms: 200.0,
            per_word_stagger_ms: 0.0,
        }
    }
}

impl AnimationConfig {
    /// Parse the unified animation config from a clip's details.
    pub fn from_clip(clip: &Clip) -> AnimationConfig {
        let details = &clip.details;

        let gallery = details
            .get("animations")
            .and_then(|v| v.as_object())
            .map(|obj| {
                let in_anim = obj.get("in").and_then(|v| v.as_object());
                let out_anim = obj.get("out").and_then(|v| v.as_object());
                let loop_anim = obj.get("loop").and_then(|v| v.as_object());
                GalleryAnimation {
                    in_name: in_anim
                        .and_then(|o| o.get("name"))
                        .and_then(|v| v.as_str())
                        .map(String::from),
                    in_direction_reverse: in_anim
                        .and_then(|o| o.get("direction"))
                        .and_then(|v| v.as_str())
                        .map_or(false, |d| d == "reverse"),
                    out_name: out_anim
                        .and_then(|o| o.get("name"))
                        .and_then(|v| v.as_str())
                        .map(String::from),
                    loop_name: loop_anim
                        .and_then(|o| o.get("name"))
                        .and_then(|v| v.as_str())
                        .map(String::from),
                    duration_ms: details.get("animDurationMs").and_then(|v| v.as_f64()),
                    per_word_stagger_ms: details.get("perWordStaggerMs").and_then(|v| v.as_f64()),
                    animated_word_indices: details
                        .get("animatedWordIndices")
                        .and_then(|v| v.as_array())
                        .map(|arr| arr.iter().filter_map(|x| x.as_u64()).collect())
                        .unwrap_or_default(),
                    impact_intensity: details
                        .get("impactIntensity")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.5),
                    motion_variability: details
                        .get("motionVariability")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.5),
                }
            });

        let template = TemplateAnimation {
            kind: details
                .get("animation")
                .and_then(|v| v.as_str())
                .unwrap_or("none")
                .to_string(),
            duration_ms: details
                .get("animationDuration")
                .and_then(|v| v.as_f64())
                .unwrap_or(200.0),
            per_word_stagger_ms: details
                .get("perWordStaggerMs")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0),
        };

        AnimationConfig { gallery, template }
    }
}

