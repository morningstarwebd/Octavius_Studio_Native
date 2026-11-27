//! Typed mapping from `PipelineResult.segments` to editor caption-layer data.
//! Data mapping only: no project mutation, no SRT/VTT, no export (D-11).

use serde::Serialize;

use crate::error::{CaptionError, ErrorCode};
use crate::types::{AlignmentMethod, PipelineResult, Segment};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CaptionLayerWord {
    pub text: String,
    pub start: f64,
    pub end: f64,
    pub score: f64,
    pub bold: bool,
    /// Downstream must know whether these boundaries were measured.
    pub alignment: AlignmentMethod,
    pub timing_confidence: Option<f32>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CaptionLayer {
    pub text: String,
    pub start: f64,
    pub end: f64,
    pub words: Vec<CaptionLayerWord>,
}

impl From<&Segment> for CaptionLayer {
    fn from(seg: &Segment) -> Self {
        Self {
            text: seg.text.clone(),
            start: seg.start,
            end: seg.end,
            words: seg.words.iter().map(|w| CaptionLayerWord {
                text: w.word.clone(),
                start: w.start,
                end: w.end,
                score: w.score,
                bold: w.is_power,
                alignment: w.alignment,
                timing_confidence: w.timing_confidence,
            }).collect(),
        }
    }
}

pub fn segments_to_caption_layers(result: &PipelineResult) -> Vec<CaptionLayer> {
    result.segments.iter().map(CaptionLayer::from).collect()
}

/// Fail-closed check before the editor publishes caption layers.
pub fn validate_layers(layers: &[CaptionLayer]) -> Result<(), CaptionError> {
    for layer in layers {
        if layer.start < 0.0 || layer.end < layer.start {
            return Err(CaptionError::new(
                ErrorCode::AlignmentFailed, "caption-layer", "invalid segment time window",
            ));
        }
        let mut prev_end = f64::NEG_INFINITY;
        for word in &layer.words {
            if word.start < prev_end || word.end < word.start || !(0.0..=1.0).contains(&word.score) {
                return Err(CaptionError::new(
                    ErrorCode::AlignmentFailed, "caption-layer", "invalid word timing or score",
                ));
            }
            prev_end = word.end;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{PipelineMetrics, Word};

    fn result() -> PipelineResult {
        PipelineResult::success(
            vec![Segment {
                text: "Hello world".into(), start: 0.0, end: 2.0,
                words: vec![
                    Word::new("Hello", 0.0, 1.0, 0.9),
                    Word {
                        word: "world".into(), start: 1.1, end: 2.0, score: 0.8, is_power: true,
                        alignment: AlignmentMethod::WhisperToken, timing_confidence: Some(0.94),
                    },
                ],
            }],
            PipelineMetrics::default(), 2.0,
        )
    }

    #[test]
    fn t147_adapter_segments_to_caption_layers() {
        let layers = segments_to_caption_layers(&result());
        assert_eq!(layers.len(), 1);
        assert_eq!(layers[0].words.len(), 2);
    }

    #[test]
    fn t148_adapter_is_power_maps_to_bold() {
        let layers = segments_to_caption_layers(&result());
        assert!(!layers[0].words[0].bold);
        assert!(layers[0].words[1].bold);
    }

    #[test]
    fn t149_adapter_timings_preserved() {
        let r = result();
        let layers = segments_to_caption_layers(&r);
        for (a, b) in r.segments[0].words.iter().zip(&layers[0].words) {
            assert_eq!(a.start, b.start);
            assert_eq!(a.end, b.end);
        }
        assert!(validate_layers(&layers).is_ok());
    }

    #[test]
    fn t150_adapter_no_srt_emitted() {
        let layers = segments_to_caption_layers(&result());
        let s = serde_json::to_string(&layers).unwrap();
        assert!(!s.contains("srt"));
        assert!(!s.contains("vtt"));
        let mut bad = layers;
        bad[0].words[1].start = 0.5; // overlap with previous word
        assert_eq!(validate_layers(&bad).unwrap_err().code, ErrorCode::AlignmentFailed);
    }
}
