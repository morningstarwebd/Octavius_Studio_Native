pub mod blur;
pub mod color_matrix;

// The EffectDefinition/EffectRegistry layer (definitions.rs) was removed in
// dead-code Phase 2: it had zero consumers. The live effect path is
// evaluation::from_browser + renderer::apply_effects, using blur/color_matrix.
