//! Core data types. One owner per persistent property (repo rule §4).
//! `Word.is_power` is owned exclusively by `crate::power::detect`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub const SCHEMA_VERSION: &str = "1.0.0";
pub const AUDIO_SAMPLE_RATE: u32 = 16_000;

/// A single caption word with its timing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Word {
    pub word: String,
    pub start: f64,
    pub end: f64,
    pub score: f64,
    #[serde(default)]
    pub is_power: bool,
}

impl Word {
    pub fn new(word: impl Into<String>, start: f64, end: f64, score: f64) -> Self {
        Self { word: word.into(), start, end, score, is_power: false }
    }
}

/// A caption segment containing timed words.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Segment {
    pub text: String,
    pub start: f64,
    pub end: f64,
    pub words: Vec<Word>,
}

/// Text with a known time window (output of merge + sentence split).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TimedText {
    pub text: String,
    pub start: f64,
    pub end: f64,
}

/// Immutable result handed to the editor adapter. No SRT/VTT fields (D-11).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PipelineResult {
    pub status: String,
    pub segments: Vec<Segment>,
    pub metrics: PipelineMetrics,
    pub audio_duration_s: f64,
}

impl PipelineResult {
    pub fn success(segments: Vec<Segment>, metrics: PipelineMetrics, audio_duration_s: f64) -> Self {
        Self { status: "success".to_string(), segments, metrics, audio_duration_s }
    }

    /// Hard contract guard: no subtitle/export artifact can be represented.
    pub fn has_no_export_fields(&self) -> bool {
        let serialized = serde_json::to_value(self).expect("PipelineResult is serializable");
        let obj = serialized.as_object().expect("struct serializes to object");
        !obj.contains_key("srt") && !obj.contains_key("vtt") && !obj.contains_key("export")
    }
}

/// Structured pipeline metrics (source `PipelineLogger.get_summary`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PipelineMetrics {
    pub total_chunks: usize,
    pub accepted: usize,
    pub rejected: usize,
    pub avg_score: f64,
    pub duration_s: f64,
    pub error: Option<String>,
}

impl Default for PipelineMetrics {
    fn default() -> Self {
        Self { total_chunks: 0, accepted: 0, rejected: 0, avg_score: 0.0, duration_s: 0.0, error: None }
    }
}

/// Language values. Source emits long names; override accepts short codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Language {
    #[serde(rename = "en")]
    En,
    #[serde(rename = "hi")]
    Hi,
    #[serde(rename = "bn")]
    Bn,
    #[serde(rename = "hinglish")]
    Hinglish,
}

impl Language {
    pub fn as_str(self) -> &'static str {
        match self {
            Language::En => "en",
            Language::Hi => "hi",
            Language::Bn => "bn",
            Language::Hinglish => "hinglish",
        }
    }

    /// Long names produced by `detect_language`.
    pub fn detected_name(self) -> &'static str {
        match self {
            Language::En => "english",
            Language::Hi => "hindi",
            Language::Bn => "bengali",
            Language::Hinglish => "hinglish",
        }
    }

    /// Parse a source detector string or a user override code.
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "en" | "english" => Some(Language::En),
            "hi" | "hindi" => Some(Language::Hi),
            "bn" | "bengali" => Some(Language::Bn),
            "hinglish" => Some(Language::Hinglish),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Intensity {
    Light,
    Medium,
    Aggressive,
}

impl Intensity {
    pub fn as_str(self) -> &'static str {
        match self {
            Intensity::Light => "light",
            Intensity::Medium => "medium",
            Intensity::Aggressive => "aggressive",
        }
    }

    pub fn divisor(self) -> usize {
        match self {
            Intensity::Light => 3,
            Intensity::Medium => 2,
            Intensity::Aggressive => 1,
        }
    }

    pub fn max_per_segment(self) -> usize {
        match self {
            Intensity::Light => 1,
            Intensity::Medium => 2,
            Intensity::Aggressive => 3,
        }
    }

    pub fn parse_or_default(value: &str) -> Self {
        match value {
            "light" => Intensity::Light,
            "aggressive" => Intensity::Aggressive,
            _ => Intensity::Medium,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Profile {
    Quality,
    Lite,
}

impl Profile {
    pub fn as_str(self) -> &'static str {
        match self { Profile::Quality => "quality", Profile::Lite => "lite" }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LlmMode {
    Normal,
    Critical,
    Consistency,
}

impl LlmMode {
    pub fn as_str(self) -> &'static str {
        match self {
            LlmMode::Normal => "normal",
            LlmMode::Critical => "critical",
            LlmMode::Consistency => "consistency",
        }
    }
}

/// Explicit scoring mode — no silent fallback (B-08).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScoringMode {
    KeywordOnly,
    Embedding,
}

/// In-memory audio chunk; no file path and no temp files (D-12).
#[derive(Clone, Debug)]
pub struct Chunk {
    pub index: usize,
    pub samples: Vec<f32>,
    pub start_time: f64,
    pub end_time: f64,
    pub raw_text: Option<String>,
    pub final_text: Option<String>,
    pub language: Option<Language>,
    pub score: f64,
}

impl Chunk {
    pub fn new(index: usize, samples: Vec<f32>, start_time: f64, end_time: f64) -> Self {
        Self { index, samples, start_time, end_time, raw_text: None, final_text: None, language: None, score: 0.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioMetrics {
    pub snr_db: f64,
    pub speech_rate: f64,
    pub volume_rms: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProgressPhase {
    Init,
    Quality,
    Chunking,
    Chunk,
    Merge,
    Sentences,
    Align,
    Validate,
    Power,
    Complete,
    Failed,
}

impl ProgressPhase {
    pub fn as_str(self) -> &'static str {
        match self {
            ProgressPhase::Init => "init",
            ProgressPhase::Quality => "quality",
            ProgressPhase::Chunking => "chunking",
            ProgressPhase::Chunk => "chunk",
            ProgressPhase::Merge => "merge",
            ProgressPhase::Sentences => "sentences",
            ProgressPhase::Align => "align",
            ProgressPhase::Validate => "validate",
            ProgressPhase::Power => "power",
            ProgressPhase::Complete => "complete",
            ProgressPhase::Failed => "failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProgressEvent {
    pub stage: String,
    pub percent: i32,
    pub details: String,
    pub phase: ProgressPhase,
}

impl ProgressEvent {
    pub fn new(phase: ProgressPhase, stage: impl Into<String>, percent: i32) -> Self {
        Self { stage: stage.into(), percent, details: String::new(), phase }
    }

    pub fn with_details(mut self, details: impl Into<String>) -> Self {
        self.details = details.into();
        self
    }
}

/// Public options. `profile` is explicit; no silent downgrade (D-07).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CaptionOptions {
    pub target_lang: Language,
    pub intensity: Intensity,
    pub profile: Profile,
    pub source_lang_override: Option<String>,
    pub data_dir: Option<PathBuf>,
    pub scoring_mode: ScoringMode,
}

impl Default for CaptionOptions {
    fn default() -> Self {
        Self {
            target_lang: Language::En,
            intensity: Intensity::Medium,
            profile: Profile::Quality,
            source_lang_override: None,
            data_dir: None,
            scoring_mode: ScoringMode::KeywordOnly,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AdaptiveThresholds {
    pub dual_score: f64,
    pub align_avg: f64,
    pub confidence: f64,
}
