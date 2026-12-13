macro_rules! define_effect_kind {
    ($( $v:ident => $s:literal $( | $alias:literal )* ),* $(,)?) => {
        #[derive(Debug, Clone, Copy, Hash, Eq, PartialEq)]
        pub enum EffectKind {
            $( $v, )*
        }

        impl EffectKind {
            pub fn as_str(&self) -> &'static str {
                match self {
                    $( Self::$v => $s, )*
                }
            }

            pub fn from_str(s: &str) -> Option<Self> {
                match s {
                    $( $s $( | $alias )* => Some(Self::$v), )*
                    _ => None,
                }
            }

    /// (`crates/audio`). Audio-stage support must never imply video-pixel
    /// support (PREVIEW_FIX 1.3).
    pub fn is_audio(&self) -> bool {
        matches!(
            self,
            EffectKind::AudioAmplifyGain
                | EffectKind::AudioNormalize
                | EffectKind::AudioLoudnessNormalize
                | EffectKind::AudioBassTreble
                | EffectKind::AudioParametricEq
                | EffectKind::AudioCompressor
                | EffectKind::AudioLimiter
                | EffectKind::AudioNoiseGate
                | EffectKind::AudioExpander
                | EffectKind::AudioGateExpander
                | EffectKind::AudioDeEsser
                | EffectKind::AudioDeHum
                | EffectKind::AudioNoiseReduction
                | EffectKind::AudioPitchShift
                | EffectKind::AudioDeClick
                | EffectKind::AudioDelay
                | EffectKind::AudioReverb
                | EffectKind::AudioStereoTools
                | EffectKind::AudioSpeechFocus
                | EffectKind::AudioSaturation
                | EffectKind::AudioChorus
                | EffectKind::AudioFlanger
                | EffectKind::AudioPhaser
                | EffectKind::AudioGraphicEq
                | EffectKind::AudioMultitapDelay
                | EffectKind::AudioAnalogDelay
                | EffectKind::AudioTubeCompressor
                | EffectKind::AudioChannelMixer
        )
    }
}

    };
}

define_effect_kind! {
    Brightness => "brightness",
    Contrast => "contrast",
    // "saturation" is the CSS alias spelling of "saturate" — ONE kind, two
    // spellings (the renderer dispatches both; see renderer/timeline/effects.rs
    // and CPU_EFFECT_KINDS, which lists both literals).
    Saturate => "saturate" | "saturation",
    HueRotate => "hue-rotate",
    Sepia => "sepia",
    Grayscale => "grayscale",
    Invert => "invert",
    Blur => "blur",
    GaussianBlur => "gaussian-blur",
    Sharpen => "sharpen",
    Tint => "tint",
    ColorBalance => "color-balance",
    Extract => "extract",
    DropShadow => "drop-shadow",
    Flip => "flip",
    LumetriColor => "ocx-color-grade",
    AscCdl => "asc-cdl",
    CameraBlur => "camera-blur",
    DirectionalBlur => "directional-blur",
    ReduceInterlaceFlicker => "reduce-interlace-flicker",
    UnsharpMask => "unsharp-mask",
    BokehBlur => "bokeh-blur",
    ChannelBlur => "channel-blur",
    CompoundBlur => "compound-blur",
    FocusBlur => "focus-blur",
    UltraKey => "ultra-key",
    ColorKey => "color-key",
    LumaKey => "luma-key",
    BlackWhite => "black-white",
    ColorPass => "color-pass",
    GammaCorrection => "gamma-correction",
    ChannelMix => "channel-mix",
    ColorReplace => "color-replace",
    AlphaAdjust => "alpha-adjust",
    HorizontalFlip => "horizontal-flip",
    VerticalFlip => "vertical-flip",
    LogoCutout => "logo-cutout",
    BrushStrokes => "brush-strokes",
    ColorEmboss => "color-emboss",
    RoughenEdges => "roughen-edges",
    Mosaic => "mosaic",
    FindEdges => "find-edges",
    Strobe => "strobe",
    Stroke => "stroke",
    EchoGlow => "echo-glow",
    EdgeGlow => "edge-glow",
    Glint => "glint",
    LightLeaks => "light-leaks",
    RgbSplit => "rgb-split",
    VolumetricRays => "volumetric-rays",
    WonderGlow => "wonder-glow",
    LensFlare => "lens-flare",
    Gradient => "gradient",
    FourColorGradient => "four-color-gradient",
    LongShadow => "long-shadow",
    Grow => "grow",
    Shrink => "shrink",
    MoveFx => "move",
    Spin => "spin",
    Wiggle => "wiggle",
    CameraShake => "camera-shake",
    Rotate3d => "rotate-3d",
    Spacer => "spacer",
    Basic3d => "basic-3d",
    Offset => "offset",
    Levels => "levels",
    LightingEffects => "lighting-effects",
    Procamp => "procamp",
    BrightnessContrast => "brightness-contrast",
    VideoLimiter => "video-limiter",
    LensDistortion => "lens-distortion",
    Magnify => "magnify",
    Mirror => "mirror",
    Spherize => "spherize",
    TurbulentDisplace => "turbulent-displace",
    CornerPin => "corner-pin",
    Twirl => "twirl",
    WaveWarp => "wave-warp",
    Posterize => "posterize",
    Glow => "glow",
    FiAlphaFx => "ocx-fx-alpha-regal",
    FiBlurFx => "ocx-fx-velvet-blur",
    FiVignetteFx => "ocx-fx-noir-vignette",
    FiMosaicFx => "ocx-fx-marble-mosaic",
    FiRoundedCropFx => "ocx-fx-arched-crop",
    FiStrokeFx => "ocx-fx-gilded-stroke",
    FiLongShadowFx => "ocx-fx-regal-shadow",
    FiRgbSplitFx => "ocx-fx-prism-split",
    FiEdgeGlowFx => "ocx-fx-halo-edge",
    FiEchoGlowFx => "ocx-fx-echo-halo",
    FiBokehBlurFx => "ocx-fx-bokeh-velvet",
    FiFocusBlurFx => "ocx-fx-velvet-focus",
    FiGlintFx => "ocx-fx-diamond-glint",
    FiLightLeaksFx => "ocx-fx-aurora-leaks",
    FiVolumetricRaysFx => "ocx-fx-celestial-rays",
    FiWonderGlowFx => "ocx-fx-stardust-glow",
    FiCameraShakeFx => "ocx-fx-tempest-shake",
    Vignette => "vignette",
    CineonConverter => "cineon-converter",
    Noise => "noise",
    RoundedCrop => "rounded-crop",
    Clone => "clone",
    AutoAlign => "auto-align",
    Grid => "grid",
    Circle => "circle",
    Replicate => "replicate",
    Median => "median",
    Ramp => "ramp",
    Crop => "crop",
    EdgeFeather => "edge-feather",
    LeaveColor => "leave-color",
    ChangeToColor => "change-to-color",
    TransformFx => "transform",
    Ellipse => "ellipse",
    Checkerboard => "checkerboard",
    CellPattern => "cell-pattern",
    PaintBucket => "paint-bucket",
    BevelAlpha => "bevel-alpha",
    AlphaGlow => "alpha-glow",
    BlockDissolve => "block-dissolve",
    SimpleText => "simple-text",
    Timecode => "timecode",
    ClipName => "clip-name",
    MetadataBurnin => "metadata-burnin",
    Lightning => "lightning",
    LinearWipe => "linear-wipe",
    TemporalPosterizeTime => "posterize-time",
    TemporalEcho => "echo",
    AudioChorus => "chorus",
    AudioFlanger => "flanger",
    AudioPhaser => "phaser",
    AudioGraphicEq => "graphic-eq",
    AudioMultitapDelay => "multitap-delay",
    AudioAnalogDelay => "analog-delay",
    AudioTubeCompressor => "tube-compressor",
    AudioChannelMixer => "channel-mixer",
    AudioAmplifyGain => "amplify-gain",
    AudioNormalize => "normalize",
    AudioLoudnessNormalize => "loudness-normalize",
    AudioBassTreble => "bass-treble",
    AudioParametricEq => "parametric-eq",
    AudioCompressor => "compressor",
    AudioLimiter => "limiter",
    AudioNoiseGate => "noise-gate",
    AudioExpander => "expander",
    AudioGateExpander => "gate-expander",
    AudioDeEsser => "de-esser",
    AudioDeHum => "de-hum",
    AudioNoiseReduction => "noise-reduction",
    AudioPitchShift => "pitch-shift",
    AudioDeClick => "de-click",
    AudioDelay => "delay",
    AudioReverb => "reverb",
    AudioStereoTools => "stereo-tools",
    AudioSpeechFocus => "speech-focus",
    AudioSaturation => "audio-saturation",
}
