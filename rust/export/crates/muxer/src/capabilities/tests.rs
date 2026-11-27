//! Unit tests for the capability snapshot.

use crate::capabilities::*;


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
