use super::effects::EffectKind;
use super::features::{BlendModeKind, ClipTypeKind, MaskType};
use super::registry::CapabilityRegistry;
use super::transitions::TransitionKind;

impl CapabilityRegistry {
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

        // Full GPU coverage. The 16 plain aliases share the CSS-FX shader;
        // the remaining 54 kinds have family shaders in ner_gpu's coverage
        // module. Six temporal/text kinds stay CPU-only (pinned in protocol).
        reg.effects.insert(EffectKind::EdgeGlow);
        reg.effects.insert(EffectKind::WonderGlow);
        reg.effects.insert(EffectKind::BokehBlur);
        reg.effects.insert(EffectKind::FocusBlur);
        reg.effects.insert(EffectKind::Glint);
        reg.effects.insert(EffectKind::LightLeaks);
        reg.effects.insert(EffectKind::RgbSplit);
        reg.effects.insert(EffectKind::VolumetricRays);
        reg.effects.insert(EffectKind::EchoGlow);
        reg.effects.insert(EffectKind::CameraShake);
        reg.effects.insert(EffectKind::LongShadow);
        reg.effects.insert(EffectKind::Mosaic);
        reg.effects.insert(EffectKind::Stroke);
        reg.effects.insert(EffectKind::RoundedCrop);
        reg.effects.insert(EffectKind::Vignette);
        reg.effects.insert(EffectKind::AlphaGlow);
        reg.effects.insert(EffectKind::BlackWhite);
        reg.effects.insert(EffectKind::ColorPass);
        reg.effects.insert(EffectKind::GammaCorrection);
        reg.effects.insert(EffectKind::ChannelMix);
        reg.effects.insert(EffectKind::ColorReplace);
        reg.effects.insert(EffectKind::CineonConverter);
        reg.effects.insert(EffectKind::Noise);
        reg.effects.insert(EffectKind::Gradient);
        reg.effects.insert(EffectKind::FourColorGradient);
        reg.effects.insert(EffectKind::LeaveColor);
        reg.effects.insert(EffectKind::ChangeToColor);
        reg.effects.insert(EffectKind::UltraKey);
        reg.effects.insert(EffectKind::ColorKey);
        reg.effects.insert(EffectKind::LumaKey);
        reg.effects.insert(EffectKind::AlphaAdjust);
        reg.effects.insert(EffectKind::LogoCutout);
        reg.effects.insert(EffectKind::HorizontalFlip);
        reg.effects.insert(EffectKind::VerticalFlip);
        reg.effects.insert(EffectKind::TransformFx);
        reg.effects.insert(EffectKind::Rotate3d);
        reg.effects.insert(EffectKind::Basic3d);
        reg.effects.insert(EffectKind::Crop);
        reg.effects.insert(EffectKind::CornerPin);
        reg.effects.insert(EffectKind::AutoAlign);
        reg.effects.insert(EffectKind::Spacer);
        reg.effects.insert(EffectKind::ChannelBlur);
        reg.effects.insert(EffectKind::CompoundBlur);
        reg.effects.insert(EffectKind::Grid);
        reg.effects.insert(EffectKind::Circle);
        reg.effects.insert(EffectKind::Checkerboard);
        reg.effects.insert(EffectKind::CellPattern);
        reg.effects.insert(EffectKind::Clone);
        reg.effects.insert(EffectKind::Replicate);
        reg.effects.insert(EffectKind::Ramp);
        reg.effects.insert(EffectKind::EdgeFeather);
        reg.effects.insert(EffectKind::PaintBucket);
        reg.effects.insert(EffectKind::BevelAlpha);
        reg.effects.insert(EffectKind::Median);
        reg.effects.insert(EffectKind::Ellipse);
        reg.effects.insert(EffectKind::Lightning);
        reg.effects.insert(EffectKind::LinearWipe);
        reg.effects.insert(EffectKind::BrushStrokes);
        reg.effects.insert(EffectKind::ColorEmboss);
        reg.effects.insert(EffectKind::RoughenEdges);
        reg.effects.insert(EffectKind::FindEdges);
        reg.effects.insert(EffectKind::Strobe);
        reg.effects.insert(EffectKind::LensFlare);
        reg.effects.insert(EffectKind::DropShadow);
        reg.effects.insert(EffectKind::BlockDissolve);
        reg.effects.insert(EffectKind::Grow);
        reg.effects.insert(EffectKind::Shrink);
        reg.effects.insert(EffectKind::MoveFx);
        reg.effects.insert(EffectKind::Spin);
        reg.effects.insert(EffectKind::Wiggle);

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
        // Batch B/C donor ports: CPU vendored kernels; GPU = Unsupported
        // (preflight forces CPU when these kinds are present).
        reg.effects.insert(EffectKind::BokehBlur);
        reg.effects.insert(EffectKind::ChannelBlur);
        reg.effects.insert(EffectKind::CompoundBlur);
        reg.effects.insert(EffectKind::FocusBlur);
        reg.effects.insert(EffectKind::UltraKey);
        reg.effects.insert(EffectKind::ColorKey);
        reg.effects.insert(EffectKind::LumaKey);
        // Wave 1 donor ports: CPU vendored kernels; GPU = Unsupported
        // (preflight forces CPU when these kinds are present).
        reg.effects.insert(EffectKind::BlackWhite);
        reg.effects.insert(EffectKind::ColorPass);
        reg.effects.insert(EffectKind::GammaCorrection);
        reg.effects.insert(EffectKind::ChannelMix);
        reg.effects.insert(EffectKind::ColorReplace);
        reg.effects.insert(EffectKind::AlphaAdjust);
        reg.effects.insert(EffectKind::HorizontalFlip);
        reg.effects.insert(EffectKind::VerticalFlip);
        reg.effects.insert(EffectKind::LogoCutout);
        // Wave 3 donor ports: CPU vendored kernels; GPU = Unsupported
        // (preflight forces CPU when these kinds are present).
        reg.effects.insert(EffectKind::BrushStrokes);
        reg.effects.insert(EffectKind::ColorEmboss);
        reg.effects.insert(EffectKind::RoughenEdges);
        reg.effects.insert(EffectKind::Mosaic);
        reg.effects.insert(EffectKind::FindEdges);
        reg.effects.insert(EffectKind::Strobe);
        reg.effects.insert(EffectKind::Stroke);
        // Wave 3 Batch 2 donor ports: CPU vendored kernels; GPU =
        // Unsupported (preflight forces CPU when these kinds are present).
        reg.effects.insert(EffectKind::EchoGlow);
        reg.effects.insert(EffectKind::EdgeGlow);
        reg.effects.insert(EffectKind::Glint);
        reg.effects.insert(EffectKind::LightLeaks);
        reg.effects.insert(EffectKind::RgbSplit);
        reg.effects.insert(EffectKind::VolumetricRays);
        reg.effects.insert(EffectKind::WonderGlow);
        reg.effects.insert(EffectKind::LensFlare);
        // Wave 3 Batch 3 donor ports: CPU vendored kernels; GPU =
        // Unsupported (preflight forces CPU when these kinds are present).
        // DropShadow + Basic3d adopt their pre-existing kinds here.
        reg.effects.insert(EffectKind::Gradient);
        reg.effects.insert(EffectKind::FourColorGradient);
        reg.effects.insert(EffectKind::LongShadow);
        reg.effects.insert(EffectKind::DropShadow);
        reg.effects.insert(EffectKind::Basic3d);
        // Transform presets: CPU vendored kernels; GPU = Unsupported
        // (preflight forces CPU when these kinds are present).
        reg.effects.insert(EffectKind::Grow);
        reg.effects.insert(EffectKind::Shrink);
        reg.effects.insert(EffectKind::MoveFx);
        reg.effects.insert(EffectKind::Spin);
        reg.effects.insert(EffectKind::Wiggle);
        reg.effects.insert(EffectKind::CameraShake);
        reg.effects.insert(EffectKind::Rotate3d);
        reg.effects.insert(EffectKind::Spacer);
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
        reg.effects.insert(EffectKind::CornerPin);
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
        // Wave 3 Batch 4 donor ports: CPU vendored kernels; GPU =
        // Unsupported (preflight forces CPU when these kinds are present).
        reg.effects.insert(EffectKind::Vignette);
        reg.effects.insert(EffectKind::CineonConverter);
        reg.effects.insert(EffectKind::Noise);
        reg.effects.insert(EffectKind::RoundedCrop);
        reg.effects.insert(EffectKind::Clone);
        reg.effects.insert(EffectKind::AutoAlign);
        // Batch-5 generate adoptions (vendor/adopted.rs): CPU vendored
        // kernels; GPU = Unsupported, same forcing as Batch 4.
        reg.effects.insert(EffectKind::Grid);
        reg.effects.insert(EffectKind::Circle);
        reg.effects.insert(EffectKind::Replicate);
        reg.effects.insert(EffectKind::Median);
        reg.effects.insert(EffectKind::Ramp);
        // Batch-6 gpufx adoptions (vendor/adopted.rs): same CPU forcing.
        reg.effects.insert(EffectKind::Crop);
        reg.effects.insert(EffectKind::EdgeFeather);
        reg.effects.insert(EffectKind::LeaveColor);
        reg.effects.insert(EffectKind::ChangeToColor);
        reg.effects.insert(EffectKind::TransformFx);
        // Batch-7 stylize adoptions (vendor/adopted.rs): same CPU forcing.
        reg.effects.insert(EffectKind::Ellipse);
        reg.effects.insert(EffectKind::Checkerboard);
        reg.effects.insert(EffectKind::CellPattern);
        reg.effects.insert(EffectKind::PaintBucket);
        reg.effects.insert(EffectKind::BevelAlpha);
        reg.effects.insert(EffectKind::AlphaGlow);
        reg.effects.insert(EffectKind::BlockDissolve);
        // Batch-8 text burn-in (vendor/adopted.rs): same CPU forcing.
        reg.effects.insert(EffectKind::SimpleText);
        reg.effects.insert(EffectKind::Timecode);
        reg.effects.insert(EffectKind::ClipName);
        reg.effects.insert(EffectKind::MetadataBurnin);
        // Lightning (vendor/adopted.rs): same CPU forcing.
        reg.effects.insert(EffectKind::Lightning);
        // Linear Wipe legacy (vendor/adopted.rs): same CPU forcing.
        reg.effects.insert(EffectKind::LinearWipe);
        // Temporal (vendor/temporal.rs): same CPU forcing.
        reg.effects.insert(EffectKind::TemporalPosterizeTime);
        reg.effects.insert(EffectKind::TemporalEcho);
        // Audio-rack chain effects. The native audio mixer (`crates/audio`)
        // processes these, so they ARE CPU-Implemented. They live here (and
        // not in `gpu_supported()`, which has no audio path) so the analyser
        // correctly reports cpu_supported and forces the CPU backend instead
        // of aborting with "no backend can handle this project".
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
        reg.effects.insert(EffectKind::AudioChorus);
        reg.effects.insert(EffectKind::AudioFlanger);
        reg.effects.insert(EffectKind::AudioPhaser);
        reg.effects.insert(EffectKind::AudioGraphicEq);
        reg.effects.insert(EffectKind::AudioMultitapDelay);
        reg.effects.insert(EffectKind::AudioAnalogDelay);
        reg.effects.insert(EffectKind::AudioTubeCompressor);
        reg.effects.insert(EffectKind::AudioChannelMixer);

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
}
