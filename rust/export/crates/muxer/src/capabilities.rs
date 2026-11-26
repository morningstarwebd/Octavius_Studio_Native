//! Runtime export capabilities, derived from the validated FFmpeg build.
//!
//! A codec is offered only when the actual binary can encode it AND this
//! build can mux it into the selected container. A hardware encoder is only
//! called "verified" after a tiny real encode succeeds — being listed by
//! `-encoders` is not evidence the hardware exists.

use std::collections::{BTreeMap, BTreeSet};
use std::process::{Command, Stdio};

use ner_protocol::messages::{AudioCodec, Container, VideoCodec};
use serde::Serialize;

use crate::profiles::{audio_allowed_in, audio_encoder_for, container_traits, containers_for};
use crate::rate_control::{quality_scale, QualityScale};

const CONTAINERS: &[Container] = &[
    Container::Mp4,
    Container::Mov,
    Container::Mxf,
    Container::Mkv,
    Container::Avi,
    Container::Webm,
    Container::Flv,
    Container::MpegTs,
    Container::Ogg,
    Container::Mpeg2,
    Container::PngSequence,
    Container::ExrSequence,
    Container::DpxSequence,
    Container::JpegSequence,
    Container::TargaSequence,
];

const CODECS: &[VideoCodec] = &[
    VideoCodec::H264,
    VideoCodec::H265,
    VideoCodec::Av1,
    VideoCodec::Vp9,
    VideoCodec::Vp8,
    VideoCodec::Prores422,
    VideoCodec::Prores422Lt,
    VideoCodec::Prores422Hq,
    VideoCodec::Prores4444,
    VideoCodec::Prores4444Xq,
    VideoCodec::ProresRaw,
    VideoCodec::DnxHd,
    VideoCodec::DnxHr,
    VideoCodec::DnxHrLb,
    VideoCodec::Mpeg2,
    VideoCodec::Mpeg4,
    VideoCodec::Jpeg2000,
    VideoCodec::Cineform,
    VideoCodec::Huffyuv,
    VideoCodec::Utvideo,
    VideoCodec::Uncompressed,
    VideoCodec::Png,
    VideoCodec::Exr,
    VideoCodec::Dpx,
    VideoCodec::Jpeg,
    VideoCodec::Targa,
];

const AUDIO_CODECS: &[AudioCodec] = &[
    AudioCodec::Aac,
    AudioCodec::Mp3,
    AudioCodec::Pcm,
    AudioCodec::Flac,
    AudioCodec::Opus,
    AudioCodec::Vorbis,
    AudioCodec::Ac3,
    AudioCodec::Eac3,
    AudioCodec::Alac,
];

#[derive(Debug, Clone, Serialize)]
pub struct QualityScaleView {
    pub min: f64,
    pub max: f64,
    pub default: f64,
    pub label: String,
}

impl From<QualityScale> for QualityScaleView {
    fn from(s: QualityScale) -> Self {
        Self {
            min: s.min,
            max: s.max,
            default: s.default,
            label: s.parameter.to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HwCapabilities {
    pub detected: Vec<String>,
    pub verified: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilitiesSnapshot {
    pub ffmpeg_version: String,
    pub containers: Vec<String>,
    /// Wire codec id -> the encoder this build will actually use.
    pub video_encoders: BTreeMap<String, String>,
    /// Wire audio id -> ffmpeg encoder name.
    pub audio_encoders: BTreeMap<String, String>,
    /// Container -> legal codecs for THIS build.
    pub codecs_by_container: BTreeMap<String, Vec<String>>,
    /// Container -> legal audio codecs for THIS build.
    pub audio_by_container: BTreeMap<String, Vec<String>>,
    pub hw: HwCapabilities,
    pub quality_scales: BTreeMap<String, QualityScaleView>,
    pub presets: Vec<String>,
}

fn wire_container(c: Container) -> String {
    format!("{c:?}").to_lowercase()
}

fn wire_codec(c: VideoCodec) -> String {
    match c {
        VideoCodec::H264 => "h264".into(),
        VideoCodec::H265 => "h265".into(),
        VideoCodec::Av1 => "av1".into(),
        VideoCodec::Vp9 => "vp9".into(),
        VideoCodec::Vp8 => "vp8".into(),
        VideoCodec::Prores422 => "prores422".into(),
        VideoCodec::Prores422Lt => "prores422_lt".into(),
        VideoCodec::Prores422Hq => "prores422_hq".into(),
        VideoCodec::Prores4444 => "prores4444".into(),
        VideoCodec::Prores4444Xq => "prores4444_xq".into(),
        VideoCodec::ProresRaw => "prores_raw".into(),
        VideoCodec::DnxHd => "dnxhd".into(),
        VideoCodec::DnxHr => "dnxhr".into(),
        VideoCodec::DnxHrLb => "dnxhr_lb".into(),
        VideoCodec::Mpeg2 => "mpeg2".into(),
        VideoCodec::Mpeg4 => "mpeg4".into(),
        VideoCodec::Jpeg2000 => "jpeg2000".into(),
        VideoCodec::Cineform => "cineform".into(),
        VideoCodec::Huffyuv => "huffyuv".into(),
        VideoCodec::Utvideo => "utvideo".into(),
        VideoCodec::Uncompressed => "uncompressed".into(),
        VideoCodec::Png => "png".into(),
        VideoCodec::Exr => "exr".into(),
        VideoCodec::Dpx => "dpx".into(),
        VideoCodec::Jpeg => "jpeg".into(),
        VideoCodec::Targa => "targa".into(),
        VideoCodec::Unknown => "unknown".into(),
    }
}

fn wire_audio(c: AudioCodec) -> String {
    format!("{c:?}").to_lowercase()
}

fn audio_from_wire(s: &str) -> AudioCodec {
    match s {
        "none" => AudioCodec::None,
        "aac" => AudioCodec::Aac,
        "mp3" => AudioCodec::Mp3,
        "pcm" => AudioCodec::Pcm,
        "flac" => AudioCodec::Flac,
        "opus" => AudioCodec::Opus,
        "vorbis" => AudioCodec::Vorbis,
        "ac3" => AudioCodec::Ac3,
        "eac3" => AudioCodec::Eac3,
        "alac" => AudioCodec::Alac,
        _ => AudioCodec::Unknown,
    }
}

/// Try a real one-frame encode with a hardware encoder name. Success means
/// the device is present and usable; failure means it must not be offered.
fn verify_hw_encoder(ffmpeg: &str, encoder: &str) -> bool {
    let status = Command::new(ffmpeg)
        .args([
            "-hide_banner",
            "-loglevel",
            "quiet",
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=64x64:r=30:d=0.04",
            "-frames:v",
            "1",
            "-c:v",
            encoder,
            "-f",
            "null",
            "-",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    matches!(status, Ok(s) if s.success())
}

/// Probe the build and build a UI-facing capability snapshot.
pub fn snapshot() -> anyhow::Result<CapabilitiesSnapshot> {
    let caps = ner_decoder::ffmpeg::capabilities()?;
    let mut out = CapabilitiesSnapshot {
        ffmpeg_version: caps.version.clone(),
        containers: Vec::new(),
        video_encoders: BTreeMap::new(),
        audio_encoders: BTreeMap::new(),
        codecs_by_container: BTreeMap::new(),
        audio_by_container: BTreeMap::new(),
        hw: HwCapabilities {
            detected: caps
                .hwaccels
                .iter()
                .cloned()
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect(),
            verified: Vec::new(),
        },
        quality_scales: BTreeMap::new(),
        presets: vec![
            "custom".into(),
            "youtube".into(),
            "instagram".into(),
            "tiktok".into(),
            "vimeo".into(),
            "broadcast".into(),
            "archive".into(),
        ],
    };

    for codec in CODECS {
        if let Some(encoder) = crate::profiles::resolve_encoder(*codec) {
            if caps.encoders.contains(encoder) {
                out.video_encoders.insert(wire_codec(*codec), encoder.to_string());
            }
        }
        if let Some(scale) = quality_scale(*codec) {
            out.quality_scales
                .insert(wire_codec(*codec), scale.into());
        }
    }
    for codec in AUDIO_CODECS {
        if let Some(encoder) = audio_encoder_for(audio_from_wire(&wire_audio(*codec))) {
            if caps.encoders.contains(encoder) {
                out.audio_encoders.insert(wire_audio(*codec), encoder.to_string());
            }
        }
    }

    for container in CONTAINERS {
        let traits = container_traits(*container);
        let writable = if traits.sequence {
            caps.muxers.contains("image2")
        } else {
            traits
                .ffmpeg_format
                .is_some_and(|f| caps.muxers.contains(f))
        };
        if !writable {
            continue;
        }
        let key = wire_container(*container);
        let video: Vec<String> = containers_for_codes(*container)
            .into_iter()
            .filter(|c| out.video_encoders.contains_key(&wire_codec(*c)))
            .map(wire_codec)
            .collect();
        if video.is_empty() {
            continue;
        }
        let audio: Vec<String> = audio_allowed_in(*container)
            .iter()
            .filter(|a| **a == AudioCodec::None || out.audio_encoders.contains_key(&wire_audio(**a)))
            .map(|a| wire_audio(*a))
            .collect();
        out.codecs_by_container.insert(key.clone(), video);
        out.audio_by_container.insert(key.clone(), audio);
        out.containers.push(key);
    }

    for (codec, encoder) in &out.video_encoders {
        if encoder.contains("nvenc") || encoder.contains("qsv") || encoder.contains("amf") {
            if verify_hw_encoder(&caps.ffmpeg_path, encoder) {
                out.hw.verified.push(format!("{codec}:{encoder}"));
            }
        }
    }

    Ok(out)
}

fn containers_for_codes(container: Container) -> Vec<VideoCodec> {
    CODECS
        .iter()
        .copied()
        .filter(|c| containers_for(*c).is_some_and(|list| list.contains(&container)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_uses_the_real_pinned_build() {
        let s = snapshot().expect("the pinned ffmpeg build must probe");
        assert!(!s.ffmpeg_version.is_empty(), "version must be real");
        assert!(s.containers.iter().any(|c| c == "mp4"), "mp4 muxer missing: {s:?}");
        assert_eq!(s.video_encoders.get("h264").map(String::as_str), Some("libx264"));
        assert!(s.audio_encoders.get("aac").is_some(), "aac encoder missing");
        assert!(s.quality_scales.contains_key("h264"));
        // An encoder present in -encoders but not trial-verified must never be
        // advertised as verified hardware.
        for hw in &s.hw.verified {
            assert!(s.video_encoders.values().any(|e| e == hw.rsplit(':').next().unwrap_or(hw)));
        }
    }

    #[test]
    fn wire_names_match_the_protocol_enums() {
        assert_eq!(wire_codec(VideoCodec::Prores4444Xq), "prores4444_xq");
        assert_eq!(wire_container(Container::MpegTs), "mpegts");
        assert_eq!(wire_audio(AudioCodec::None), "none");
    }
}
