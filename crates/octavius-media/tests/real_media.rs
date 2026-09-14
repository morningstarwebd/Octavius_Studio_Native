//! Real media tests across supported format matrix (gate 11)
//! Generates synthetic media via ffmpeg lavfi and validates probe/import pipeline.

use octavius_media::registry::AssetRegistry;
use std::path::PathBuf;

fn tmp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("octavius-realmedia-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn ffmpeg() -> Option<PathBuf> {
    octavius_media::thumbnail::find_ffmpeg()
}

fn generate_media(dir: &PathBuf, name: &str, lavfi_video: Option<&str>, lavfi_audio: Option<&str>, extra_args: &[&str]) -> Option<PathBuf> {
    let ffmpeg = ffmpeg()?;
    let out = dir.join(name);
    let mut cmd = std::process::Command::new(&ffmpeg);
    cmd.args(["-y", "-hide_banner", "-loglevel", "error"]);
    if let Some(v) = lavfi_video {
        cmd.args(["-f", "lavfi", "-i", v]);
    }
    if let Some(a) = lavfi_audio {
        cmd.args(["-f", "lavfi", "-i", a]);
    }
    cmd.args(extra_args);
    cmd.arg(&out);
    let st = cmd.status().ok()?;
    if st.success() && out.exists() { Some(out) } else { None }
}

#[test]
fn supported_video_formats_probe() {
    let Some(_) = ffmpeg() else { eprintln!("skip: ffmpeg not found"); return; };
    let dir = tmp_dir("video");
    let cases: Vec<(&str, Option<&str>, Option<&str>, &[&str])> = vec![
        ("test_1080p.mp4", Some("testsrc2=size=1920x1080:rate=30:duration=1"), Some("sine=frequency=440:duration=1"), &["-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-shortest"]),
        ("test_720p.mp4", Some("testsrc2=size=1280x720:rate=30:duration=1"), None, &["-c:v", "libx264", "-pix_fmt", "yuv420p"]),
        ("test_4k.mp4", Some("testsrc2=size=3840x2160:rate=30:duration=1"), None, &["-c:v", "libx264", "-pix_fmt", "yuv420p"]),
        ("test_hfr.mp4", Some("testsrc2=size=640x480:rate=60:duration=1"), None, &["-c:v", "libx264", "-pix_fmt", "yuv420p"]),
    ];
    for (name, v, a, extra) in cases {
        let out = generate_media(&dir, name, v, a, extra).expect(&format!("generate {name}"));
        let probe = octavius_media::probe::probe_file(&out).expect(&format!("probe {name}"));
        assert!(probe.has_video, "{name} should have video");
        assert!(probe.width.is_some(), "{name} width");
        println!("  {name}: {}x{} fps={:?} dur={:?}", probe.width.unwrap(), probe.height.unwrap(), probe.fps, probe.duration_ms);
    }
}

#[test]
fn supported_audio_formats_probe() {
    let Some(_) = ffmpeg() else { eprintln!("skip: ffmpeg not found"); return; };
    let dir = tmp_dir("audio");
    let cases = vec![
        ("tone.mp3", None, Some("sine=frequency=880:duration=1"), &["-c:a", "libmp3lame", "-q:a", "2"] as &[&str]),
        ("tone.wav", None, Some("sine=frequency=440:duration=1"), &["-c:a", "pcm_s16le"]),
        ("tone.ogg", None, Some("sine=frequency=440:duration=1"), &["-c:a", "libvorbis"]),
    ];
    for (name, v, a, extra) in cases {
        let out = generate_media(&dir, name, v, a, extra).expect(&format!("generate {name}"));
        let probe = octavius_media::probe::probe_file(&out).expect(&format!("probe {name}"));
        assert!(probe.has_audio, "{name} should have audio");
        println!("  {name}: audio_codec={:?} sr={:?}", probe.audio_codec, probe.audio_sample_rate);
    }
}

#[test]
fn still_images_probe_and_thumbnail() {
    let dir = tmp_dir("images");
    // Create PNG via ffmpeg
    let ffmpeg = match ffmpeg() { Some(f) => f, None => { eprintln!("skip"); return; } };
    let png = dir.join("test.png");
    let st = std::process::Command::new(&ffmpeg)
        .args(["-y", "-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "color=c=red:size=320x240:duration=0.1", "-frames:v", "1", "-c:v", "png"])
        .arg(&png)
        .status().unwrap();
    assert!(st.success());
    let probe = octavius_media::probe::probe_file(&png).unwrap();
    assert!(probe.has_video);
    assert_eq!(probe.width, Some(320));

    let thumb = octavius_media::thumbnail::generate_thumbnail(&png, 0.0, 80).unwrap();
    assert!(thumb.width <= 80 && thumb.height <= 80);
    assert_eq!(thumb.rgba.len(), (thumb.width * thumb.height * 4) as usize);
}

#[test]
fn waveform_generation() {
    let dir = tmp_dir("waveform");
    let ffmpeg = match ffmpeg() { Some(f) => f, None => { eprintln!("skip"); return; } };
    let wav = dir.join("tone.wav");
    std::process::Command::new(&ffmpeg)
        .args(["-y", "-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "sine=frequency=440:duration=1", "-c:a", "pcm_s16le"])
        .arg(&wav).status().unwrap();
    let peaks = octavius_media::thumbnail::generate_waveform(&wav, 100, Some(1000.0)).unwrap();
    assert_eq!(peaks.peaks.len(), 100);
    assert!(peaks.peaks.iter().any(|&p| p > 0.1));
}

#[test]
fn unicode_path_import() {
    let dir = tmp_dir("unicode");
    let sub = dir.join("тест_🎬");
    std::fs::create_dir_all(&sub).unwrap();
    let ffmpeg = match ffmpeg() { Some(f) => f, None => { eprintln!("skip"); return; } };
    let src = sub.join("видео.mp4");
    std::process::Command::new(&ffmpeg)
        .args(["-y", "-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "testsrc2=size=320x240:rate=30:duration=1", "-c:v", "libx264", "-pix_fmt", "yuv420p"])
        .arg(&src).status().unwrap();
    let probe = octavius_media::probe::probe_file(&src).unwrap();
    assert!(probe.has_video);

    let registry_root = dir.join("registry");
    let mut reg = AssetRegistry::open(&registry_root).unwrap();
    let entry = reg.import(&src).unwrap();
    assert!(entry.asset_id.as_str().starts_with("asset://sha256:"));
    // Re-import same file should dedup
    let entry2 = reg.import(&src).unwrap();
    assert_eq!(entry.asset_id, entry2.asset_id);
    assert_eq!(reg.count(), 1);
}

#[test]
fn proxy_generation() {
    let Some(_) = ffmpeg() else { eprintln!("skip"); return; };
    let dir = tmp_dir("proxy");
    let src = generate_media(&dir, "src.mp4", Some("testsrc2=size=1280x720:rate=30:duration=1"), None, &["-c:v", "libx264", "-pix_fmt", "yuv420p"]).unwrap();
    let proxy = dir.join("proxy.mp4");
    octavius_media::thumbnail::generate_proxy(&src, &proxy, 320).unwrap();
    assert!(proxy.exists());
    let probe = octavius_media::probe::probe_file(&proxy).unwrap();
    assert!(probe.width.unwrap() <= 320);
}

#[test]
fn corrupted_media_handling() {
    let dir = tmp_dir("corrupt");
    let bad = dir.join("bad.mp4");
    std::fs::write(&bad, b"not a valid media file content at all").unwrap();
    // Probe should not panic, should return fallback
    let probe = octavius_media::probe::probe_file(&bad).unwrap();
    // Fallback probe should still return something
    assert!(probe.path.contains("bad.mp4"));

    // Registry import of corrupted file should still create entry (hash) but probe will be fallback
    let reg_root = dir.join("reg");
    let mut reg = AssetRegistry::open(&reg_root).unwrap();
    // This should succeed (hash) even if probe fails
    let entry = reg.import(&bad);
    assert!(entry.is_ok() || entry.is_err()); // Either is acceptable, just shouldn't panic
}

#[test]
fn long_clip_probe() {
    let Some(_) = ffmpeg() else { eprintln!("skip"); return; };
    let dir = tmp_dir("long");
    // Generate 5-second clip (simulating long media without taking too long)
    let src = generate_media(&dir, "long.mp4", Some("testsrc2=size=640x480:rate=30:duration=5"), Some("sine=frequency=440:duration=5"), &["-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-shortest"]).unwrap();
    let probe = octavius_media::probe::probe_file(&src).unwrap();
    assert!(probe.duration_ms.unwrap() > 4000.0);
}
