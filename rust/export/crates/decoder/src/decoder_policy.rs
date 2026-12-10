//! XP-2 / B6 hardware-decoder safety policy.
//!
//! The Intel DXVA (D3D11) H.264 decoder can crash the whole process during
//! teardown (`0xC0000005` in `igd12dxva64.dll`). A native crash inside a
//! third-party driver cannot be caught in-process, so the protection has to
//! operate BEFORE the risky path is entered, on the NEXT launch:
//!
//! ```text
//! clean start (hardware eligible)
//!   -> arm marker file in the app-data directory
//!   -> clean shutdown clears the marker (hardware stays eligible)
//!   -> abnormal termination leaves the marker behind
//!        -> next launch sees the marker, demotes the hardware H.264
//!           decoders to rank NONE before any pipeline is built, and the
//!           software decoder (`avdec_h264`) is selected instead
//!        -> the marker is KEPT, so a demoted machine is not retried every
//!           launch; `OCTAVIUS_HW_DECODE=force-hw` requalifies explicitly
//!           for one session
//! ```
//!
//! Operator override (`OCTAVIUS_HW_DECODE`):
//! - `auto` (default, and any unrecognised value): the marker decides.
//! - `force-sw`: software decoding always; the marker is left untouched.
//! - `force-hw`: hardware decoding always; the marker is ignored for the
//!   decision but re-armed (this session counts as hardware-eligible).
//!
//! The marker only needs to survive PROCESS termination, not power loss:
//! a plain file write is enough for that, and any readable-or-not existing
//! marker still counts as present (fail closed on a corrupt marker).

use std::path::{Path, PathBuf};

/// Environment variable selecting the hardware-decoder policy.
pub const HW_DECODE_ENV: &str = "OCTAVIUS_HW_DECODE";
/// Marker file name inside `<app-data>/octavius/`.
pub const MARKER_FILE: &str = "hw-decode-session.marker";
/// Hardware H.264 decoder elements demoted by the fallback policy.
pub const HARDWARE_H264_DECODERS: &[&str] = &[
    "d3d11h264dec",
    "d3d12h264dec",
    "mfh264dec",
    "dxvah264dec",
];

/// The startup decision: may `decodebin` autoplug a hardware decoder?
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HwDecodeDecision {
    /// Hardware decoding stays eligible (no prior abnormal termination).
    Allowed { reason: String },
    /// Hardware decoders are demoted before any pipeline is built.
    SoftwareFallback { reason: String },
}

impl HwDecodeDecision {
    pub fn hardware_eligible(&self) -> bool {
        matches!(self, Self::Allowed { .. })
    }

    pub fn reason(&self) -> &str {
        match self {
            Self::Allowed { reason } | Self::SoftwareFallback { reason } => reason,
        }
    }

    /// One-line diagnostic summary for logs and AppState.
    pub fn summary(&self) -> String {
        match self {
            Self::Allowed { reason } => format!("hardware-decoding eligible ({reason})"),
            Self::SoftwareFallback { reason } => {
                format!("software-decoder fallback active ({reason})")
            }
        }
    }
}

/// Pure policy resolution: environment override beats the crash marker.
pub fn resolve(env_value: Option<&str>, marker_present: bool) -> HwDecodeDecision {
    let value = env_value.map(str::trim).filter(|v| !v.is_empty());
    match value {
        Some("force-sw" | "software" | "off") => HwDecodeDecision::SoftwareFallback {
            reason: format!("operator override {HW_DECODE_ENV}=force-sw"),
        },
        Some("force-hw" | "hardware" | "on") => HwDecodeDecision::Allowed {
            reason: format!(
                "operator override {HW_DECODE_ENV}=force-hw (crash marker ignored)"
            ),
        },
        Some(other) => auto(other, marker_present),
        None => auto("auto", marker_present),
    }
}

fn auto(mode: &str, marker_present: bool) -> HwDecodeDecision {
    if marker_present {
        HwDecodeDecision::SoftwareFallback {
            reason: format!(
                "prior abnormal termination with hardware decoding armed \
                 (mode={mode}); demoted until {HW_DECODE_ENV}=force-hw"
            ),
        }
    } else {
        HwDecodeDecision::Allowed {
            reason: format!("no crash marker (mode={mode})"),
        }
    }
}

/// `<app-data>/octavius/hw-decode-session.marker`.
pub fn marker_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("octavius").join(MARKER_FILE)
}

/// Any existing marker counts, whatever its content (fail closed).
pub fn marker_present(path: &Path) -> bool {
    path.is_file()
}

/// Resolve the decision for this process from the environment and marker.
pub fn resolve_for_session(app_data_dir: &Path) -> (HwDecodeDecision, PathBuf) {
    let path = marker_path(app_data_dir);
    let env = std::env::var(HW_DECODE_ENV).ok();
    (resolve(env.as_deref(), marker_present(&path)), path)
}

/// Arm the marker for a hardware-eligible session. Returns true when armed;
/// a write failure is reported (returns false) and logged, never hidden.
pub fn arm_marker(path: &Path) -> bool {
    if let Some(parent) = path.parent() {
        if let Err(error) = std::fs::create_dir_all(parent) {
            tracing::warn!(target: "ner_decoder", marker=%path.display(), %error,
                "could not create crash-marker directory; hardware crash detection unavailable");
            return false;
        }
    }
    let body = format!(
        "armed pid={} octavius-hw-decode-marker-v1\n",
        std::process::id()
    );
    match std::fs::write(path, body) {
        Ok(()) => true,
        Err(error) => {
            tracing::warn!(target: "ner_decoder", marker=%path.display(), %error,
                "could not arm hardware-decode crash marker");
            false
        }
    }
}

/// Arm the marker only when this session is hardware-eligible.
pub fn arm_if_eligible(decision: &HwDecodeDecision, path: &Path) -> bool {
    decision.hardware_eligible() && arm_marker(path)
}

/// Clear the marker on a clean shutdown. Only called for sessions that were
/// hardware-eligible: a demoted session keeps its marker so the unsafe path
/// is not retried on every launch.
pub fn clear_marker(path: &Path) {
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            tracing::warn!(target: "ner_decoder", marker=%path.display(), %error,
                "could not clear hardware-decode crash marker");
        }
    }
}

/// Apply a fallback decision to the live GStreamer registry. Must run after
/// `gstreamer::init()` and before any pipeline is built: demoted factories
/// get rank NONE, so `decodebin` autoplug selects the software decoder.
/// An `Allowed` decision changes nothing.
pub fn apply(decision: &HwDecodeDecision) {
    use gstreamer::prelude::PluginFeatureExtManual;
    if decision.hardware_eligible() {
        return;
    }
    for name in HARDWARE_H264_DECODERS {
        match gstreamer::ElementFactory::find(name) {
            Some(factory) => {
                factory.set_rank(gstreamer::Rank::NONE);
                tracing::info!(target: "ner_decoder", decoder=%name,
                    "hardware decoder demoted to rank NONE (software fallback)");
            }
            None => {
                tracing::debug!(target: "ner_decoder", decoder=%name,
                    "hardware decoder not present; nothing to demote");
            }
        }
    }
    if gstreamer::ElementFactory::find("avdec_h264").is_none() {
        tracing::warn!(target: "ner_decoder",
            "fallback active but avdec_h264 is not registered; \
             decodebin may still select another decoder");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_without_marker_allows_hardware() {
        let d = resolve(None, false);
        assert!(d.hardware_eligible());
        assert!(d.reason().contains("no crash marker"));
    }

    #[test]
    fn auto_with_marker_falls_back_to_software() {
        let d = resolve(None, true);
        assert!(!d.hardware_eligible());
        assert!(d.reason().contains("abnormal termination"));
        assert!(d.summary().contains("software-decoder fallback"));
    }

    #[test]
    fn force_sw_overrides_everything() {
        assert!(!resolve(Some("force-sw"), false).hardware_eligible());
        assert!(!resolve(Some("force-sw"), true).hardware_eligible());
        assert!(!resolve(Some(" software "), false).hardware_eligible());
    }

    #[test]
    fn force_hw_requalifies_despite_the_marker() {
        let d = resolve(Some("force-hw"), true);
        assert!(d.hardware_eligible());
        assert!(d.reason().contains("force-hw"));
    }

    #[test]
    fn unrecognised_values_behave_like_auto() {
        assert!(resolve(Some("banana"), false).hardware_eligible());
        assert!(!resolve(Some("banana"), true).hardware_eligible());
        assert!(resolve(Some(""), false).hardware_eligible());
        assert!(resolve(Some("  "), false).hardware_eligible());
    }

    #[test]
    fn marker_lifecycle_and_corrupt_marker_fails_closed() {
        let dir = std::env::temp_dir().join(format!(
            "octavius-hw-marker-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = marker_path(&dir);
        assert!(!marker_present(&path));

        assert!(arm_marker(&path), "arming creates parent dirs and the file");
        assert!(marker_present(&path));

        // Corrupt content still counts as a marker: fail closed.
        std::fs::write(&path, b"\x00not-a-marker").unwrap();
        assert!(marker_present(&path));

        clear_marker(&path);
        assert!(!marker_present(&path));
        clear_marker(&path); // clearing twice is not an error

        // arming is a no-op for a demoted session
        let fallback = resolve(None, true);
        assert!(!arm_if_eligible(&fallback, &path));
        assert!(!marker_present(&path));

        std::fs::remove_dir_all(&dir).ok();
    }
}
