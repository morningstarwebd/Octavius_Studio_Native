use ner_mask_intel::{MaskResult, MatteAlpha, MatteFrameProvider, MatteRefine, ResolvedMatte};

use super::mask::Mask;

/// One mask stack with every matte reference resolved for this frame.
///
/// Resolution happens ONCE per stack (before pixel loops / GPU passes), so the
/// per-pixel fold cannot fail and a missing frame can never degrade into a
/// different mask halfway through a frame. `coverage()` is infallible after
/// construction; [`ResolvedMaskStack::new`] is where policy is enforced.
pub struct ResolvedMaskStack<'a> {
    masks: &'a [Mask],
    sources: Vec<Option<ResolvedSource>>,
}

struct ResolvedSource {
    matte: ResolvedMatte,
    alpha: MatteAlpha,
}

impl<'a> ResolvedMaskStack<'a> {
    pub fn new(masks: &'a [Mask], provider: Option<&dyn MatteFrameProvider>) -> MaskResult<Self> {
        let mut sources = Vec::with_capacity(masks.len());
        for mask in masks {
            let source = match &mask.matte {
                Some(input) => Some(ResolvedSource {
                    // The mask's own feather/expansion are raster refinements of
                    // the frame, resolved here so every consumer (this fold and
                    // the GPU executor) samples identical bytes.
                    matte: input.resolve(
                        provider,
                        MatteRefine::from_norms(mask.feather_norm, mask.expansion_norm),
                    )?,
                    alpha: input.alpha,
                }),
                None => None,
            };
            sources.push(source);
        }
        Ok(Self { masks, sources })
    }

    pub fn is_empty(&self) -> bool {
        self.masks.is_empty()
    }

    pub fn len(&self) -> usize {
        self.masks.len()
    }

    /// Folded coverage at a normalized position. Same combine math, seeding and
    /// opacity/inversion semantics as [`Mask::combined_coverage`]; matte
    /// entries substitute the raw shape coverage with the resolved frame.
    pub fn coverage(&self, px: f64, py: f64, elem_w: f64, elem_h: f64) -> f64 {
        let mut acc: Option<f64> = None;
        for (mask, source) in self.masks.iter().zip(self.sources.iter()) {
            let raw = match source {
                Some(source) => {
                    let value = source.matte.sample(px, py);
                    match source.alpha {
                        MatteAlpha::Coverage => value,
                        MatteAlpha::Inverted => 1.0 - value,
                    }
                }
                None => mask.shape_coverage(px, py, elem_w, elem_h),
            };
            let m = mask.apply_mask_semantics(raw).clamp(0.0, 1.0);
            acc = Some(match acc {
                Some(a) => mask.combine.combine(a, m),
                None => mask.combine.combine(mask.combine.start(), m),
            });
        }
        acc.unwrap_or(1.0)
    }
}
