use std::collections::HashSet;

#[derive(Debug, Clone, Hash, Eq, PartialEq)]
pub enum Capability {
    Effect(EffectKind),
    BlendMode(BlendModeKind),
    Transition(TransitionKind),
    Mask(MaskType),
    Typography(TypographyFeature),
    Animation(AnimationKind),
    ClipType(ClipTypeKind),
}

impl Capability {
    pub fn family(&self) -> &'static str {
        match self {
            Capability::Effect(_) => "effect",
            Capability::BlendMode(_) => "blend_mode",
            Capability::Transition(_) => "transition",
            Capability::Mask(_) => "mask",
            Capability::Typography(_) => "typography",
            Capability::Animation(_) => "animation",
            Capability::ClipType(_) => "clip_type",
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Capability::Effect(k) => k.as_str(),
            Capability::BlendMode(k) => k.as_str(),
            Capability::Transition(k) => k.as_str(),
            Capability::Mask(k) => k.as_str(),
            Capability::Typography(k) => k.as_str(),
            Capability::Animation(k) => k.as_str(),
            Capability::ClipType(k) => k.as_str(),
        }
    }
}

#[derive(Debug, Clone, Hash, Eq, PartialEq)]
pub enum EffectKind {
    Brightness,
    Contrast,
    Saturate,
    HueRotate,
    Sepia,
    Grayscale,
    Invert,
    Blur,
    GaussianBlur,
    Sharpen,
    Tint,
    ColorBalance,
    Extract,
    DropShadow,
    Flip,
    LumetriColor,
    AscCdl,
    CameraBlur,
    DirectionalBlur,
    ReduceInterlaceFlicker,
    UnsharpMask,
    Basic3d,
    Offset,
    // ── New variants from browser cross-reference (31) ──
    Levels,
    LightingEffects,
    Procamp,
    BrightnessContrast,
    VideoLimiter,
    LensDistortion,
    Magnify,
    Mirror,
    Spherize,
    TurbulentDisplace,
    Twirl,
    WaveWarp,
    Posterize,
    Glow,
    FiAlphaFx,
    FiBlurFx,
    FiVignetteFx,
    FiMosaicFx,
    FiRoundedCropFx,
    FiStrokeFx,
    FiLongShadowFx,
    FiRgbSplitFx,
    FiEdgeGlowFx,
    FiEchoGlowFx,
    FiBokehBlurFx,
    FiFocusBlurFx,
    FiGlintFx,
    FiLightLeaksFx,
    FiVolumetricRaysFx,
    FiWonderGlowFx,
    FiCameraShakeFx,
    // ── Audio rack effects (native audio mixer, crates/audio rack.rs) ──
    AudioAmplifyGain,
    AudioNormalize,
    AudioLoudnessNormalize,
    AudioBassTreble,
    AudioParametricEq,
    AudioCompressor,
    AudioLimiter,
    AudioNoiseGate,
    AudioExpander,
    AudioGateExpander,
    AudioDeEsser,
    AudioDeHum,
    AudioNoiseReduction,
    AudioPitchShift,
    AudioDeClick,
    AudioDelay,
    AudioReverb,
    AudioStereoTools,
    AudioSpeechFocus,
    AudioSaturation,
}

impl EffectKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            EffectKind::Brightness => "brightness",
            EffectKind::Contrast => "contrast",
            EffectKind::Saturate => "saturate",
            EffectKind::HueRotate => "hue-rotate",
            EffectKind::Sepia => "sepia",
            EffectKind::Grayscale => "grayscale",
            EffectKind::Invert => "invert",
            EffectKind::Blur => "blur",
            EffectKind::GaussianBlur => "gaussian-blur",
            EffectKind::Sharpen => "sharpen",
            EffectKind::Tint => "tint",
            EffectKind::ColorBalance => "color-balance",
            EffectKind::Extract => "extract",
            EffectKind::DropShadow => "drop-shadow",
            EffectKind::Flip => "flip",
            EffectKind::LumetriColor => "lumetri-color",
            EffectKind::AscCdl => "asc-cdl",
            EffectKind::CameraBlur => "camera-blur",
            EffectKind::DirectionalBlur => "directional-blur",
            EffectKind::ReduceInterlaceFlicker => "reduce-interlace-flicker",
            EffectKind::UnsharpMask => "unsharp-mask",
            EffectKind::Basic3d => "basic-3d",
            EffectKind::Offset => "offset",
            // ── New variants ──
            EffectKind::Levels => "levels",
            EffectKind::LightingEffects => "lighting-effects",
            EffectKind::Procamp => "procamp",
            EffectKind::BrightnessContrast => "brightness-contrast",
            EffectKind::VideoLimiter => "video-limiter",
            EffectKind::LensDistortion => "lens-distortion",
            EffectKind::Magnify => "magnify",
            EffectKind::Mirror => "mirror",
            EffectKind::Spherize => "spherize",
            EffectKind::TurbulentDisplace => "turbulent-displace",
            EffectKind::Twirl => "twirl",
            EffectKind::WaveWarp => "wave-warp",
            EffectKind::Posterize => "posterize",
            EffectKind::Glow => "glow",
            EffectKind::FiAlphaFx => "fi-alpha-fx",
            EffectKind::FiBlurFx => "fi-blur-fx",
            EffectKind::FiVignetteFx => "fi-vignette-fx",
            EffectKind::FiMosaicFx => "fi-mosaic-fx",
            EffectKind::FiRoundedCropFx => "fi-rounded-crop-fx",
            EffectKind::FiStrokeFx => "fi-stroke-fx",
            EffectKind::FiLongShadowFx => "fi-long-shadow-fx",
            EffectKind::FiRgbSplitFx => "fi-rgb-split-fx",
            EffectKind::FiEdgeGlowFx => "fi-edge-glow-fx",
            EffectKind::FiEchoGlowFx => "fi-echo-glow-fx",
            EffectKind::FiBokehBlurFx => "fi-bokeh-blur-fx",
            EffectKind::FiFocusBlurFx => "fi-focus-blur-fx",
            EffectKind::FiGlintFx => "fi-glint-fx",
            EffectKind::FiLightLeaksFx => "fi-light-leaks-fx",
            EffectKind::FiVolumetricRaysFx => "fi-volumetric-rays-fx",
            EffectKind::FiWonderGlowFx => "fi-wonder-glow-fx",
            EffectKind::FiCameraShakeFx => "fi-camera-shake-fx",
            EffectKind::AudioAmplifyGain => "amplify-gain",
            EffectKind::AudioNormalize => "normalize",
            EffectKind::AudioLoudnessNormalize => "loudness-normalize",
            EffectKind::AudioBassTreble => "bass-treble",
            EffectKind::AudioParametricEq => "parametric-eq",
            EffectKind::AudioCompressor => "compressor",
            EffectKind::AudioLimiter => "limiter",
            EffectKind::AudioNoiseGate => "noise-gate",
            EffectKind::AudioExpander => "expander",
            EffectKind::AudioGateExpander => "gate-expander",
            EffectKind::AudioDeEsser => "de-esser",
            EffectKind::AudioDeHum => "de-hum",
            EffectKind::AudioNoiseReduction => "noise-reduction",
            EffectKind::AudioPitchShift => "pitch-shift",
            EffectKind::AudioDeClick => "de-click",
            EffectKind::AudioDelay => "delay",
            EffectKind::AudioReverb => "reverb",
            EffectKind::AudioStereoTools => "stereo-tools",
            EffectKind::AudioSpeechFocus => "speech-focus",
            EffectKind::AudioSaturation => "audio-saturation",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "brightness" => Some(EffectKind::Brightness),
            "contrast" => Some(EffectKind::Contrast),
            "saturate" | "saturation" => Some(EffectKind::Saturate),
            "hue-rotate" => Some(EffectKind::HueRotate),
            "sepia" => Some(EffectKind::Sepia),
            "grayscale" => Some(EffectKind::Grayscale),
            "invert" => Some(EffectKind::Invert),
            "blur" => Some(EffectKind::Blur),
            "gaussian-blur" => Some(EffectKind::GaussianBlur),
            "sharpen" => Some(EffectKind::Sharpen),
            "tint" => Some(EffectKind::Tint),
            "color-balance" => Some(EffectKind::ColorBalance),
            "extract" => Some(EffectKind::Extract),
            "drop-shadow" => Some(EffectKind::DropShadow),
            "flip" => Some(EffectKind::Flip),
            "lumetri-color" => Some(EffectKind::LumetriColor),
            "asc-cdl" => Some(EffectKind::AscCdl),
            "camera-blur" => Some(EffectKind::CameraBlur),
            "directional-blur" => Some(EffectKind::DirectionalBlur),
            "reduce-interlace-flicker" => Some(EffectKind::ReduceInterlaceFlicker),
            "unsharp-mask" => Some(EffectKind::UnsharpMask),
            "basic-3d" => Some(EffectKind::Basic3d),
            "offset" => Some(EffectKind::Offset),
            // ── New variants ──
            "levels" => Some(EffectKind::Levels),
            "lighting-effects" => Some(EffectKind::LightingEffects),
            "procamp" => Some(EffectKind::Procamp),
            "brightness-contrast" => Some(EffectKind::BrightnessContrast),
            "video-limiter" => Some(EffectKind::VideoLimiter),
            "lens-distortion" => Some(EffectKind::LensDistortion),
            "magnify" => Some(EffectKind::Magnify),
            "mirror" => Some(EffectKind::Mirror),
            "spherize" => Some(EffectKind::Spherize),
            "turbulent-displace" => Some(EffectKind::TurbulentDisplace),
            "twirl" => Some(EffectKind::Twirl),
            "wave-warp" => Some(EffectKind::WaveWarp),
            "posterize" => Some(EffectKind::Posterize),
            "glow" => Some(EffectKind::Glow),
            "fi-alpha-fx" => Some(EffectKind::FiAlphaFx),
            "fi-blur-fx" => Some(EffectKind::FiBlurFx),
            "fi-vignette-fx" => Some(EffectKind::FiVignetteFx),
            "fi-mosaic-fx" => Some(EffectKind::FiMosaicFx),
            "fi-rounded-crop-fx" => Some(EffectKind::FiRoundedCropFx),
            "fi-stroke-fx" => Some(EffectKind::FiStrokeFx),
            "fi-long-shadow-fx" => Some(EffectKind::FiLongShadowFx),
            "fi-rgb-split-fx" => Some(EffectKind::FiRgbSplitFx),
            "fi-edge-glow-fx" => Some(EffectKind::FiEdgeGlowFx),
            "fi-echo-glow-fx" => Some(EffectKind::FiEchoGlowFx),
            "fi-bokeh-blur-fx" => Some(EffectKind::FiBokehBlurFx),
            "fi-focus-blur-fx" => Some(EffectKind::FiFocusBlurFx),
            "fi-glint-fx" => Some(EffectKind::FiGlintFx),
            "fi-light-leaks-fx" => Some(EffectKind::FiLightLeaksFx),
            "fi-volumetric-rays-fx" => Some(EffectKind::FiVolumetricRaysFx),
            "fi-wonder-glow-fx" => Some(EffectKind::FiWonderGlowFx),
            "fi-camera-shake-fx" => Some(EffectKind::FiCameraShakeFx),
            // Audio rack effects — implemented by the native audio mixer.
            "amplify-gain" => Some(EffectKind::AudioAmplifyGain),
            "normalize" => Some(EffectKind::AudioNormalize),
            "loudness-normalize" => Some(EffectKind::AudioLoudnessNormalize),
            "bass-treble" => Some(EffectKind::AudioBassTreble),
            "parametric-eq" => Some(EffectKind::AudioParametricEq),
            "compressor" => Some(EffectKind::AudioCompressor),
            "limiter" => Some(EffectKind::AudioLimiter),
            "noise-gate" => Some(EffectKind::AudioNoiseGate),
            "expander" => Some(EffectKind::AudioExpander),
            "gate-expander" => Some(EffectKind::AudioGateExpander),
            "de-esser" => Some(EffectKind::AudioDeEsser),
            "de-hum" => Some(EffectKind::AudioDeHum),
            "noise-reduction" => Some(EffectKind::AudioNoiseReduction),
            "pitch-shift" => Some(EffectKind::AudioPitchShift),
            "de-click" => Some(EffectKind::AudioDeClick),
            "delay" => Some(EffectKind::AudioDelay),
            "reverb" => Some(EffectKind::AudioReverb),
            "stereo-tools" => Some(EffectKind::AudioStereoTools),
            "speech-focus" => Some(EffectKind::AudioSpeechFocus),
            "audio-saturation" => Some(EffectKind::AudioSaturation),
            _ => None,
        }
    }
}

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
pub enum TransitionKind {
    CrossDissolve,
    AdditiveDissolve,
    Fade,
    DipToBlack,
    DipToWhite,
    FilmDissolve,
    NonAdditiveDissolve,
    Wipe,
    RandomWipe,
    Slide,
    BandSlide,
    Push,
    ClockWipe,
    Flip,
    Star,
    Circle,
    Rectangle,
    // ── New variants from browser cross-reference (87) ──
    // FI Animation
    FiBlockMotion,
    FiFlipMotion,
    FiFoldMotion,
    FiPopMotion,
    FiPullMotion,
    FiSpinMotion,
    FiSpringMotion,
    FiTypewriterImpact,
    // FI Distortions
    FiEarthquake,
    FiFlicker,
    FiGlitch2,
    FiLiquidDistortion,
    FiVhsDamage,
    // FI Essentials
    FiBlurToColor,
    FiBurnChroma,
    FiChaos,
    FiMosaicImpact,
    FiStarWipeImpact,
    FiStretchImpact,
    // FI Smart Tools
    FiMotionCamera,
    FiMotionTween,
    FiShapeFlow,
    FiTextAnimator,
    // FI Transformers
    Fi3dRoll,
    Fi3dSpin,
    FiFilmRoll,
    FiLouver,
    FiMirrorImpact,
    FiPagePeelImpact,
    FiPanelWipe,
    FiPlateauWipe,
    FiSlice,
    FiSplitImpact,
    FiStretchWipe,
    FiWaveImpact,
    // Immersive
    VrChromaLeaks,
    VrGradientWipe,
    VrIrisWipe,
    VrRandomBlocks,
    VrSphericalBlur,
    // Iris
    IrisBox,
    IrisCross,
    IrisDiamond,
    IrisRound,
    // Page Peel
    PagePeel,
    PageTurn,
    // Slide
    CenterSplit,
    Whip,
    // Wipe
    Checkerboard,
    Inset,
    Pinwheel,
    RadialWipe,
    RandomBlocks,
    SpiralBoxes,
    WedgeWipe,
    // Zoom
    CrossZoom,
}

impl TransitionKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            TransitionKind::CrossDissolve => "cross-dissolve",
            TransitionKind::AdditiveDissolve => "additive-dissolve",
            TransitionKind::Fade => "fade",
            TransitionKind::DipToBlack => "dip-to-black",
            TransitionKind::DipToWhite => "dip-to-white",
            TransitionKind::FilmDissolve => "film-dissolve",
            TransitionKind::NonAdditiveDissolve => "non-additive-dissolve",
            TransitionKind::Wipe => "wipe",
            TransitionKind::RandomWipe => "random-wipe",
            TransitionKind::Slide => "slide",
            TransitionKind::BandSlide => "band-slide",
            TransitionKind::Push => "push",
            TransitionKind::ClockWipe => "clock-wipe",
            TransitionKind::Flip => "flip",
            TransitionKind::Star => "star",
            TransitionKind::Circle => "circle",
            TransitionKind::Rectangle => "rectangle",
            // ── New variants ──
            TransitionKind::FiBlockMotion => "fi-block-motion",
            TransitionKind::FiFlipMotion => "fi-flip-motion",
            TransitionKind::FiFoldMotion => "fi-fold-motion",
            TransitionKind::FiPopMotion => "fi-pop-motion",
            TransitionKind::FiPullMotion => "fi-pull-motion",
            TransitionKind::FiSpinMotion => "fi-spin-motion",
            TransitionKind::FiSpringMotion => "fi-spring-motion",
            TransitionKind::FiTypewriterImpact => "fi-typewriter-impact",
            TransitionKind::FiEarthquake => "fi-earthquake",
            TransitionKind::FiFlicker => "fi-flicker",
            TransitionKind::FiGlitch2 => "fi-glitch-2",
            TransitionKind::FiLiquidDistortion => "fi-liquid-distortion",
            TransitionKind::FiVhsDamage => "fi-vhs-damage",
            TransitionKind::FiBlurToColor => "fi-blur-to-color",
            TransitionKind::FiBurnChroma => "fi-burn-chroma",
            TransitionKind::FiChaos => "fi-chaos",
            TransitionKind::FiMosaicImpact => "fi-mosaic-impact",
            TransitionKind::FiStarWipeImpact => "fi-star-wipe-impact",
            TransitionKind::FiStretchImpact => "fi-stretch-impact",
            TransitionKind::FiMotionCamera => "fi-motion-camera",
            TransitionKind::FiMotionTween => "fi-motion-tween",
            TransitionKind::FiShapeFlow => "fi-shape-flow",
            TransitionKind::FiTextAnimator => "fi-text-animator",
            TransitionKind::Fi3dRoll => "fi-3d-roll",
            TransitionKind::Fi3dSpin => "fi-3d-spin",
            TransitionKind::FiFilmRoll => "fi-film-roll",
            TransitionKind::FiLouver => "fi-louver",
            TransitionKind::FiMirrorImpact => "fi-mirror-impact",
            TransitionKind::FiPagePeelImpact => "fi-page-peel-impact",
            TransitionKind::FiPanelWipe => "fi-panel-wipe",
            TransitionKind::FiPlateauWipe => "fi-plateau-wipe",
            TransitionKind::FiSlice => "fi-slice",
            TransitionKind::FiSplitImpact => "fi-split-impact",
            TransitionKind::FiStretchWipe => "fi-stretch-wipe",
            TransitionKind::FiWaveImpact => "fi-wave-impact",
            TransitionKind::VrChromaLeaks => "vr-chroma-leaks",
            TransitionKind::VrGradientWipe => "vr-gradient-wipe",
            TransitionKind::VrIrisWipe => "vr-iris-wipe",
            TransitionKind::VrRandomBlocks => "vr-random-blocks",
            TransitionKind::VrSphericalBlur => "vr-spherical-blur",
            TransitionKind::IrisBox => "iris-box",
            TransitionKind::IrisCross => "iris-cross",
            TransitionKind::IrisDiamond => "iris-diamond",
            TransitionKind::IrisRound => "iris-round",
            TransitionKind::PagePeel => "page-peel",
            TransitionKind::PageTurn => "page-turn",
            TransitionKind::CenterSplit => "center-split",
            TransitionKind::Whip => "whip",
            TransitionKind::Checkerboard => "checkerboard",
            TransitionKind::Inset => "inset",
            TransitionKind::Pinwheel => "pinwheel",
            TransitionKind::RadialWipe => "radial-wipe",
            TransitionKind::RandomBlocks => "random-blocks",
            TransitionKind::SpiralBoxes => "spiral-boxes",
            TransitionKind::WedgeWipe => "wedge-wipe",
            TransitionKind::CrossZoom => "cross-zoom",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "cross-dissolve" => Some(TransitionKind::CrossDissolve),
            "additive-dissolve" => Some(TransitionKind::AdditiveDissolve),
            "fade" => Some(TransitionKind::Fade),
            "dip-to-black" => Some(TransitionKind::DipToBlack),
            "dip-to-white" => Some(TransitionKind::DipToWhite),
            "film-dissolve" => Some(TransitionKind::FilmDissolve),
            "non-additive-dissolve" => Some(TransitionKind::NonAdditiveDissolve),
            "wipe" => Some(TransitionKind::Wipe),
            "random-wipe" => Some(TransitionKind::RandomWipe),
            "slide" => Some(TransitionKind::Slide),
            "band-slide" => Some(TransitionKind::BandSlide),
            "push" => Some(TransitionKind::Push),
            "clock-wipe" | "clockWipe" => Some(TransitionKind::ClockWipe),
            "flip" => Some(TransitionKind::Flip),
            "star" => Some(TransitionKind::Star),
            "circle" => Some(TransitionKind::Circle),
            "rectangle" => Some(TransitionKind::Rectangle),
            // ── New variants ──
            "fi-block-motion" => Some(TransitionKind::FiBlockMotion),
            "fi-flip-motion" => Some(TransitionKind::FiFlipMotion),
            "fi-fold-motion" => Some(TransitionKind::FiFoldMotion),
            "fi-pop-motion" => Some(TransitionKind::FiPopMotion),
            "fi-pull-motion" => Some(TransitionKind::FiPullMotion),
            "fi-spin-motion" => Some(TransitionKind::FiSpinMotion),
            "fi-spring-motion" => Some(TransitionKind::FiSpringMotion),
            "fi-typewriter-impact" => Some(TransitionKind::FiTypewriterImpact),
            "fi-earthquake" => Some(TransitionKind::FiEarthquake),
            "fi-flicker" => Some(TransitionKind::FiFlicker),
            "fi-glitch-2" => Some(TransitionKind::FiGlitch2),
            "fi-liquid-distortion" => Some(TransitionKind::FiLiquidDistortion),
            "fi-vhs-damage" => Some(TransitionKind::FiVhsDamage),
            "fi-blur-to-color" => Some(TransitionKind::FiBlurToColor),
            "fi-burn-chroma" => Some(TransitionKind::FiBurnChroma),
            "fi-chaos" => Some(TransitionKind::FiChaos),
            "fi-mosaic-impact" => Some(TransitionKind::FiMosaicImpact),
            "fi-star-wipe-impact" => Some(TransitionKind::FiStarWipeImpact),
            "fi-stretch-impact" => Some(TransitionKind::FiStretchImpact),
            "fi-motion-camera" => Some(TransitionKind::FiMotionCamera),
            "fi-motion-tween" => Some(TransitionKind::FiMotionTween),
            "fi-shape-flow" => Some(TransitionKind::FiShapeFlow),
            "fi-text-animator" => Some(TransitionKind::FiTextAnimator),
            "fi-3d-roll" => Some(TransitionKind::Fi3dRoll),
            "fi-3d-spin" => Some(TransitionKind::Fi3dSpin),
            "fi-film-roll" => Some(TransitionKind::FiFilmRoll),
            "fi-louver" => Some(TransitionKind::FiLouver),
            "fi-mirror-impact" => Some(TransitionKind::FiMirrorImpact),
            "fi-page-peel-impact" => Some(TransitionKind::FiPagePeelImpact),
            "fi-panel-wipe" => Some(TransitionKind::FiPanelWipe),
            "fi-plateau-wipe" => Some(TransitionKind::FiPlateauWipe),
            "fi-slice" => Some(TransitionKind::FiSlice),
            "fi-split-impact" => Some(TransitionKind::FiSplitImpact),
            "fi-stretch-wipe" => Some(TransitionKind::FiStretchWipe),
            "fi-wave-impact" => Some(TransitionKind::FiWaveImpact),
            "vr-chroma-leaks" => Some(TransitionKind::VrChromaLeaks),
            "vr-gradient-wipe" => Some(TransitionKind::VrGradientWipe),
            "vr-iris-wipe" => Some(TransitionKind::VrIrisWipe),
            "vr-random-blocks" => Some(TransitionKind::VrRandomBlocks),
            "vr-spherical-blur" => Some(TransitionKind::VrSphericalBlur),
            "iris-box" => Some(TransitionKind::IrisBox),
            "iris-cross" => Some(TransitionKind::IrisCross),
            "iris-diamond" => Some(TransitionKind::IrisDiamond),
            "iris-round" => Some(TransitionKind::IrisRound),
            "page-peel" => Some(TransitionKind::PagePeel),
            "page-turn" => Some(TransitionKind::PageTurn),
            "center-split" => Some(TransitionKind::CenterSplit),
            "whip" => Some(TransitionKind::Whip),
            "checkerboard" => Some(TransitionKind::Checkerboard),
            "inset" => Some(TransitionKind::Inset),
            "pinwheel" => Some(TransitionKind::Pinwheel),
            "radial-wipe" => Some(TransitionKind::RadialWipe),
            "random-blocks" => Some(TransitionKind::RandomBlocks),
            "spiral-boxes" => Some(TransitionKind::SpiralBoxes),
            "wedge-wipe" => Some(TransitionKind::WedgeWipe),
            "cross-zoom" => Some(TransitionKind::CrossZoom),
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

#[derive(Debug, Clone)]
pub enum FeatureSource {
    Clip { clip_id: String },
    Transition { transition_id: String },
    Project,
}

#[derive(Debug, Clone)]
pub struct UnsupportedFeature {
    pub feature: Capability,
    pub source: FeatureSource,
    pub reason: String,
}

#[derive(Debug, Clone)]
pub struct CapabilityReport {
    /// True only if the GPU executor supports every requirement.
    pub gpu_supported: bool,
    /// True only if the CPU renderer supports every requirement.
    pub cpu_supported: bool,
    /// Features the GPU executor cannot handle.
    pub gpu_unsupported: Vec<UnsupportedFeature>,
    /// Features the CPU renderer cannot handle.
    pub cpu_unsupported: Vec<UnsupportedFeature>,
    /// Every feature requirement discovered in the project.
    pub requirements: Vec<(Capability, FeatureSource)>,
    pub gpu_reasons: Vec<String>,
    pub cpu_reasons: Vec<String>,
}

impl CapabilityReport {
    pub fn any_backend_supported(&self) -> bool {
        self.gpu_supported || self.cpu_supported
    }

    pub fn preferred_backend(&self) -> Option<&'static str> {
        if self.gpu_supported {
            Some("gpu")
        } else if self.cpu_supported {
            Some("cpu")
        } else {
            None
        }
    }
}

#[derive(Debug, Clone)]
pub struct CapabilityRegistry {
    effects: HashSet<EffectKind>,
    blend_modes: HashSet<BlendModeKind>,
    transitions: HashSet<TransitionKind>,
    masks: HashSet<MaskType>,
    typography: HashSet<TypographyFeature>,
    animations: HashSet<AnimationKind>,
    clip_types: HashSet<ClipTypeKind>,
}

impl CapabilityRegistry {
    pub fn new() -> Self {
        Self {
            effects: HashSet::new(),
            blend_modes: HashSet::new(),
            transitions: HashSet::new(),
            masks: HashSet::new(),
            typography: HashSet::new(),
            animations: HashSet::new(),
            clip_types: HashSet::new(),
        }
    }

    pub fn with_currently_supported() -> Self {
        let mut reg = Self::new();

        reg.effects.insert(EffectKind::Brightness);
        reg.effects.insert(EffectKind::Contrast);
        reg.effects.insert(EffectKind::Saturate);
        reg.effects.insert(EffectKind::HueRotate);
        reg.effects.insert(EffectKind::Sepia);
        reg.effects.insert(EffectKind::Grayscale);
        reg.effects.insert(EffectKind::Invert);
        reg.effects.insert(EffectKind::Blur);
        reg.effects.insert(EffectKind::GaussianBlur);
        reg.effects.insert(EffectKind::Sharpen);
        reg.effects.insert(EffectKind::Tint);
        reg.effects.insert(EffectKind::ColorBalance);
        reg.effects.insert(EffectKind::Extract);
        reg.effects.insert(EffectKind::LumetriColor);
        reg.effects.insert(EffectKind::AscCdl);
        // Adjust family - CPU kernels (color_matrix) and GPU pipelines exist.
        reg.effects.insert(EffectKind::BrightnessContrast);
        reg.effects.insert(EffectKind::Levels);
        reg.effects.insert(EffectKind::Procamp);
        reg.effects.insert(EffectKind::Posterize);
        reg.effects.insert(EffectKind::VideoLimiter);
        reg.effects.insert(EffectKind::LightingEffects);
        reg.effects.insert(EffectKind::Glow);
        // Blur and sharpen family - CPU kernels and GPU pipelines exist.
        reg.effects.insert(EffectKind::CameraBlur);
        reg.effects.insert(EffectKind::DirectionalBlur);
        reg.effects.insert(EffectKind::UnsharpMask);
        reg.effects.insert(EffectKind::ReduceInterlaceFlicker);
        // CSS-FX family (distort + FilmImpact looks): faithful ports of the
        // browser's buildFilter semantics, CPU chain + generic GPU shader.
        reg.effects.insert(EffectKind::LensDistortion);
        reg.effects.insert(EffectKind::Magnify);
        reg.effects.insert(EffectKind::Mirror);
        reg.effects.insert(EffectKind::Offset);
        reg.effects.insert(EffectKind::Spherize);
        reg.effects.insert(EffectKind::TurbulentDisplace);
        reg.effects.insert(EffectKind::Twirl);
        reg.effects.insert(EffectKind::WaveWarp);
        reg.effects.insert(EffectKind::FiAlphaFx);
        reg.effects.insert(EffectKind::FiBlurFx);
        reg.effects.insert(EffectKind::FiVignetteFx);
        reg.effects.insert(EffectKind::FiMosaicFx);
        reg.effects.insert(EffectKind::FiRoundedCropFx);
        reg.effects.insert(EffectKind::FiStrokeFx);
        reg.effects.insert(EffectKind::FiLongShadowFx);
        reg.effects.insert(EffectKind::FiRgbSplitFx);
        reg.effects.insert(EffectKind::FiEdgeGlowFx);
        reg.effects.insert(EffectKind::FiEchoGlowFx);
        reg.effects.insert(EffectKind::FiBokehBlurFx);
        reg.effects.insert(EffectKind::FiFocusBlurFx);
        reg.effects.insert(EffectKind::FiGlintFx);
        reg.effects.insert(EffectKind::FiLightLeaksFx);
        reg.effects.insert(EffectKind::FiVolumetricRaysFx);
        reg.effects.insert(EffectKind::FiWonderGlowFx);
        reg.effects.insert(EffectKind::FiCameraShakeFx);
        // Audio rack effects — the native audio mixer (crates/audio) processes
        // these with full automation support (keyframesByClip effect.* tracks).
        reg.effects.insert(EffectKind::AudioAmplifyGain);
        reg.effects.insert(EffectKind::AudioNormalize);
        reg.effects.insert(EffectKind::AudioLoudnessNormalize);
        reg.effects.insert(EffectKind::AudioBassTreble);
        reg.effects.insert(EffectKind::AudioParametricEq);
        reg.effects.insert(EffectKind::AudioCompressor);
        reg.effects.insert(EffectKind::AudioLimiter);
        reg.effects.insert(EffectKind::AudioNoiseGate);
        reg.effects.insert(EffectKind::AudioExpander);
        reg.effects.insert(EffectKind::AudioGateExpander);
        reg.effects.insert(EffectKind::AudioDeEsser);
        reg.effects.insert(EffectKind::AudioDeHum);
        reg.effects.insert(EffectKind::AudioNoiseReduction);
        reg.effects.insert(EffectKind::AudioPitchShift);
        reg.effects.insert(EffectKind::AudioDeClick);
        reg.effects.insert(EffectKind::AudioDelay);
        reg.effects.insert(EffectKind::AudioReverb);
        reg.effects.insert(EffectKind::AudioStereoTools);
        reg.effects.insert(EffectKind::AudioSpeechFocus);
        reg.effects.insert(EffectKind::AudioSaturation);

        reg.blend_modes.insert(BlendModeKind::Normal);
        reg.blend_modes.insert(BlendModeKind::Multiply);
        reg.blend_modes.insert(BlendModeKind::Screen);
        reg.blend_modes.insert(BlendModeKind::Overlay);
        reg.blend_modes.insert(BlendModeKind::Darken);
        reg.blend_modes.insert(BlendModeKind::Lighten);
        reg.blend_modes.insert(BlendModeKind::ColorDodge);
        reg.blend_modes.insert(BlendModeKind::ColorBurn);
        reg.blend_modes.insert(BlendModeKind::HardLight);
        reg.blend_modes.insert(BlendModeKind::SoftLight);
        reg.blend_modes.insert(BlendModeKind::Difference);
        reg.blend_modes.insert(BlendModeKind::Exclusion);
        // HSL-based blend modes (Hue, Saturation, Color, Luminosity)
        // implemented on both GPU (WGSL) and CPU (Rust).
        reg.blend_modes.insert(BlendModeKind::Hue);
        reg.blend_modes.insert(BlendModeKind::Saturation);
        reg.blend_modes.insert(BlendModeKind::Color);
        reg.blend_modes.insert(BlendModeKind::Luminosity);
        reg.blend_modes.insert(BlendModeKind::Dissolve);
        reg.blend_modes.insert(BlendModeKind::LinearBurn);
        reg.blend_modes.insert(BlendModeKind::DarkerColor);
        reg.blend_modes.insert(BlendModeKind::LinearDodge);
        reg.blend_modes.insert(BlendModeKind::LighterColor);
        reg.blend_modes.insert(BlendModeKind::VividLight);
        reg.blend_modes.insert(BlendModeKind::LinearLight);
        reg.blend_modes.insert(BlendModeKind::PinLight);
        reg.blend_modes.insert(BlendModeKind::HardMix);
        reg.blend_modes.insert(BlendModeKind::Subtract);
        reg.blend_modes.insert(BlendModeKind::Divide);

        // Transitions the native runtime can render without degradation.
        // SINGLE SOURCE OF TRUTH: derived from `ner_evaluation`'s authoritative
        // lists — GPU = kinds with a WGSL shader (`SUPPORTED_TRANSITION_KINDS`)
        // intersected with the parity-verified export allow-list
        // (`VERIFIED_TRANSITION_KINDS`). Never hand-maintain kind lists here;
        // the previous 18-entry copy drifted from the 106-shader executor and
        // falsely blocked every panel transition at preflight.
        for &kind in ner_evaluation::VERIFIED_TRANSITION_KINDS {
            if let Some(tk) = TransitionKind::from_str(kind) {
                reg.transitions.insert(tk);
            }
        }

        // NOTE: This registry is the authoritative "truth" used by preflight to
        // warn/block exports. It must list every text/caption feature the native
        // evaluator + renderer actually implement (fidelity debt is tracked
        // separately via the coverage-audit `DEGRADED` status, NOT here). The
        // renderer implements far more than the three originally registered
        // below — under-reporting caused false "basic fill only" warnings.
        reg.typography.insert(TypographyFeature::ColorFill);
        reg.typography.insert(TypographyFeature::FontFamily);
        reg.typography.insert(TypographyFeature::FontWeight);
        reg.typography.insert(TypographyFeature::FontStyle);
        reg.typography.insert(TypographyFeature::TextAlign);
        reg.typography.insert(TypographyFeature::LineHeight);
        reg.typography.insert(TypographyFeature::LetterSpacing);
        reg.typography.insert(TypographyFeature::TextShadow);
        reg.typography.insert(TypographyFeature::TextStroke);
        reg.typography.insert(TypographyFeature::GradientFill);
        reg.typography.insert(TypographyFeature::BoxBackground);
        reg.typography.insert(TypographyFeature::BackgroundBlur);
        reg.typography.insert(TypographyFeature::BoxBorder);
        reg.typography.insert(TypographyFeature::PerWordLayout);
        reg.typography.insert(TypographyFeature::WordAnimation);

        reg.clip_types.insert(ClipTypeKind::Video);
        reg.clip_types.insert(ClipTypeKind::Image);
        reg.clip_types.insert(ClipTypeKind::Text);
        reg.clip_types.insert(ClipTypeKind::Caption);
        reg.clip_types.insert(ClipTypeKind::Audio);
        reg.clip_types.insert(ClipTypeKind::Adjustment);
        reg.clip_types.insert(ClipTypeKind::ColorMatte);
        reg.clip_types.insert(ClipTypeKind::Merged);

        reg
    }

    /// What the GPU executor actually supports (WGSL shaders exist).
    /// Text/caption is listed for representation but GPU executor errors on it.
    pub fn gpu_supported() -> Self {
        let mut reg = Self::new();

        // 15 effects with WGSL shaders
        reg.effects.insert(EffectKind::Brightness);
        reg.effects.insert(EffectKind::Contrast);
        reg.effects.insert(EffectKind::Saturate);
        reg.effects.insert(EffectKind::HueRotate);
        reg.effects.insert(EffectKind::Sepia);
        reg.effects.insert(EffectKind::Grayscale);
        reg.effects.insert(EffectKind::Invert);
        reg.effects.insert(EffectKind::Blur);
        reg.effects.insert(EffectKind::GaussianBlur);
        reg.effects.insert(EffectKind::Sharpen);
        reg.effects.insert(EffectKind::Tint);
        reg.effects.insert(EffectKind::ColorBalance);
        reg.effects.insert(EffectKind::Extract);
        reg.effects.insert(EffectKind::LumetriColor);
        reg.effects.insert(EffectKind::AscCdl);
        // Adjust family - CPU kernels (color_matrix) and GPU pipelines exist.
        reg.effects.insert(EffectKind::BrightnessContrast);
        reg.effects.insert(EffectKind::Levels);
        reg.effects.insert(EffectKind::Procamp);
        reg.effects.insert(EffectKind::Posterize);
        reg.effects.insert(EffectKind::VideoLimiter);
        reg.effects.insert(EffectKind::LightingEffects);
        reg.effects.insert(EffectKind::Glow);
        // Blur and sharpen family - CPU kernels and GPU pipelines exist.
        reg.effects.insert(EffectKind::CameraBlur);
        reg.effects.insert(EffectKind::DirectionalBlur);
        reg.effects.insert(EffectKind::UnsharpMask);
        reg.effects.insert(EffectKind::ReduceInterlaceFlicker);
        // CSS-FX family (distort + FilmImpact looks): faithful ports of the
        // browser's buildFilter semantics, CPU chain + generic GPU shader.
        reg.effects.insert(EffectKind::LensDistortion);
        reg.effects.insert(EffectKind::Magnify);
        reg.effects.insert(EffectKind::Mirror);
        reg.effects.insert(EffectKind::Offset);
        reg.effects.insert(EffectKind::Spherize);
        reg.effects.insert(EffectKind::TurbulentDisplace);
        reg.effects.insert(EffectKind::Twirl);
        reg.effects.insert(EffectKind::WaveWarp);
        reg.effects.insert(EffectKind::FiAlphaFx);
        reg.effects.insert(EffectKind::FiBlurFx);
        reg.effects.insert(EffectKind::FiVignetteFx);
        reg.effects.insert(EffectKind::FiMosaicFx);
        reg.effects.insert(EffectKind::FiRoundedCropFx);
        reg.effects.insert(EffectKind::FiStrokeFx);
        reg.effects.insert(EffectKind::FiLongShadowFx);
        reg.effects.insert(EffectKind::FiRgbSplitFx);
        reg.effects.insert(EffectKind::FiEdgeGlowFx);
        reg.effects.insert(EffectKind::FiEchoGlowFx);
        reg.effects.insert(EffectKind::FiBokehBlurFx);
        reg.effects.insert(EffectKind::FiFocusBlurFx);
        reg.effects.insert(EffectKind::FiGlintFx);
        reg.effects.insert(EffectKind::FiLightLeaksFx);
        reg.effects.insert(EffectKind::FiVolumetricRaysFx);
        reg.effects.insert(EffectKind::FiWonderGlowFx);
        reg.effects.insert(EffectKind::FiCameraShakeFx);

        // 16 blend modes (including HSL)
        reg.blend_modes.insert(BlendModeKind::Normal);
        reg.blend_modes.insert(BlendModeKind::Multiply);
        reg.blend_modes.insert(BlendModeKind::Screen);
        reg.blend_modes.insert(BlendModeKind::Overlay);
        reg.blend_modes.insert(BlendModeKind::Darken);
        reg.blend_modes.insert(BlendModeKind::Lighten);
        reg.blend_modes.insert(BlendModeKind::ColorDodge);
        reg.blend_modes.insert(BlendModeKind::ColorBurn);
        reg.blend_modes.insert(BlendModeKind::HardLight);
        reg.blend_modes.insert(BlendModeKind::SoftLight);
        reg.blend_modes.insert(BlendModeKind::Difference);
        reg.blend_modes.insert(BlendModeKind::Exclusion);
        reg.blend_modes.insert(BlendModeKind::Hue);
        reg.blend_modes.insert(BlendModeKind::Saturation);
        reg.blend_modes.insert(BlendModeKind::Color);
        reg.blend_modes.insert(BlendModeKind::Luminosity);
        reg.blend_modes.insert(BlendModeKind::Dissolve);
        reg.blend_modes.insert(BlendModeKind::LinearBurn);
        reg.blend_modes.insert(BlendModeKind::DarkerColor);
        reg.blend_modes.insert(BlendModeKind::LinearDodge);
        reg.blend_modes.insert(BlendModeKind::LighterColor);
        reg.blend_modes.insert(BlendModeKind::VividLight);
        reg.blend_modes.insert(BlendModeKind::LinearLight);
        reg.blend_modes.insert(BlendModeKind::PinLight);
        reg.blend_modes.insert(BlendModeKind::HardMix);
        reg.blend_modes.insert(BlendModeKind::Subtract);
        reg.blend_modes.insert(BlendModeKind::Divide);

        // Transitions with WGSL shaders in the GPU executor. SINGLE SOURCE OF
        // TRUTH: derived from `ner_evaluation::SUPPORTED_TRANSITION_KINDS` (the
        // executor `render_transition` match arms). Never hand-maintain kind
        // lists here — the previous 18-entry copy drifted from the 106-shader
        // executor and forced every panel transition onto the CPU backend.
        for &kind in ner_evaluation::SUPPORTED_TRANSITION_KINDS {
            if let Some(tk) = TransitionKind::from_str(kind) {
                reg.transitions.insert(tk);
            }
        }

        // 3 mask types — custom polygons render on both backends (GPU fs_mask
        // point-in-polygon with a vertex storage buffer; CPU point_in_polygon).
        reg.masks.insert(MaskType::Rectangle);
        reg.masks.insert(MaskType::Oval);
        reg.masks.insert(MaskType::Custom);

        reg.clip_types.insert(ClipTypeKind::Video);
        reg.clip_types.insert(ClipTypeKind::Image);
        // Text and Caption NOT in GPU registry — GPU executor errors on text nodes.
        reg.clip_types.insert(ClipTypeKind::Audio);
        reg.clip_types.insert(ClipTypeKind::Adjustment);
        reg.clip_types.insert(ClipTypeKind::ColorMatte);
        reg.clip_types.insert(ClipTypeKind::Merged);

        reg
    }

    /// What the CPU renderer actually supports (Rust implementations exist).
    /// Includes text/caption (via ab_glyph) and all blend modes including HSL.
    pub fn cpu_supported() -> Self {
        let mut reg = Self::new();

        // 15 effects
        reg.effects.insert(EffectKind::Brightness);
        reg.effects.insert(EffectKind::Contrast);
        reg.effects.insert(EffectKind::Saturate);
        reg.effects.insert(EffectKind::HueRotate);
        reg.effects.insert(EffectKind::Sepia);
        reg.effects.insert(EffectKind::Grayscale);
        reg.effects.insert(EffectKind::Invert);
        reg.effects.insert(EffectKind::Blur);
        reg.effects.insert(EffectKind::GaussianBlur);
        reg.effects.insert(EffectKind::Sharpen);
        reg.effects.insert(EffectKind::Tint);
        reg.effects.insert(EffectKind::ColorBalance);
        reg.effects.insert(EffectKind::Extract);
        reg.effects.insert(EffectKind::LumetriColor);
        reg.effects.insert(EffectKind::AscCdl);
        // Adjust family - CPU kernels (color_matrix) and GPU pipelines exist.
        reg.effects.insert(EffectKind::BrightnessContrast);
        reg.effects.insert(EffectKind::Levels);
        reg.effects.insert(EffectKind::Procamp);
        reg.effects.insert(EffectKind::Posterize);
        reg.effects.insert(EffectKind::VideoLimiter);
        reg.effects.insert(EffectKind::LightingEffects);
        reg.effects.insert(EffectKind::Glow);
        // Blur and sharpen family - CPU kernels and GPU pipelines exist.
        reg.effects.insert(EffectKind::CameraBlur);
        reg.effects.insert(EffectKind::DirectionalBlur);
        reg.effects.insert(EffectKind::UnsharpMask);
        reg.effects.insert(EffectKind::ReduceInterlaceFlicker);
        // CSS-FX family (distort + FilmImpact looks): faithful ports of the
        // browser's buildFilter semantics, CPU chain + generic GPU shader.
        reg.effects.insert(EffectKind::LensDistortion);
        reg.effects.insert(EffectKind::Magnify);
        reg.effects.insert(EffectKind::Mirror);
        reg.effects.insert(EffectKind::Offset);
        reg.effects.insert(EffectKind::Spherize);
        reg.effects.insert(EffectKind::TurbulentDisplace);
        reg.effects.insert(EffectKind::Twirl);
        reg.effects.insert(EffectKind::WaveWarp);
        reg.effects.insert(EffectKind::FiAlphaFx);
        reg.effects.insert(EffectKind::FiBlurFx);
        reg.effects.insert(EffectKind::FiVignetteFx);
        reg.effects.insert(EffectKind::FiMosaicFx);
        reg.effects.insert(EffectKind::FiRoundedCropFx);
        reg.effects.insert(EffectKind::FiStrokeFx);
        reg.effects.insert(EffectKind::FiLongShadowFx);
        reg.effects.insert(EffectKind::FiRgbSplitFx);
        reg.effects.insert(EffectKind::FiEdgeGlowFx);
        reg.effects.insert(EffectKind::FiEchoGlowFx);
        reg.effects.insert(EffectKind::FiBokehBlurFx);
        reg.effects.insert(EffectKind::FiFocusBlurFx);
        reg.effects.insert(EffectKind::FiGlintFx);
        reg.effects.insert(EffectKind::FiLightLeaksFx);
        reg.effects.insert(EffectKind::FiVolumetricRaysFx);
        reg.effects.insert(EffectKind::FiWonderGlowFx);
        reg.effects.insert(EffectKind::FiCameraShakeFx);

        // 16 blend modes (including HSL, implemented on CPU)
        reg.blend_modes.insert(BlendModeKind::Normal);
        reg.blend_modes.insert(BlendModeKind::Multiply);
        reg.blend_modes.insert(BlendModeKind::Screen);
        reg.blend_modes.insert(BlendModeKind::Overlay);
        reg.blend_modes.insert(BlendModeKind::Darken);
        reg.blend_modes.insert(BlendModeKind::Lighten);
        reg.blend_modes.insert(BlendModeKind::ColorDodge);
        reg.blend_modes.insert(BlendModeKind::ColorBurn);
        reg.blend_modes.insert(BlendModeKind::HardLight);
        reg.blend_modes.insert(BlendModeKind::SoftLight);
        reg.blend_modes.insert(BlendModeKind::Difference);
        reg.blend_modes.insert(BlendModeKind::Exclusion);
        reg.blend_modes.insert(BlendModeKind::Hue);
        reg.blend_modes.insert(BlendModeKind::Saturation);
        reg.blend_modes.insert(BlendModeKind::Color);
        reg.blend_modes.insert(BlendModeKind::Luminosity);
        reg.blend_modes.insert(BlendModeKind::Dissolve);
        reg.blend_modes.insert(BlendModeKind::LinearBurn);
        reg.blend_modes.insert(BlendModeKind::DarkerColor);
        reg.blend_modes.insert(BlendModeKind::LinearDodge);
        reg.blend_modes.insert(BlendModeKind::LighterColor);
        reg.blend_modes.insert(BlendModeKind::VividLight);
        reg.blend_modes.insert(BlendModeKind::LinearLight);
        reg.blend_modes.insert(BlendModeKind::PinLight);
        reg.blend_modes.insert(BlendModeKind::HardMix);
        reg.blend_modes.insert(BlendModeKind::Subtract);
        reg.blend_modes.insert(BlendModeKind::Divide);

        // Transitions the CPU/representational renderer can produce. SINGLE
        // SOURCE OF TRUTH: derived from
        // `ner_evaluation::CPU_IMPLEMENTED_TRANSITION_KINDS` — exactly the
        // match arms of `apply_transition_pixel`. Kinds the CPU cannot render
        // still export (GPU-first pipeline; CPU fallback degrades them to
        // cross-dissolve with a diagnostic log), so under-reporting here
        // triggers a preflight WARNING, never a hard failure.
        for &kind in ner_evaluation::CPU_IMPLEMENTED_TRANSITION_KINDS {
            if let Some(tk) = TransitionKind::from_str(kind) {
                reg.transitions.insert(tk);
            }
        }

        // 3 mask types — custom polygons render on both backends.
        reg.masks.insert(MaskType::Rectangle);
        reg.masks.insert(MaskType::Oval);
        reg.masks.insert(MaskType::Custom);

        // Text/caption is supported via ab_glyph font rasterization
        reg.clip_types.insert(ClipTypeKind::Video);
        reg.clip_types.insert(ClipTypeKind::Image);
        reg.clip_types.insert(ClipTypeKind::Text);
        reg.clip_types.insert(ClipTypeKind::Caption);
        reg.clip_types.insert(ClipTypeKind::Audio);
        reg.clip_types.insert(ClipTypeKind::Adjustment);
        reg.clip_types.insert(ClipTypeKind::ColorMatte);
        reg.clip_types.insert(ClipTypeKind::Merged);

        reg
    }

    pub fn register_effect(&mut self, kind: EffectKind) {
        self.effects.insert(kind);
    }

    pub fn register_blend_mode(&mut self, kind: BlendModeKind) {
        self.blend_modes.insert(kind);
    }

    pub fn register_transition(&mut self, kind: TransitionKind) {
        self.transitions.insert(kind);
    }

    pub fn register_mask(&mut self, kind: MaskType) {
        self.masks.insert(kind);
    }

    pub fn register_typography(&mut self, feature: TypographyFeature) {
        self.typography.insert(feature);
    }

    pub fn register_animation(&mut self, kind: AnimationKind) {
        self.animations.insert(kind);
    }

    pub fn register_clip_type(&mut self, kind: ClipTypeKind) {
        self.clip_types.insert(kind);
    }

    pub fn is_supported(&self, cap: &Capability) -> bool {
        match cap {
            Capability::Effect(k) => self.effects.contains(k),
            Capability::BlendMode(k) => self.blend_modes.contains(k),
            Capability::Transition(k) => self.transitions.contains(k),
            Capability::Mask(k) => self.masks.contains(k),
            Capability::Typography(k) => self.typography.contains(k),
            Capability::Animation(k) => self.animations.contains(k),
            Capability::ClipType(k) => self.clip_types.contains(k),
        }
    }

    pub fn is_effect_supported(&self, kind: &str) -> bool {
        EffectKind::from_str(kind)
            .map(|k| self.effects.contains(&k))
            .unwrap_or(false)
    }

    pub fn is_blend_mode_supported(&self, kind: &str) -> bool {
        BlendModeKind::from_str(kind)
            .map(|k| self.blend_modes.contains(&k))
            .unwrap_or(false)
    }

    pub fn is_transition_supported(&self, kind: &str) -> bool {
        TransitionKind::from_str(kind)
            .map(|k| self.transitions.contains(&k))
            .unwrap_or(false)
    }

    pub fn supported_effect_kinds(&self) -> Vec<&'static str> {
        self.effects.iter().map(|k| k.as_str()).collect()
    }

    pub fn supported_blend_modes(&self) -> Vec<&'static str> {
        self.blend_modes.iter().map(|k| k.as_str()).collect()
    }

    pub fn supported_transitions(&self) -> Vec<&'static str> {
        self.transitions.iter().map(|k| k.as_str()).collect()
    }
}

impl Default for CapabilityRegistry {
    fn default() -> Self {
        Self::with_currently_supported()
    }
}
