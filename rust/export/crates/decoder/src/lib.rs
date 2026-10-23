use anyhow::{Context, Result};
use ner_protocol::snapshot::ExportSnapshot;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command as StdCommand;
use std::process::Stdio;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;
use std::sync::Weak;
use std::sync::Arc;
use std::time::{Duration, Instant};
use symphonia::core::audio::{AudioBufferRef, Signal};
use symphonia::core::codecs::{Decoder, DecoderOptions};
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use tokio::process::Command;
use tracing::{debug, info, warn};

pub mod formats;
pub mod prefetch;
pub use formats::{
    class_for_extension, class_for_path, class_for_path_or_content, mime_for_extension,
    opens_frame_provider, DetectionSource, MediaClass,
};
pub use prefetch::{PrefetchBuffer, PrefetchProvider};
pub mod streaming;
pub use streaming::{
    set_stream_diagnosis, streaming_diagnosis_enabled, StreamOpRecord, StreamingVideoProvider,
    CAPACITY_EXHAUSTED,
};


pub mod types;
pub mod ffmpeg;
pub mod image_provider;
pub mod video_provider;
pub mod audio_provider;
pub mod asset_store;

#[cfg(test)]
mod tests;

pub use types::*;
pub use ffmpeg::*;
pub use image_provider::*;
pub use video_provider::*;
pub use audio_provider::*;
pub use asset_store::*;
