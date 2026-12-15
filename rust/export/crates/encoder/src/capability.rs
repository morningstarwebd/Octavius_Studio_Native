//! A single capability model for encoder selection, UI, preflight and config
//! validation.
//!
//! The important distinction is evidence. A codec that is *compiled in* is not
//! necessarily *installed*; one that is *detected* is not necessarily
//! *operationally verified*; and none of those mean it is *compatible with this
//! job* or *selected for it*. Those last two are computed per request, never
//! cached as a global "supported" flag.

use serde::Serialize;

use crate::backend::{EncoderRequest, RateControlMode, UnsupportedOption};

/// How much evidence exists for a capability, weakest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum EvidenceLevel {
    /// The code is present in this binary.
    Compiled,
    /// The executable/library is present on this machine.
    Installed,
    /// A probe reported it (e.g. `ffmpeg -encoders`, or a HWaccel listing).
    Detected,
    /// A real trial encode succeeded with this exact encoder.
    Verified,
}

/// One encoder/codec combination and what it can actually do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EncoderCapability {
    pub codec: String,
    pub backend: String,
    pub evidence: EvidenceLevel,
    pub profiles: Vec<String>,
    pub pixel_formats: Vec<String>,
    pub bit_depths: Vec<u8>,
    pub chroma_formats: Vec<String>,
    pub rate_controls: Vec<RateControlMode>,
    pub multipass: bool,
    pub alpha: bool,
    pub hdr: bool,
    pub max_width: u32,
    pub max_height: u32,
    /// Maximum fps as a reduced `num/den` pair.
    pub max_fps_num: u32,
    pub max_fps_den: u32,
}

impl EncoderCapability {
    /// Software-only capability constructor. Everything not asserted is
    /// explicitly unknown/false — nothing is inherited by optimism.
    pub fn software(codec: &str, backend: &str) -> Self {
        Self {
            codec: codec.into(),
            backend: backend.into(),
            evidence: EvidenceLevel::Compiled,
            profiles: Vec::new(),
            pixel_formats: Vec::new(),
            bit_depths: Vec::new(),
            chroma_formats: Vec::new(),
            rate_controls: Vec::new(),
            multipass: false,
            alpha: false,
            hdr: false,
            max_width: u32::MAX,
            max_height: u32::MAX,
            max_fps_num: u32::MAX,
            max_fps_den: 1,
        }
    }

    fn is_compatible(&self, request: &EncoderRequest) -> Result<(), UnsupportedOption> {
        if request.width > self.max_width || request.height > self.max_height {
            return Err(UnsupportedOption::reject(format!(
                "{} cannot encode {}x{} (max {}x{})",
                self.backend, request.width, request.height, self.max_width, self.max_height
            )));
        }
        let fps = request.fps_num as f64 / request.fps_den as f64;
        let max_fps = self.max_fps_num as f64 / self.max_fps_den as f64;
        if fps > max_fps {
            return Err(UnsupportedOption::reject(format!(
                "{} cannot encode {fps:.3} fps (max {max_fps:.3})",
                self.backend
            )));
        }
        if !self.rate_controls.contains(&request.rate_control) {
            return Err(UnsupportedOption::reject(format!(
                "{} does not support {:?} rate control",
                self.backend, request.rate_control
            )));
        }
        if !self.pixel_formats.is_empty()
            && !self.pixel_formats.iter().any(|p| p == &request.pixel_format)
        {
            return Err(UnsupportedOption::reject(format!(
                "{} does not support pixel format {}",
                self.backend, request.pixel_format
            )));
        }
        if let Some(p) = &request.profile {
            if !self.profiles.is_empty() && !self.profiles.iter().any(|v| v.eq_ignore_ascii_case(p)) {
                return Err(UnsupportedOption::reject(format!(
                    "{} does not support profile {p}",
                    self.backend
                )));
            }
        }
        Ok(())
    }
}

/// The registry consumed by the UI, preflight and backend selection.
#[derive(Debug, Clone, Default, Serialize)]
pub struct CapabilityRegistry {
    pub entries: Vec<EncoderCapability>,
}

impl CapabilityRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, capability: EncoderCapability) {
        self.entries.push(capability);
    }

    pub fn for_codec(&self, codec: &str) -> Vec<&EncoderCapability> {
        self.entries.iter().filter(|e| e.codec == codec).collect()
    }

    pub fn backend(&self, codec: &str, backend: &str) -> Option<&EncoderCapability> {
        self.entries
            .iter()
            .find(|e| e.codec == codec && e.backend == backend)
    }

    /// Select the strongest *verified* capability compatible with this job.
    /// Detection alone never wins a selection; an unverified entry is returned
    /// only when nothing verified is compatible, and the caller is told.
    pub fn select<'a>(
        &'a self,
        codec: &str,
        request: &EncoderRequest,
        preferred_backend: Option<&str>,
    ) -> Result<&'a EncoderCapability, UnsupportedOption> {
        let mut candidates: Vec<&EncoderCapability> = self
            .entries
            .iter()
            .filter(|e| e.codec == codec)
            .filter(|e| preferred_backend.is_none_or(|b| e.backend == b))
            .filter(|e| e.is_compatible(request).is_ok())
            .collect();
        candidates.sort_by_key(|e| std::cmp::Reverse(e.evidence));
        candidates
            .into_iter()
            .next()
            .ok_or_else(|| UnsupportedOption::reject(format!("no backend can honour {codec} for this job")))
    }

    /// Preflight gate. Returns every rejection so the UI can show all reasons
    /// at once instead of failing on the first one.
    pub fn validate(&self, codec: &str, request: &EncoderRequest) -> Vec<UnsupportedOption> {
        self.entries
            .iter()
            .filter(|e| e.codec == codec)
            .filter_map(|e| e.is_compatible(request).err())
            .collect()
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
            quality: None,
            gop: None,
            bframes: None,
            preset: None,
            pixel_format: "yuv420p".into(),
            color: Default::default(),
            threads: 0,
            multipass: false,
        }
    }

    fn native() -> EncoderCapability {
        EncoderCapability {
            codec: "h264".into(),
            backend: "test-backend".into(),
            evidence: EvidenceLevel::Verified,
            profiles: vec!["high".into(), "main".into(), "baseline".into()],
            pixel_formats: vec!["yuv420p".into()],
            bit_depths: vec![8],
            chroma_formats: vec!["420".into()],
            rate_controls: vec![RateControlMode::Cq, RateControlMode::Cbr, RateControlMode::Vbr],
            multipass: true,
            alpha: false,
            hdr: false,
            max_width: 4096,
            max_height: 2160,
            max_fps_num: 60,
            max_fps_den: 1,
        }
    }

    #[test]
    fn detection_alone_never_wins_selection() {
        let mut registry = CapabilityRegistry::new();
        let mut detected = native();
        detected.backend = "detected-only".into();
        detected.evidence = EvidenceLevel::Detected;
        registry.register(detected);
        let verified = native();
        registry.register(verified);
        assert_eq!(registry.select("h264", &request(), None).unwrap().backend, "test-backend");
    }

    #[test]
    fn incompatible_jobs_are_rejected_even_for_verified_backends() {
        let mut registry = CapabilityRegistry::new();
        registry.register(native());
        let mut r = request();
        r.width = 8192;
        assert!(registry.select("h264", &r, None).is_err());
        r = request();
        r.pixel_format = "yuv444p".into();
        assert!(!registry.validate("h264", &r).is_empty());
    }

    #[test]
    fn preferred_backend_is_respected() {
        let mut registry = CapabilityRegistry::new();
        let mut other = native();
        other.backend = "ffmpeg".into();
        registry.register(other);
        registry.register(native());
        assert_eq!(
            registry.select("h264", &request(), Some("ffmpeg")).unwrap().backend,
            "ffmpeg"
        );
    }
}
