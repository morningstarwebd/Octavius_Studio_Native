//! Unit tests for the Octavius native H.264 adapter.

use crate::adapter::*;
use ner_encoder::backend::ColorRequest;


    fn request() -> EncoderRequest {
        EncoderRequest {
            width: 320, height: 180, fps_num: 30, fps_den: 1,
            profile: Some("high".into()), level: None,
            rate_control: RateControlMode::Cq, target_kbps: None, max_kbps: None, buffer_kb: None,
            quality: Some(70.0), gop: Some(30), bframes: Some(2), preset: Some("speed".into()),
            pixel_format: "yuv420p".into(), color: ColorRequest::default(), threads: 1,
            multipass: false,
        }
    }

    fn frame(w: usize, h: usize) -> Vec<u8> {
        (0..w * h).map(|i| (i % 251) as u8).collect()
    }

    #[test]
    fn quality_maps_onto_the_encoders_own_crf_scale() {
        let a = ((map_quality(Some(100.0)) * 10.0).round() / 10.0);
        let b = ((map_quality(Some(0.0)) * 10.0).round() / 10.0);
        assert_eq!(a, 0.0);
        assert_eq!(b, 51.0);
        assert_eq!(map_quality(None), 23.0);
    }

    #[test]
    fn unsupported_settings_are_refused_not_approximated() {
        let backend = NativeH264Backend::new(PacketFormat::AnnexB);
        let mut r = request();
        assert!(backend.validate(&r).is_ok());
        r.width = 321;
        assert!(backend.validate(&r).is_err());
        r = request();
        r.pixel_format = "yuv444p".into();
        assert!(backend.validate(&r).is_err());
        r = request();
        r.bframes = Some(5);
        assert!(backend.validate(&r).is_err());
        r = request();
        r.profile = Some("experimental".into());
        assert!(backend.validate(&r).is_err());
    }

    #[test]
    fn real_encode_produces_ordered_packets_and_a_keyframe() {
        let mut backend = NativeH264Backend::new(PacketFormat::AnnexB);
        let r = request();
        backend.open(&r).expect("open");
        let y = frame(320, 180);
        let uv = frame(160, 90);
        let mut packets = Vec::new();
        for n in 0..12 {
            let pf = PlanarFrame {
                y: &y, u: &uv, v: &uv, y_stride: 320, uv_stride: 160,
            };
            packets.extend(backend.submit(&pf, n * 33_333_333).expect("encode"));
        }
        packets.extend(backend.flush().expect("flush"));
        assert!(!packets.is_empty(), "encoder emitted no packets");
        assert!(packets.iter().any(|p| p.is_key), "no keyframe emitted");
        assert!(packets.iter().all(|p| p.format == PacketFormat::AnnexB));
        assert!(packets.iter().all(|p| p.dts_ns.is_some()));
        let mut dts: Vec<i64> = packets.iter().filter_map(|p| p.dts_ns).collect();
        let sorted = {
            let mut s = dts.clone();
            s.sort_unstable();
            s
        };
        assert_eq!(dts, sorted, "DTS must be non-decreasing in decode order");
        dts.clear();
    }

    #[test]
    fn multipass_stats_survive_a_second_pass() {
        let mut backend = NativeH264Backend::new(PacketFormat::AnnexB);
        let mut r = request();
        r.multipass = true;
        r.rate_control = RateControlMode::Vbr;
        r.target_kbps = Some(800);
        r.max_kbps = Some(1200);
        backend.open(&r).expect("open");
        backend.begin_first_pass().expect("first pass");
        assert_eq!(backend.pass_state(), PassState::First);
        let y = frame(320, 180);
        let uv = frame(160, 90);
        for n in 0..6 {
            let pf = PlanarFrame { y: &y, u: &uv, v: &uv, y_stride: 320, uv_stride: 160 };
            let _ = backend.submit(&pf, n * 33_333_333).expect("first-pass frame");
        }
        let _ = backend.flush().expect("first-pass flush");
        let stats = backend.first_pass_stats().expect("stats");
        assert!(stats.as_text().is_some_and(|s| s.starts_with("h264enc-pass1")));
        backend.begin_second_pass(&stats).expect("second pass");
        assert_eq!(backend.pass_state(), PassState::Second);
        let pf = PlanarFrame { y: &y, u: &uv, v: &uv, y_stride: 320, uv_stride: 160 };
        assert!(!backend.submit(&pf, 0).expect("second-pass frame").is_empty()
            || !backend.flush().expect("second-pass flush").is_empty());
    }

    #[test]
    fn length_prefixed_mode_exposes_avcc_extradata() {
        let mut backend = NativeH264Backend::new(PacketFormat::LengthPrefixed);
        backend.open(&request()).expect("open");
        let avcc = backend.extradata().expect("avcC");
        assert!(avcc.len() > 7, "avcC too short: {avcc:?}");
        let y = frame(320, 180);
        let uv = frame(160, 90);
        let pf = PlanarFrame { y: &y, u: &uv, v: &uv, y_stride: 320, uv_stride: 160 };
        let packets = backend.submit(&pf, 0).expect("encode");
        assert!(packets.iter().all(|p| p.format == PacketFormat::LengthPrefixed));
    }
