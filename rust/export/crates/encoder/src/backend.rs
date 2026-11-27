//! A backend-neutral video encoder interface.
//!
//! This module is the seam between the export pipeline and any encoder
//! implementation. The existing RGBA-storing [`VideoEncoder`](crate::VideoEncoder)
//! and the FFmpeg mux path are untouched: nothing here changes the default
//! export today. It exists so a native encoder can be introduced, measured and
//! compared without rewriting the pipeline a second time.
//!
//! Design constraints this module enforces:
//! - packets are opaque bytes with an explicit [`PacketFormat`] — not all
//!   encoders emit Annex-B and not all use the same timestamp semantics;
//! - delayed packets are normal (`submit` returns a `Vec`, `flush` drains);
//! - multipass is part of the trait shape, not a boolean added later;
//! - an unsupported setting is a typed error, never a silent approximation.

use serde::{Deserialize, Serialize};

/// Bumped on a breaking change to the backend contract.
pub const BACKEND_API_VERSION: u32 = 1;

/// How packet bytes are framed. `RawRgba` is the legacy path's "packet": the
/// FFmpeg muxer still performs the encoding, so it is named explicitly here
/// rather than pretending that stage is an encoded bitstream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PacketFormat {
    AnnexB,
    /// AVCC/HVCC: 4-byte length prefixes; parameter sets live in `extradata`.
    LengthPrefixed,
    RawRgba,
}

/// One encoded access unit. `dts_ns` is optional because not every backend
/// reorders frames; `None` means PTS order.
#[derive(Debug, Clone, PartialEq)]
pub struct EncodedPacket {
    pub data: Vec<u8>,
    pub pts_ns: i64,
    pub dts_ns: Option<i64>,
    pub duration_ns: Option<i64>,
    pub is_key: bool,
    pub format: PacketFormat,
}

impl EncodedPacket {
    pub fn new(data: Vec<u8>, pts_ns: i64, format: PacketFormat) -> Self {
        Self {
            data,
            pts_ns,
            dts_ns: None,
            duration_ns: None,
            is_key: false,
            format,
        }
    }
}

/// Borrowed planar 4:2:0 8-bit input. This matches the donor's plane layout
/// exactly, so the native adapter can submit it without copying.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlanarFrame<'a> {
    pub y: &'a [u8],
    pub u: &'a [u8],
    pub v: &'a [u8],
    pub y_stride: usize,
    pub uv_stride: usize,
}

/// Rate-control intent. Concrete encoder parameters are the backend's job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RateControlMode {
    /// Constant quality on the backend's own scale.
    Cq,
    Cbr,
    Vbr,
}

/// Colour description carried to the encoder. `None` means "backend default";
/// an explicit value is validated by the backend, never guessed by the caller.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ColorRequest {
    /// ITU-T H.273 primaries code point (1 = BT.709).
    pub primaries: Option<u8>,
    pub transfer: Option<u8>,
    pub matrix: Option<u8>,
    pub full_range: Option<bool>,
}

/// Everything a backend needs to know before it accepts its first frame.
#[derive(Debug, Clone, PartialEq)]
pub struct EncoderRequest {
    pub width: u32,
    pub height: u32,
    pub fps_num: u32,
    pub fps_den: u32,
    pub profile: Option<String>,
    pub level: Option<String>,
    pub rate_control: RateControlMode,
    pub target_kbps: Option<u32>,
    pub max_kbps: Option<u32>,
    pub buffer_kb: Option<u32>,
    /// 0..100, mapped onto the backend's own scale.
    pub quality: Option<f32>,
    pub gop: Option<u32>,
    pub bframes: Option<u8>,
    pub preset: Option<String>,
    pub pixel_format: String,
    pub color: ColorRequest,
    pub threads: usize,
    /// Explicit multipass request. Backends that cannot do it must reject it;
    /// no backend may silently downgrade to single pass.
    pub multipass: bool,
}

impl EncoderRequest {
    /// Validate only intrinsic bounds. Backend-specific validation belongs to
    /// [`VideoEncoderBackend::validate`].
    pub fn validate(&self) -> Result<(), UnsupportedOption> {
        if self.width == 0 || self.height == 0 {
            return Err(UnsupportedOption::reject("width and height must be non-zero"));
        }
        if self.fps_num == 0 || self.fps_den == 0 {
            return Err(UnsupportedOption::reject("frame rate denominator/numerator must be non-zero"));
        }
        match self.rate_control {
            RateControlMode::Cbr | RateControlMode::Vbr => {
                if self.target_kbps.unwrap_or(0) == 0 {
                    return Err(UnsupportedOption::reject(
                        "bitrate modes require a non-zero target bitrate",
                    ));
                }
            }
            RateControlMode::Cq => {}
        }
        Ok(())
    }
}

/// A setting the selected backend cannot honour. This is a rejection, not a
/// fallback: the caller must surface it to the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsupportedOption {
    pub reason: String,
}

impl UnsupportedOption {
    pub fn reject(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
        }
    }
}

impl std::fmt::Display for UnsupportedOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "unsupported encoder option: {}", self.reason)
    }
}
impl std::error::Error for UnsupportedOption {}

/// Opaque, persistable first-pass statistics. The native H.264 backend stores
/// the donor's text serialisation here; a stats blob survives process restart
/// and is owned by the job, not by the encoder instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassStatsBlob {
    pub version: u32,
    pub data: Vec<u8>,
}

impl PassStatsBlob {
    pub fn from_text(version: u32, text: &str) -> Self {
        Self {
            version,
            data: text.as_bytes().to_vec(),
        }
    }

    pub fn as_text(&self) -> Option<&str> {
        std::str::from_utf8(&self.data).ok()
    }
}

/// Which stage of a multipass encode this instance is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PassState {
    Single,
    First,
    Second,
}

/// Backend-neutral capability description. The UI, preflight and backend
/// selection all read this shape — see [`crate::capability`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendCapabilities {
    pub name: &'static str,
    pub codec: &'static str,
    pub profiles: &'static [&'static str],
    pub pixel_formats: &'static [&'static str],
    pub rate_controls: &'static [RateControlMode],
    pub multipass: bool,
    pub max_width: u32,
    pub max_height: u32,
}

/// A video encoder implementation. Every method returns `Result` and failure
/// is surfaced — no backend may silently degrade to a different codec.
pub trait VideoEncoderBackend: Send {
    fn name(&self) -> &'static str;
    fn capabilities(&self) -> BackendCapabilities;

    /// Called before `open`. Must reject anything it cannot honour exactly.
    fn validate(&self, request: &EncoderRequest) -> Result<(), UnsupportedOption>;
    fn open(&mut self, request: &EncoderRequest) -> anyhow::Result<()>;

    /// Submit one frame; may return zero, one or several packets because the
    /// backend may reorder or delay frames.
    fn submit(
        &mut self,
        frame: &PlanarFrame<'_>,
        pts_ns: i64,
    ) -> anyhow::Result<Vec<EncodedPacket>>;
    fn flush(&mut self) -> anyhow::Result<Vec<EncodedPacket>>;

    /// In-band parameter sets for length-prefixed formats.
    fn extradata(&self) -> Option<Vec<u8>> {
        None
    }

    // ── multipass lifecycle ────────────────────────────────────────────
    // Deliberately explicit: a first pass cannot be retrofitted as a flag
    // without changing this interface.

    fn pass_state(&self) -> PassState {
        PassState::Single
    }
    fn begin_first_pass(&mut self) -> anyhow::Result<()> {
        anyhow::bail!("{} does not support multipass", self.name())
    }
    fn first_pass_stats(&self) -> anyhow::Result<PassStatsBlob> {
        anyhow::bail!("{} does not support multipass", self.name())
    }
    fn begin_second_pass(&mut self, _stats: &PassStatsBlob) -> anyhow::Result<()> {
        anyhow::bail!("{} does not support multipass", self.name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> EncoderRequest {
        EncoderRequest {
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            profile: None,
            level: None,
            rate_control: RateControlMode::Cq,
            target_kbps: None,
            max_kbps: None,
            buffer_kb: None,
            quality: Some(70.0),
            gop: None,
            bframes: None,
            preset: None,
            pixel_format: "yuv420p".into(),
            color: ColorRequest::default(),
            threads: 0,
            multipass: false,
        }
    }

    #[test]
    fn intrinsic_validation_refuses_impossible_requests() {
        let mut r = request();
        assert!(r.validate().is_ok());
        r.width = 0;
        assert!(r.validate().is_err());
        r = request();
        r.rate_control = RateControlMode::Cbr;
        assert!(r.validate().is_err());
        r.target_kbps = Some(6000);
        assert!(r.validate().is_ok());
    }

    #[test]
    fn pass_stats_survive_a_text_round_trip() {
        let blob = PassStatsBlob::from_text(1, "h264enc-pass1 fps=30\nI 1 2 3");
        assert_eq!(blob.version, 1);
        assert_eq!(blob.as_text(), Some("h264enc-pass1 fps=30\nI 1 2 3"));
    }

    #[test]
    fn packets_carry_an_explicit_framing_format() {
        let p = EncodedPacket::new(vec![0, 0, 0, 1], 33_000_000, PacketFormat::AnnexB);
        assert_eq!(p.pts_ns, 33_000_000);
        assert_eq!(p.format, PacketFormat::AnnexB);
    }
}
