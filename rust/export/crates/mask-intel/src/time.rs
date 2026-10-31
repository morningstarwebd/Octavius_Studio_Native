use serde::{Deserialize, Serialize};

/// A rational media time, mirroring the editor's source-timestamp contract.
///
/// Frame numbers alone are not a valid identity (variable frame rate, trims,
/// speed changes, reverse playback, proxy media), so every matte lookup is
/// keyed by the source presentation timestamp plus its rational time base.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaTime {
    pub pts: i64,
    pub time_base_num: i32,
    pub time_base_den: i32,
}

impl MediaTime {
    /// Build a validated time base. Returns `None` for degenerate bases.
    pub fn new(pts: i64, time_base_num: i32, time_base_den: i32) -> Option<Self> {
        if time_base_num <= 0 || time_base_den <= 0 {
            return None;
        }
        Some(Self {
            pts,
            time_base_num,
            time_base_den,
        })
    }

    /// Microsecond position, truncated toward zero. Microseconds are the
    /// quantization used for provider/store/cache keys: fine enough for every
    /// broadcast frame rate (including 29.97 and 23.976) and stable across
    /// rational re-expressions of the same instant.
    pub fn micros(&self) -> i64 {
        let num = i128::from(self.pts) * i128::from(self.time_base_num) * 1_000_000;
        let den = i128::from(self.time_base_den);
        // Integer division truncates toward zero, matching ffmpeg's av_rescale.
        (num / den) as i64
    }

    /// Inverse of [`MediaTime::micros`] for a given time base.
    pub fn from_micros(micros: i64, time_base_num: i32, time_base_den: i32) -> Option<Self> {
        if time_base_num <= 0 || time_base_den <= 0 {
            return None;
        }
        let num = i128::from(micros) * i128::from(time_base_den);
        let den = i128::from(time_base_num) * 1_000_000;
        let pts = (num / den) as i64;
        Some(Self {
            pts,
            time_base_num,
            time_base_den,
        })
    }
}

/// Stable cache/store key for one matte frame.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FrameKey {
    pub mask_id: String,
    /// Quantized source timestamp (see [`MediaTime::micros`]).
    pub pts_micros: i64,
}

impl FrameKey {
    pub fn new(mask_id: impl Into<String>, time: MediaTime) -> Self {
        Self {
            mask_id: mask_id.into(),
            pts_micros: time.micros(),
        }
    }
}

/// Rational time base expressing container/stream frame timing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RationalTimeBase {
    pub num: u32,
    pub den: u32,
}

impl RationalTimeBase {
    pub const FPS_24: Self = Self { num: 1, den: 24 };
    pub const FPS_25: Self = Self { num: 1, den: 25 };
    pub const FPS_30: Self = Self { num: 1, den: 30 };
    pub const FPS_60: Self = Self { num: 1, den: 60 };
    pub const NTSC_23_976: Self = Self { num: 1001, den: 24000 };
    pub const NTSC_29_97: Self = Self { num: 1001, den: 30000 };

    pub fn to_media_time(&self, pts: i64) -> Option<MediaTime> {
        MediaTime::new(pts, self.num as i32, self.den as i32)
    }
}

/// Unambiguous source frame identity across trims, retimes, reverse playback, and proxy swaps.
/// Directly satisfies Implementation Directive Revision 4.2:
/// (fingerprint, stream_index, pts, time_base, decode_ordinal).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceFrameKey {
    pub fingerprint: String,
    pub stream_index: u32,
    pub pts: i64,
    pub time_base: RationalTimeBase,
    pub decode_ordinal: u64,
}

impl SourceFrameKey {
    pub fn new(
        fingerprint: impl Into<String>,
        stream_index: u32,
        pts: i64,
        time_base: RationalTimeBase,
        decode_ordinal: u64,
    ) -> Self {
        Self {
            fingerprint: fingerprint.into(),
            stream_index,
            pts,
            time_base,
            decode_ordinal,
        }
    }

    /// Legacy / clip identifier alias for source fingerprint.
    pub fn clip_id(&self) -> &str {
        &self.fingerprint
    }

    /// Convert to microsecond timestamp for temporal distance and cache quantization.
    pub fn pts_micros(&self) -> i64 {
        let num = i128::from(self.pts) * i128::from(self.time_base.num) * 1_000_000;
        let den = i128::from(self.time_base.den);
        (num / den) as i64
    }
}
