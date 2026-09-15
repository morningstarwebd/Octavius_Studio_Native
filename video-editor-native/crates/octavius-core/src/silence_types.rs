//! Silence analysis data contracts converted from the frozen web editor.
//!
//! Web source:
//! `video-editor/src/features/editor/engine/silence-types.ts`
//!
//! Conversion:
//! TTR translation of the TS type surface + minimal Rust/serde adaptation
//! required by the existing native project (explicit serde field renames and
//! removal of the translator-only `tslib::ops::JsEq` shim).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GapType {
    DeadAir,
    NaturalPause,
    Transitional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RegionAction {
    Keep,
    Remove,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegionType {
    Speech,
    NaturalPause,
    Transitional,
    DeadAir,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AnalysisMode {
    Aggressive,
    Balanced,
    Conservative,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeechIsland {
    pub id: String,
    pub start_ms: f64,
    pub end_ms: f64,
    pub duration_ms: f64,
    pub mean_energy_db: f64,
    pub peak_energy_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GapRegion {
    pub id: String,
    pub start_ms: f64,
    pub end_ms: f64,
    pub duration_ms: f64,
    #[serde(rename = "type")]
    pub gap_type: GapType,
    pub confidence: f64,
    pub mean_energy_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModeConfig {
    pub speech_threshold_db: f64,
    pub min_speech_duration_ms: f64,
    pub min_keep_segment_ms: f64,
    pub merge_gap_threshold_ms: f64,
    pub padding_ms: f64,
    pub natural_pause_max_ms: f64,
    pub transitional_max_ms: f64,
    pub speech_start_pad_ms: f64,
    pub speech_end_pad_ms: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SilenceAnalysisResult {
    pub clip_id: String,
    pub speech_islands: Vec<SpeechIsland>,
    pub gap_regions: Vec<GapRegion>,
    pub total_duration_ms: f64,
    pub removable_duration_ms: f64,
    pub removable_percentage: f64,
    pub noise_floor_db: f64,
    pub avg_speech_energy_db: f64,
    pub peak_speech_energy_db: f64,
    pub derived_threshold_db: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub energy_db: Option<Vec<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_time_ms: Option<Vec<f64>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewRegion {
    pub id: String,
    pub start_ms: f64,
    pub end_ms: f64,
    pub action: RegionAction,
    #[serde(rename = "type")]
    pub region_type: RegionType,
    pub excluded: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CutPlan {
    pub regions: Vec<PreviewRegion>,
    pub original_duration_ms: f64,
    pub final_duration_ms: f64,
    pub reduction_percentage: f64,
    pub cut_count: f64,
    pub largest_cut_ms: f64,
    pub smallest_cut_ms: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoCutSilenceInput {
    pub clip_ids: Vec<String>,
    pub mode: AnalysisMode,
    pub excluded_region_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FadeConfig {
    pub fade_in_ms: f64,
    pub fade_out_ms: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrimPosition {
    pub start_ms: f64,
    pub end_ms: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_gap_region() -> GapRegion {
        GapRegion {
            id: "gap-1".into(),
            start_ms: 1000.0,
            end_ms: 1750.0,
            duration_ms: 750.0,
            gap_type: GapType::NaturalPause,
            confidence: 0.91,
            mean_energy_db: -42.5,
        }
    }

    #[test]
    fn silence_result_json_uses_web_field_names_and_string_unions() {
        let result = SilenceAnalysisResult {
            clip_id: "clip-1".into(),
            speech_islands: vec![SpeechIsland {
                id: "speech-1".into(),
                start_ms: 0.0,
                end_ms: 1000.0,
                duration_ms: 1000.0,
                mean_energy_db: -12.0,
                peak_energy_db: -8.0,
            }],
            gap_regions: vec![sample_gap_region()],
            total_duration_ms: 2500.0,
            removable_duration_ms: 750.0,
            removable_percentage: 30.0,
            noise_floor_db: -60.0,
            avg_speech_energy_db: -14.0,
            peak_speech_energy_db: -7.0,
            derived_threshold_db: -40.0,
            energy_db: Some(vec![-60.0, -40.0, -20.0]),
            window_time_ms: Some(vec![0.0, 1000.0, 2000.0]),
        };

        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["clipId"], "clip-1");
        assert_eq!(json["speechIslands"][0]["startMs"], 0.0);
        assert_eq!(json["gapRegions"][0]["type"], "natural_pause");
        assert_eq!(json["energyDb"].as_array().unwrap().len(), 3);
        assert_eq!(json["windowTimeMs"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn optional_speech_cache_roundtrips_and_is_omitted_like_json_stringify() {
        let mut result = SilenceAnalysisResult {
            clip_id: "clip-1".into(),
            speech_islands: vec![],
            gap_regions: vec![sample_gap_region()],
            total_duration_ms: 1000.0,
            removable_duration_ms: 0.0,
            removable_percentage: 0.0,
            noise_floor_db: -60.0,
            avg_speech_energy_db: 0.0,
            peak_speech_energy_db: 0.0,
            derived_threshold_db: -40.0,
            energy_db: None,
            window_time_ms: None,
        };

        let json = serde_json::to_string(&result).unwrap();
        assert!(!json.contains("energyDb"));
        assert!(!json.contains("windowTimeMs"));

        let missing: SilenceAnalysisResult = serde_json::from_str(&json).unwrap();
        assert_eq!(missing.energy_db, None);

        result.energy_db = Some(vec![1.0]);
        result.window_time_ms = Some(vec![2.0]);
        let encoded = serde_json::to_string(&result).unwrap();
        let decoded: SilenceAnalysisResult = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded.energy_db, Some(vec![1.0]));
        assert_eq!(decoded.window_time_ms, Some(vec![2.0]));
    }
}
