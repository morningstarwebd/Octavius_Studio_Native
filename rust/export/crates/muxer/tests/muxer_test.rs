use ner_encoder::EncodedChunk;
use ner_muxer::{find_ffprobe, Mp4Muxer};

#[test]
fn test_muxer_produces_mp4_from_frames() {
    let width = 32u32;
    let height = 32u32;
    let fps = 10u32;
    let frame_count = 30; // 3 seconds at 10fps

    // Generate solid red frames
    let frames: Vec<EncodedChunk> = (0..frame_count)
        .map(|i| {
            let rgba = vec![255u8, 0, 0, 255].repeat((width * height) as usize);
            EncodedChunk {
                rgba,
                width,
                height,
                pts: i,
            }
        })
        .collect();

    let output_dir = std::env::temp_dir().join("ner_muxer_test");
    std::fs::create_dir_all(&output_dir).unwrap();
    let output_path = output_dir.join("test_output.mp4");

    // Clean up any previous test output
    let _ = std::fs::remove_file(&output_path);

    let muxer = Mp4Muxer::new(width, height, fps);
    let result = muxer.mux(
        &frames,
        None, // No audio
        0,
        0,
        output_path.to_str().unwrap(),
        None, // No cancel token
    );

    assert!(result.is_ok(), "Muxer failed: {:?}", result.err());

    // Verify file exists and is non-empty
    let metadata = std::fs::metadata(&output_path).expect("Output file not found");
    assert!(metadata.len() > 0, "Output file is empty");
    assert!(
        metadata.len() > 1000,
        "Output file too small for valid MP4: {} bytes",
        metadata.len()
    );

    println!("PASS: Muxer produced MP4: {} bytes", metadata.len());

    // Verify with ffprobe
    let ffprobe_path = find_ffprobe().expect("ffprobe not found");
    let probe = std::process::Command::new(&ffprobe_path)
        .arg("-v")
        .arg("quiet")
        .arg("-print_format")
        .arg("json")
        .arg("-show_format")
        .arg("-show_streams")
        .arg(output_path.to_str().unwrap())
        .output();

    if let Ok(output) = probe {
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            stdout.contains("codec_type") && stdout.contains("video"),
            "No video stream found in MP4"
        );
        assert!(
            stdout.contains("width") && stdout.contains("32"),
            "Width mismatch in MP4"
        );
        assert!(
            stdout.contains("height") && stdout.contains("32"),
            "Height mismatch in MP4"
        );
        println!("PASS: ffprobe confirms valid MP4 with correct dimensions");
    }

    // Cleanup
    let _ = std::fs::remove_file(&output_path);
    let _ = std::fs::remove_dir(&output_dir);
}

#[test]
fn test_muxer_with_audio() {
    let width = 16u32;
    let height = 16u32;
    let fps = 10u32;

    let frames: Vec<EncodedChunk> = (0..10)
        .map(|i| EncodedChunk {
            rgba: vec![0u8, 255, 0, 255].repeat((width * height) as usize),
            width,
            height,
            pts: i,
        })
        .collect();

    // Generate 1 second of 440Hz sine wave
    let sample_rate = 44100u32;
    let samples: Vec<f32> = (0..sample_rate)
        .map(|i| {
            (2.0 * std::f64::consts::PI * 440.0 * i as f64 / sample_rate as f64).sin() as f32 * 0.5
        })
        .collect();

    let output_dir = std::env::temp_dir().join("ner_muxer_test_audio");
    std::fs::create_dir_all(&output_dir).unwrap();
    let output_path = output_dir.join("test_audio.mp4");

    let _ = std::fs::remove_file(&output_path);

    let muxer = Mp4Muxer::new(width, height, fps);
    let result = muxer.mux(
        &frames,
        Some(&samples),
        sample_rate,
        2,
        output_path.to_str().unwrap(),
        None,
    );

    assert!(
        result.is_ok(),
        "Muxer with audio failed: {:?}",
        result.err()
    );

    let metadata = std::fs::metadata(&output_path).expect("Output file not found");
    assert!(metadata.len() > 0, "Output file is empty");

    // Verify audio stream exists
    let ffprobe_path = find_ffprobe().expect("ffprobe not found");
    let probe = std::process::Command::new(&ffprobe_path)
        .arg("-v")
        .arg("quiet")
        .arg("-print_format")
        .arg("json")
        .arg("-show_streams")
        .arg(output_path.to_str().unwrap())
        .output();

    if let Ok(output) = probe {
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            stdout.contains("codec_type") && stdout.contains("audio"),
            "No audio stream found"
        );
        println!(
            "PASS: Muxer produced MP4 with audio: {} bytes",
            metadata.len()
        );
    }

    let _ = std::fs::remove_file(&output_path);
    let _ = std::fs::remove_dir(&output_dir);
}

#[test]
fn test_muxer_atomic_write() {
    let width = 8u32;
    let height = 8u32;

    let frames: Vec<EncodedChunk> = vec![EncodedChunk {
        rgba: vec![0u8, 0, 255, 255].repeat((width * height) as usize),
        width,
        height,
        pts: 0,
    }];

    let output_dir = std::env::temp_dir().join("ner_muxer_atomic");
    std::fs::create_dir_all(&output_dir).unwrap();
    let output_path = output_dir.join("atomic_test.mp4");
    let tmp_path = output_path.with_extension("mp4.tmp");

    let _ = std::fs::remove_file(&output_path);
    let _ = std::fs::remove_file(&tmp_path);

    let muxer = Mp4Muxer::new(width, height, 10);
    let _ = muxer.mux(&frames, None, 0, 0, output_path.to_str().unwrap(), None);

    // After successful mux, tmp file should NOT exist (renamed to final)
    assert!(
        !tmp_path.exists(),
        "Temp file should be cleaned up after atomic rename"
    );
    assert!(output_path.exists(), "Final output file should exist");

    println!("PASS: Atomic write completed (no .tmp file left behind)");

    let _ = std::fs::remove_file(&output_path);
    let _ = std::fs::remove_dir(&output_dir);
}

fn probe_sample_aspect_ratio(path: &std::path::Path) -> String {
    let ffprobe_path = find_ffprobe().expect("ffprobe not found");
    let output = std::process::Command::new(&ffprobe_path)
        .arg("-v")
        .arg("quiet")
        .arg("-print_format")
        .arg("json")
        .arg("-show_streams")
        .arg(path)
        .output()
        .expect("ffprobe spawn");
    let value: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("ffprobe json");
    // ffprobe omits the key entirely for square SAR; absence means 1:1.
    value["streams"][0]["sample_aspect_ratio"]
        .as_str()
        .unwrap_or("1:1")
        .to_string()
}

/// D9: a non-square pixel aspect is signalled in the container (SAR);
/// square canonicalizes away so historical command lines are unchanged.
#[test]
fn test_muxer_signals_pixel_aspect_sar_d9() {
    let (width, height) = (64u32, 64u32);
    let frames: Vec<EncodedChunk> = (0..3)
        .map(|i| EncodedChunk {
            rgba: vec![255u8, 0, 0, 255].repeat((width * height) as usize),
            width,
            height,
            pts: i,
        })
        .collect();
    let output_dir = std::env::temp_dir().join("ner_muxer_sar_d9");
    std::fs::create_dir_all(&output_dir).unwrap();

    let par_path = output_dir.join("par.mp4");
    let _ = std::fs::remove_file(&par_path);
    Mp4Muxer::new(width, height, 10)
        .with_pixel_aspect(16, 18)
        .mux(&frames, None, 0, 0, par_path.to_str().unwrap(), None)
        .expect("SAR mux must succeed");
    assert_eq!(probe_sample_aspect_ratio(&par_path), "8:9");

    let square_path = output_dir.join("square.mp4");
    let _ = std::fs::remove_file(&square_path);
    Mp4Muxer::new(width, height, 10)
        .with_pixel_aspect(2, 2)
        .mux(&frames, None, 0, 0, square_path.to_str().unwrap(), None)
        .expect("square mux must succeed");
    assert_ne!(probe_sample_aspect_ratio(&square_path), "8:9");

    let _ = std::fs::remove_file(&par_path);
    let _ = std::fs::remove_file(&square_path);
    let _ = std::fs::remove_dir(&output_dir);
}
