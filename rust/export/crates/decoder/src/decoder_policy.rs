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

use std::fmt;
use std::path::{Path, PathBuf};

/// Environment variable selecting the hardware-decoder policy.
pub const HW_DECODE_ENV: &str = "OCTAVIUS_HW_DECODE";
/// Marker file name inside `<app-data>/octavius/`.
pub const MARKER_FILE: &str = "hw-decode-session.marker";

/// Software H.264 decoders the fallback policy is allowed to leave enabled.
///
/// This is an ALLOWLIST of proven software decoders, not an exhaustive list of
/// hardware ones: every other registered factory that can decode H.264 is
/// demoted, so a new hardware variant (`...device1dec`, NVDEC, QSV, Media
/// Foundation, VA-API, VideoToolbox, ...) is covered the day the runtime adds
/// it. A factory only counts when its pad templates really accept H.264.
pub const SOFTWARE_H264_DECODERS: &[&str] = &["avdec_h264", "openh264dec"];

/// Failure to enforce the software-decoder fallback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecoderPolicyError {
    message: String,
}

impl DecoderPolicyError {
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for DecoderPolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for DecoderPolicyError {}

/// One registered element factory, reduced to the facts the fallback policy
/// needs. Pure data so the plan is testable without initialising GStreamer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactoryFacts {
    pub name: String,
    /// GStreamer classification, e.g. `Codec/Decoder/Video/Hardware`.
    pub klass: String,
    /// The factory has a sink pad template that accepts `video/x-h264` and is
    /// classified as a video decoder.
    pub decodes_h264: bool,
    /// The factory's current rank is `NONE`.
    pub rank_none: bool,
}

/// The demotion decision for the current registry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DemotionPlan {
    /// Every H.264 decoder that must be demoted (all but trusted software).
    pub demote: Vec<String>,
    /// H.264 decoders left enabled because they are trusted software.
    pub software_kept: Vec<String>,
    /// Demoted factories whose own metadata says `Hardware` (diagnostics).
    pub hardware_classified: Vec<String>,
    /// At least one trusted software decoder is registered and active.
    pub software_usable: bool,
}

/// Observable outcome of enforcing the policy on the live registry.
///
/// `demoted_factories` is every H.264 decoder that was demoted (all but the
/// trusted software ones), and `permitted_software_factories` is what remains
/// selectable. Tests assert this complete set instead of re-deriving it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DecoderPolicyResult {
    pub demoted_factories: Vec<String>,
    pub permitted_software_factories: Vec<String>,
}

/// True when the metadata marks the factory as a hardware codec.
pub fn klass_is_hardware(klass: &str) -> bool {
    klass
        .split('/')
        .any(|part| part.trim().eq_ignore_ascii_case("Hardware"))
}

/// True when the name is an explicitly trusted software H.264 decoder.
pub fn is_trusted_software_decoder(name: &str) -> bool {
    SOFTWARE_H264_DECODERS.contains(&name)
}

/// Decide what to demote. Fail closed: anything that can decode H.264 and is
/// not an explicitly trusted software decoder is demoted, whether or not its
/// klass string admits to being hardware.
pub fn plan_demotions(factories: &[FactoryFacts]) -> DemotionPlan {
    let mut plan = DemotionPlan::default();
    for factory in factories {
        if !factory.decodes_h264 {
            continue;
        }
        if is_trusted_software_decoder(&factory.name) {
            plan.software_kept.push(factory.name.clone());
            if !factory.rank_none {
                plan.software_usable = true;
            }
            continue;
        }
        if klass_is_hardware(&factory.klass) {
            plan.hardware_classified.push(factory.name.clone());
        }
        plan.demote.push(factory.name.clone());
    }
    plan
}

/// Explicit refusal when the fallback has no software decoder to fall back to.
pub fn require_software_decoder(plan: &DemotionPlan) -> Result<(), DecoderPolicyError> {
    if plan.software_usable {
        return Ok(());
    }
    Err(DecoderPolicyError {
        message: format!(
            "software-decoder fallback is active but no usable software H.264 decoder \
             is registered (expected one of {SOFTWARE_H264_DECODERS:?} with rank above \
             NONE); refusing to leave hardware decoding selectable"
        ),
    })
}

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

/// Parse the PID from an existing marker body (`armed pid=<N> ...`).
pub fn parse_marker_pid(path: &Path) -> Option<u32> {
    let text = std::fs::read_to_string(path).ok()?;
    for tok in text.split_whitespace() {
        if let Some(rest) = tok.strip_prefix("pid=") {
            if let Ok(pid) = rest.parse::<u32>() {
                return Some(pid);
            }
        }
    }
    None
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

/// True when the factory is a video decoder whose sink pad accepts H.264.
///
/// Generic bin/decoder elements (`decodebin`, `uridecodebin`, ...) have ANY
/// sink caps, which trivially intersect H.264. They are excluded by also
/// requiring that the sink cannot take raw video: a real H.264 decoder
/// consumes compressed H.264, never already-decoded `video/x-raw`.
fn factory_decodes_h264(factory: &gstreamer::ElementFactory) -> bool {
    let is_video_decoder = factory
        .klass()
        .split('/')
        .any(|part| part.trim().eq_ignore_ascii_case("Decoder"));
    if !is_video_decoder {
        return false;
    }
    let h264: gstreamer::Caps = gstreamer::Caps::builder("video/x-h264").build();
    let raw: gstreamer::Caps = gstreamer::Caps::builder("video/x-raw").build();
    factory.static_pad_templates().iter().any(|template| {
        template.direction() == gstreamer::PadDirection::Sink
            && template.caps().can_intersect(&h264)
            && !template.caps().can_intersect(&raw)
    })
}

/// Snapshot every registered element factory as pure facts.
fn registered_factory_facts() -> Vec<FactoryFacts> {
    use gstreamer::prelude::*;
    let registry = gstreamer::Registry::get();
    registry
        .features(gstreamer::ElementFactory::static_type())
        .into_iter()
        .filter_map(|feature| feature.downcast::<gstreamer::ElementFactory>().ok())
        .map(|factory| FactoryFacts {
            name: factory.name().to_string(),
            klass: factory.klass().to_string(),
            decodes_h264: factory_decodes_h264(&factory),
            rank_none: factory.rank() == gstreamer::Rank::NONE,
        })
        .collect()
}

/// Apply a fallback decision to the live GStreamer registry. Must run after
/// `gstreamer::init()` and before any pipeline is built: every H.264 decoder
/// that is not a trusted software decoder gets rank NONE, so `decodebin`
/// autoplug cannot select a hardware variant. An `Allowed` decision changes
/// nothing.
///
/// Returns an explicit error (after demoting everything it can) when the
/// fallback is active but no usable software H.264 decoder exists: silently
/// proceeding would re-enable the unsafe hardware path.
pub fn apply(
    decision: &HwDecodeDecision,
) -> Result<DecoderPolicyResult, DecoderPolicyError> {
    use gstreamer::prelude::PluginFeatureExtManual;
    if decision.hardware_eligible() {
        return Ok(DecoderPolicyResult::default());
    }
    let facts = registered_factory_facts();
    let plan = plan_demotions(&facts);
    for name in &plan.demote {
        if let Some(factory) = gstreamer::ElementFactory::find(name) {
            factory.set_rank(gstreamer::Rank::NONE);
            let klass = factory.klass();
            tracing::info!(
                target: "ner_decoder",
                decoder = %name,
                klass = %klass,
                hardware_metadata = klass_is_hardware(klass),
                "H.264 decoder demoted to rank NONE (software fallback)"
            );
        }
    }
    for name in &plan.software_kept {
        tracing::info!(target: "ner_decoder", decoder = %name,
            "software H.264 decoder kept enabled");
    }
    require_software_decoder(&plan)?;
    Ok(DecoderPolicyResult {
        demoted_factories: plan.demote,
        permitted_software_factories: plan.software_kept,
    })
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

    fn facts(name: &str, klass: &str, decodes_h264: bool, rank_none: bool) -> FactoryFacts {
        FactoryFacts {
            name: name.to_string(),
            klass: klass.to_string(),
            decodes_h264,
            rank_none,
        }
    }

    /// Real bundled-runtime metadata (gst-inspect, 2026-12-20): every hardware
    /// H.264 decoder - including the device1 variants the old list missed -
    /// reports `.../Hardware`, and the software ones do not.
    #[test]
    fn every_hardware_variant_is_demoted_including_device1_and_nvdec() {
        let registry = vec![
            facts("d3d12h264device1dec", "Codec/Decoder/Video/Hardware", true, false),
            facts("d3d11h264device1dec", "Codec/Decoder/Video/Hardware", true, false),
            facts("d3d12h264dec", "Codec/Decoder/Video/Hardware", true, false),
            facts("d3d11h264dec", "Codec/Decoder/Video/Hardware", true, false),
            facts("nvh264dec", "Codec/Decoder/Video/Hardware", true, false),
            facts("qsvh264dec", "Codec/Decoder/Video/Hardware", true, false),
            facts("mfh264dec", "Codec/Decoder/Video/Hardware", true, false),
            facts("avdec_h264", "Codec/Decoder/Video", true, false),
            facts("openh264dec", "Decoder/Video", true, false),
            facts("h264parse", "Codec/Parser/Converter/Video", false, false),
        ];
        let plan = plan_demotions(&registry);
        for hardware in [
            "d3d12h264device1dec",
            "d3d11h264device1dec",
            "d3d12h264dec",
            "d3d11h264dec",
            "nvh264dec",
            "qsvh264dec",
            "mfh264dec",
        ] {
            assert!(plan.demote.iter().any(|name| name == hardware), "{hardware} must be demoted");
            assert!(
                plan.hardware_classified.iter().any(|name| name == hardware),
                "{hardware} metadata must classify as hardware"
            );
        }
        assert_eq!(plan.software_kept, vec!["avdec_h264", "openh264dec"]);
        assert!(plan.software_usable);
        assert!(!plan.demote.iter().any(|name| name == "h264parse"));
        assert!(require_software_decoder(&plan).is_ok());
    }

    /// A future hardware factory with misleading metadata is still demoted:
    /// the rule is "trusted software or demote", not "klass says Hardware".
    #[test]
    fn unknown_h264_decoder_is_demoted_even_without_hardware_metadata() {
        let registry = vec![
            facts("futureh264dec", "Codec/Decoder/Video", true, false),
            facts("avdec_h264", "Codec/Decoder/Video", true, false),
        ];
        let plan = plan_demotions(&registry);
        assert_eq!(plan.demote, vec!["futureh264dec"]);
        assert!(plan.hardware_classified.is_empty());
    }

    #[test]
    fn fallback_without_software_decoder_is_an_explicit_error() {
        let registry = vec![
            facts("d3d12h264device1dec", "Codec/Decoder/Video/Hardware", true, false),
            facts("nvh264dec", "Codec/Decoder/Video/Hardware", true, false),
        ];
        let plan = plan_demotions(&registry);
        assert!(!plan.software_usable);
        let error = require_software_decoder(&plan).unwrap_err();
        assert!(error.message().contains("no usable software H.264 decoder"));
        assert!(error.message().contains("avdec_h264"));
    }

    #[test]
    fn software_decoder_at_rank_none_does_not_count_as_usable() {
        let registry = vec![facts("avdec_h264", "Codec/Decoder/Video", true, true)];
        let plan = plan_demotions(&registry);
        assert!(!plan.software_usable);
        assert!(require_software_decoder(&plan).is_err());
    }

    #[test]
    fn klass_hardware_detection_is_segment_aware() {
        assert!(klass_is_hardware("Codec/Decoder/Video/Hardware"));
        assert!(!klass_is_hardware("Codec/Decoder/Video"));
        assert!(!klass_is_hardware("Codec/Decoder/Video/HardwareAccelerated"));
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
