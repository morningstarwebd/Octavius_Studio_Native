#[derive(Debug, Clone, Hash, Eq, PartialEq)]
pub enum BlendModeKind {
    Normal,
    Dissolve,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
    LinearBurn,
    DarkerColor,
    LinearDodge,
    LighterColor,
    VividLight,
    LinearLight,
    PinLight,
    HardMix,
    Subtract,
    Divide,
}

impl BlendModeKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            BlendModeKind::Normal => "normal",
            BlendModeKind::Dissolve => "dissolve",
            BlendModeKind::Multiply => "multiply",
            BlendModeKind::Screen => "screen",
            BlendModeKind::Overlay => "overlay",
            BlendModeKind::Darken => "darken",
            BlendModeKind::Lighten => "lighten",
            BlendModeKind::ColorDodge => "color-dodge",
            BlendModeKind::ColorBurn => "color-burn",
            BlendModeKind::HardLight => "hard-light",
            BlendModeKind::SoftLight => "soft-light",
            BlendModeKind::Difference => "difference",
            BlendModeKind::Exclusion => "exclusion",
            BlendModeKind::Hue => "hue",
            BlendModeKind::Saturation => "saturation",
            BlendModeKind::Color => "color",
            BlendModeKind::Luminosity => "luminosity",
            BlendModeKind::LinearBurn => "linear-burn",
            BlendModeKind::DarkerColor => "darker-color",
            BlendModeKind::LinearDodge => "linear-dodge",
            BlendModeKind::LighterColor => "lighter-color",
            BlendModeKind::VividLight => "vivid-light",
            BlendModeKind::LinearLight => "linear-light",
            BlendModeKind::PinLight => "pin-light",
            BlendModeKind::HardMix => "hard-mix",
            BlendModeKind::Subtract => "subtract",
            BlendModeKind::Divide => "divide",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "normal" => Some(BlendModeKind::Normal),
            "dissolve" => Some(BlendModeKind::Dissolve),
            "multiply" => Some(BlendModeKind::Multiply),
            "screen" => Some(BlendModeKind::Screen),
            "overlay" => Some(BlendModeKind::Overlay),
            "darken" => Some(BlendModeKind::Darken),
            "lighten" => Some(BlendModeKind::Lighten),
            "color-dodge" => Some(BlendModeKind::ColorDodge),
            "color-burn" => Some(BlendModeKind::ColorBurn),
            "hard-light" => Some(BlendModeKind::HardLight),
            "soft-light" => Some(BlendModeKind::SoftLight),
            "difference" => Some(BlendModeKind::Difference),
            "exclusion" => Some(BlendModeKind::Exclusion),
            "hue" => Some(BlendModeKind::Hue),
            "saturation" => Some(BlendModeKind::Saturation),
            "color" => Some(BlendModeKind::Color),
            "luminosity" => Some(BlendModeKind::Luminosity),
            "linear-burn" => Some(BlendModeKind::LinearBurn),
            "darker-color" => Some(BlendModeKind::DarkerColor),
            "linear-dodge" | "linear-dodge-add" => Some(BlendModeKind::LinearDodge),
            "lighter-color" => Some(BlendModeKind::LighterColor),
            "vivid-light" => Some(BlendModeKind::VividLight),
            "linear-light" => Some(BlendModeKind::LinearLight),
            "pin-light" => Some(BlendModeKind::PinLight),
            "hard-mix" => Some(BlendModeKind::HardMix),
            "subtract" => Some(BlendModeKind::Subtract),
            "divide" => Some(BlendModeKind::Divide),
            _ => None,
        }
    }
}


#[derive(Debug, Clone, Hash, Eq, PartialEq)]
pub enum MaskType {
    Oval,
    Rectangle,
    Custom,
}

impl MaskType {
    pub fn as_str(&self) -> &'static str {
        match self {
            MaskType::Oval => "oval",
            MaskType::Rectangle => "rectangle",
            MaskType::Custom => "custom",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "oval" => Some(MaskType::Oval),
            "ellipse" => Some(MaskType::Oval),
            "rectangle" => Some(MaskType::Rectangle),
            "rect" => Some(MaskType::Rectangle),
            "custom" => Some(MaskType::Custom),
            "polygon" => Some(MaskType::Custom),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Hash, Eq, PartialEq)]
pub enum TypographyFeature {
    ColorFill,
    FontFamily,
    FontWeight,
    FontStyle,
    TextAlign,
    LineHeight,
    LetterSpacing,
    TextShadow,
    TextStroke,
    GradientFill,
    BoxBackground,
    BackgroundBlur,
    BoxBorder,
    PerWordLayout,
    WordAnimation,
}

impl TypographyFeature {
    pub fn as_str(&self) -> &'static str {
        match self {
            TypographyFeature::ColorFill => "color_fill",
            TypographyFeature::FontFamily => "font_family",
            TypographyFeature::FontWeight => "font_weight",
            TypographyFeature::FontStyle => "font_style",
            TypographyFeature::TextAlign => "text_align",
            TypographyFeature::LineHeight => "line_height",
            TypographyFeature::LetterSpacing => "letter_spacing",
            TypographyFeature::TextShadow => "text_shadow",
            TypographyFeature::TextStroke => "text_stroke",
            TypographyFeature::GradientFill => "gradient_fill",
            TypographyFeature::BoxBackground => "box_background",
            TypographyFeature::BackgroundBlur => "background_blur",
            TypographyFeature::BoxBorder => "box_border",
            TypographyFeature::PerWordLayout => "per_word_layout",
            TypographyFeature::WordAnimation => "word_animation",
        }
    }
}

#[derive(Debug, Clone, Hash, Eq, PartialEq)]
pub enum AnimationKind {
    FadeIn,
    FadeOut,
    SlideUp,
    SlideDown,
    ScaleIn,
    Typewriter,
    Bounce,
    Handwriting,
    PerWordStagger,
    GalleryAnimation,
}

impl AnimationKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            AnimationKind::FadeIn => "fade_in",
            AnimationKind::FadeOut => "fade_out",
            AnimationKind::SlideUp => "slide_up",
            AnimationKind::SlideDown => "slide_down",
            AnimationKind::ScaleIn => "scale_in",
            AnimationKind::Typewriter => "typewriter",
            AnimationKind::Bounce => "bounce",
            AnimationKind::Handwriting => "handwriting",
            AnimationKind::PerWordStagger => "per_word_stagger",
            AnimationKind::GalleryAnimation => "gallery_animation",
        }
    }
}

#[derive(Debug, Clone, Hash, Eq, PartialEq)]
pub enum ClipTypeKind {
    Video,
    Image,
    Text,
    Caption,
    Audio,
    Adjustment,
    ColorMatte,
    Merged,
    Shape,
    MotionGraphic,
}

impl ClipTypeKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            ClipTypeKind::Video => "video",
            ClipTypeKind::Image => "image",
            ClipTypeKind::Text => "text",
            ClipTypeKind::Caption => "caption",
            ClipTypeKind::Audio => "audio",
            ClipTypeKind::Adjustment => "adjustment",
            ClipTypeKind::ColorMatte => "colormatte",
            ClipTypeKind::Merged => "merged",
            ClipTypeKind::Shape => "shape",
            ClipTypeKind::MotionGraphic => "motion-graphic",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "video" => Some(ClipTypeKind::Video),
            "image" => Some(ClipTypeKind::Image),
            "text" => Some(ClipTypeKind::Text),
            "caption" => Some(ClipTypeKind::Caption),
            "audio" => Some(ClipTypeKind::Audio),
            "adjustment" => Some(ClipTypeKind::Adjustment),
            "colormatte" | "color-matte" => Some(ClipTypeKind::ColorMatte),
            "merged" => Some(ClipTypeKind::Merged),
            "shape" => Some(ClipTypeKind::Shape),
            "motion-graphic" => Some(ClipTypeKind::MotionGraphic),
            _ => None,
        }
    }
}

