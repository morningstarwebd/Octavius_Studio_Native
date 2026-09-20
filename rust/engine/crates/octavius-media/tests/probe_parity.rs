//! Native side of the media-metadata parity check.
//!
//! Probes the SAME file the web script probes (`verify/parity/media/clip.mp4`)
//! and writes `probe-native.json` for field-for-field comparison against
//! `probe-web.json` (web = mediainfo.js + canonical mapper).

use octavius_media::media_probe::probe_file;
use std::path::{Path, PathBuf};

fn parity_dir() -> PathBuf {
    std::env::var("PARITY_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../verify/parity"))
}

#[test]
fn probe_the_parity_media_file_and_dump_metadata() {
    let dir = parity_dir();
    let file = dir.join("media").join("clip.mp4");
    if !file.exists() {
        eprintln!(
            "SKIP probe_parity: {} missing (generate it with ffmpeg)",
            file.display()
        );
        return;
    }

    let probe = probe_file(&file).expect("ffprobe must succeed on the parity clip");
    let json = serde_json::json!({
        "durationMs": probe.duration_ms,
        "width": probe.width,
        "height": probe.height,
        "fps": probe.fps,
        "sampleRate": probe.sample_rate,
        "channels": probe.channels,
    });
    std::fs::write(
        dir.join("probe-native.json"),
        serde_json::to_string_pretty(&json).unwrap(),
    )
    .expect("write probe-native.json");
    println!("native probe: {json}");
}
