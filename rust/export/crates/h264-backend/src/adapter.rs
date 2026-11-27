//! Mapping from Octavius's canonical encoder request to `ner-h264enc`.
//!
//! Every setting that cannot be represented exactly is rejected in `validate`
//! rather than approximated. In particular, a level too low for the stream is
//! raised by the donor encoder; we accept a level only when it is syntactically
//! valid and let the donor's own `Encoder::new` enforce feasibility.

use anyhow::{Context, Result};
use ner_encoder::backend::{
    BackendCapabilities, EncodedPacket, EncoderRequest, PacketFormat, PassState, PassStatsBlob,
    PlanarFrame, RateControlMode, UnsupportedOption, VideoEncoderBackend,
};
use ner_encoder::capability::{EncoderCapability, EvidenceLevel};
use ner_h264enc::{
    Encoder as NativeEncoder, EncoderConfig, PacketFormat as NativePacketFormat, Pass, PassStats,
    Preset, Profile, RateControl as NativeRateControl, YuvFrame,
};

const CAPABILITIES: BackendCapabilities = BackendCapabilities {
    name: "ner-h264enc",
    codec: "h264",
    profiles: &["baseline", "main", "high"],
    pixel_formats: &["yuv420p"],
    rate_controls: &[RateControlMode::Cq, RateControlMode::Cbr, RateControlMode::Vbr],
    multipass: true,
    max_width: 4096,
    max_height: 2160,
};

/// The native encoder is `Compiled` until a real trial encode in this build
/// upgrades it to `Verified` in the capability registry.
pub fn native_capability() -> EncoderCapability {
    EncoderCapability {
        codec: "h264".into(),
        backend: "ner-h264enc".into(),
        evidence: EvidenceLevel::Compiled,
        profiles: CAPABILITIES.profiles.iter().map(|s| (*s).into()).collect(),
        pixel_formats: CAPABILITIES.pixel_formats.iter().map(|s| (*s).into()).collect(),
        bit_depths: vec![8],
        chroma_formats: vec!["420".into()],
        rate_controls: CAPABILITIES.rate_controls.to_vec(),
        multipass: true,
        alpha: false,
        hdr: false,
        max_width: CAPABILITIES.max_width,
        max_height: CAPABILITIES.max_height,
        max_fps_num: 60,
        max_fps_den: 1,
    }
}

/// 0..100 quality onto the encoder's 0..51 CRF scale. High quality -> low CRF.
fn map_quality(quality: Option<f32>) -> f32 {
    match quality {
        Some(q) => 51.0 - (q.clamp(0.0, 100.0) / 100.0) * 51.0,
        None => 23.0, // donor default, not an invented number
    }
}

fn map_profile(value: Option<&str>) -> Result<Profile, UnsupportedOption> {
    match value.unwrap_or("high").to_ascii_lowercase().as_str() {
        "baseline" => Ok(Profile::Baseline),
        "main" => Ok(Profile::Main),
        "high" => Ok(Profile::High),
        other => Err(UnsupportedOption::reject(format!("unknown H.264 profile '{other}'"))),
    }
}

fn map_preset(value: Option<&str>) -> Result<Preset, UnsupportedOption> {
    match value.unwrap_or("balanced").to_ascii_lowercase().as_str() {
        "speed" | "fast" | "faster" => Ok(Preset::Speed),
        "balanced" | "medium" => Ok(Preset::Balanced),
        "quality" | "slow" | "slower" => Ok(Preset::Quality),
        other => Err(UnsupportedOption::reject(format!("unknown encoder preset '{other}'"))),
    }
}

fn map_level(value: Option<&str>) -> Result<Option<u8>, UnsupportedOption> {
    let Some(value) = value else { return Ok(None) };
    let compact: String = value.chars().filter(|c| *c != '.').collect();
    let level: u8 = compact.parse().map_err(|_| {
        UnsupportedOption::reject(format!("invalid H.264 level '{value}'"))
    })?;
    if level == 0 {
        return Err(UnsupportedOption::reject("H.264 level must be non-zero"));
    }
    Ok(Some(level))
}

fn map_packets(packets: Vec<ner_h264enc::Packet>) -> Vec<EncodedPacket> {
    packets
        .into_iter()
        .map(|p| EncodedPacket {
            data: p.data,
            pts_ns: p.pts,
            dts_ns: Some(p.dts),
            duration_ns: None,
            is_key: p.keyframe,
            format: PacketFormat::AnnexB, // corrected by the instance's format
        })
        .collect()
}

pub struct NativeH264Backend {
    request: Option<EncoderRequest>,
    encoder: Option<NativeEncoder>,
    format: PacketFormat,
    pass: PassState,
}

impl Default for NativeH264Backend {
    fn default() -> Self {
        Self::new(PacketFormat::AnnexB)
    }
}

impl NativeH264Backend {
    pub fn new(format: PacketFormat) -> Self {
        Self {
            request: None,
            encoder: None,
            format,
            pass: PassState::Single,
        }
    }

    fn native_format(&self) -> NativePacketFormat {
        match self.format {
            PacketFormat::LengthPrefixed => NativePacketFormat::LengthPrefixed,
            _ => NativePacketFormat::AnnexB,
        }
    }

    fn build_config(&self, request: &EncoderRequest, pass: Pass) -> Result<EncoderConfig> {
        let profile = map_profile(request.profile.as_deref())?;
        let preset = map_preset(request.preset.as_deref())?;
        let level = map_level(request.level.as_deref())?;
        let rate = match request.rate_control {
            RateControlMode::Cq => NativeRateControl::Crf(map_quality(request.quality)),
            RateControlMode::Cbr => NativeRateControl::Cbr {
                kbps: request.target_kbps.unwrap_or(0),
            },
            RateControlMode::Vbr => NativeRateControl::Vbr {
                target_kbps: request.target_kbps.unwrap_or(0),
                max_kbps: request.max_kbps.unwrap_or_else(|| request.target_kbps.unwrap_or(0) * 2),
            },
        };
        let mut cfg = EncoderConfig::new(
            request.width,
            request.height,
            request.fps_num,
            request.fps_den,
        );
        cfg.profile = profile;
        cfg.preset = preset;
        cfg.rate = rate;
        cfg.keyint = request.gop.unwrap_or(250).max(1);
        cfg.bframes = if profile == Profile::Baseline {
            0
        } else {
            request.bframes.unwrap_or(2).min(3)
        };
        cfg.threads = request.threads;
        cfg.level = level;
        cfg.format = self.native_format();
        cfg.pass = pass;
        cfg.color.primaries = request.color.primaries.unwrap_or(1);
        cfg.color.transfer = request.color.transfer.unwrap_or(1);
        cfg.color.matrix = request.color.matrix.unwrap_or(1);
        cfg.color.full_range = request.color.full_range.unwrap_or(false);
        Ok(cfg)
    }

    fn reopen(&mut self, pass: Pass) -> Result<()> {
        let request = self
            .request
            .clone()
            .context("encoder was not opened")?;
        let cfg = self.build_config(&request, pass)?;
        let encoder = NativeEncoder::new(cfg).context("native H.264 encoder init")?;
        self.encoder = Some(encoder);
        Ok(())
    }
}

impl VideoEncoderBackend for NativeH264Backend {
    fn name(&self) -> &'static str {
        CAPABILITIES.name
    }

    fn capabilities(&self) -> BackendCapabilities {
        CAPABILITIES
    }

    fn validate(&self, request: &EncoderRequest) -> Result<(), UnsupportedOption> {
        request.validate()?;
        if request.width % 2 != 0 || request.height % 2 != 0 {
            return Err(UnsupportedOption::reject(
                "native H.264 requires even width and height (4:2:0 8-bit only)",
            ));
        }
        if request.width > CAPABILITIES.max_width || request.height > CAPABILITIES.max_height {
            return Err(UnsupportedOption::reject("resolution exceeds native H.264 limits"));
        }
        if request.pixel_format != "yuv420p" {
            return Err(UnsupportedOption::reject(format!(
                "native H.264 only accepts yuv420p, got {}",
                request.pixel_format
            )));
        }
        let _ = map_profile(request.profile.as_deref())?;
        let _ = map_preset(request.preset.as_deref())?;
        let _ = map_level(request.level.as_deref())?;
        if request.bframes.is_some_and(|b| b > 3) {
            return Err(UnsupportedOption::reject("native H.264 supports at most 3 B-frames"));
        }
        if let Some(q) = request.quality {
            if !(0.0..=100.0).contains(&q) {
                return Err(UnsupportedOption::reject("quality must be between 0 and 100"));
            }
        }
        Ok(())
    }

    fn open(&mut self, request: &EncoderRequest) -> Result<()> {
        self.validate(request)?;
        self.request = Some(request.clone());
        self.pass = PassState::Single;
        self.reopen(Pass::Single)
    }

    fn submit(&mut self, frame: &PlanarFrame<'_>, pts_ns: i64) -> Result<Vec<EncodedPacket>> {
        let donor_frame = YuvFrame {
            y: frame.y,
            u: frame.u,
            v: frame.v,
            y_stride: frame.y_stride,
            uv_stride: frame.uv_stride,
        };
        let encoder = self.encoder.as_mut().context("encoder was not opened")?;
        let mut packets = map_packets(
            encoder
                .encode(&donor_frame, pts_ns)
                .context("native H.264 encode failed")?,
        );
        for p in &mut packets {
            p.format = self.format;
        }
        Ok(packets)
    }

    fn flush(&mut self) -> Result<Vec<EncodedPacket>> {
        let encoder = self.encoder.as_mut().context("encoder was not opened")?;
        let mut packets = map_packets(encoder.flush());
        for p in &mut packets {
            p.format = self.format;
        }
        Ok(packets)
    }

    fn extradata(&self) -> Option<Vec<u8>> {
        if self.format != PacketFormat::LengthPrefixed {
            return None;
        }
        self.encoder.as_ref().map(|e| e.avcc())
    }

    fn pass_state(&self) -> PassState {
        self.pass
    }

    fn begin_first_pass(&mut self) -> Result<()> {
        self.reopen(Pass::First)?;
        self.pass = PassState::First;
        Ok(())
    }

    fn first_pass_stats(&self) -> Result<PassStatsBlob> {
        let stats = self
            .encoder
            .as_ref()
            .context("encoder was not opened")?
            .pass_stats()
            .context("encoder is not in first-pass mode")?;
        Ok(PassStatsBlob::from_text(1, &stats.to_text()))
    }

    fn begin_second_pass(&mut self, stats: &PassStatsBlob) -> Result<()> {
        if stats.version != 1 {
            anyhow::bail!("unsupported first-pass stats version {}", stats.version);
        }
        let text = stats.as_text().context("first-pass stats are not UTF-8")?;
        let parsed = PassStats::from_text(text).context("corrupt first-pass statistics")?;
        self.reopen(Pass::Second(parsed))?;
        self.pass = PassState::Second;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
