//! Native-backend verification and unified capability registration.
//! Split from `capabilities.rs` to keep that module within the line limit.

use super::CapabilitiesSnapshot;

/// Trial-encode one 64x64 picture. Any failure means the native backend is not
/// offered as verified; the caller keeps FFmpeg as the default.
fn verify_native_h264() -> bool {
    use ner_encoder::backend::{
        ColorRequest, EncoderRequest, PacketFormat, RateControlMode, VideoEncoderBackend,
    };
    let request = EncoderRequest {
        width: 64,
        height: 64,
        fps_num: 30,
        fps_den: 1,
        profile: None,
        level: None,
        rate_control: RateControlMode::Cq,
        target_kbps: None,
        max_kbps: None,
        buffer_kb: None,
        quality: Some(70.0),
        gop: Some(16),
        bframes: Some(0),
        preset: Some("speed".into()),
        pixel_format: "yuv420p".into(),
        color: ColorRequest::default(),
        threads: 1,
        multipass: false,
    };
    let mut backend = ner_h264_backend::NativeH264Backend::new(PacketFormat::AnnexB);
    if backend.open(&request).is_err() {
        return false;
    }
    let y = vec![128u8; 64 * 64];
    let uv = vec![128u8; 32 * 32];
    let frame = ner_encoder::backend::PlanarFrame {
        y: &y,
        u: &uv,
        v: &uv,
        y_stride: 64,
        uv_stride: 32,
    };
    let mut packets = match backend.submit(&frame, 0) {
        Ok(p) => p,
        Err(_) => return false,
    };
    packets.extend(backend.flush().unwrap_or_default());
    !packets.is_empty() && packets.iter().any(|p| p.is_key)
}

/// Register FFmpeg-detected and native-compiled backends into the one registry.
pub(crate) fn register_backends(out: &mut CapabilitiesSnapshot) {
    // One registry: FFmpeg is `Verified` only where a real encoder is present,
    // the native codec is `Compiled` until a build-local trial encode promotes
    // it. Evidence level is data, not a hardcoded menu branch.
    let mut registry = ner_encoder::capability::CapabilityRegistry::new();
    for (codec, encoder) in &out.video_encoders {
        let mut entry = ner_encoder::capability::EncoderCapability::software(
            codec,
            &format!("ffmpeg:{encoder}"),
        );
        entry.evidence = ner_encoder::capability::EvidenceLevel::Detected;
        entry.profiles = Vec::new(); // ffmpeg owns its accepted profile list
        entry.pixel_formats = vec!["yuv420p".into(), "yuv422p".into(), "yuv444p".into()];
        entry.rate_controls = vec![
            ner_encoder::backend::RateControlMode::Cq,
            ner_encoder::backend::RateControlMode::Cbr,
            ner_encoder::backend::RateControlMode::Vbr,
        ];
        registry.register(entry);
    }
    // A native encoder is only "verified" after an actual one-frame encode in
    // THIS build - being compiled in is not evidence of correct output.
    let mut native = ner_h264_backend::native_capability();
    if verify_native_h264() {
        native.evidence = ner_encoder::capability::EvidenceLevel::Verified;
    }
    registry.register(native);
    out.encoders = registry.entries;
}
