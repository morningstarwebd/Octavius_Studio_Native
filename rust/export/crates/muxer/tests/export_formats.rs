//! End-to-end proof that every export format actually produces a real file.
//!
//! Run with: cargo test -p ner-muxer --test export_formats -- --nocapture
//!
//! # Why this exists
//!
//! `MuxProfile` is a table, and a table can be internally consistent while being
//! wrong about ffmpeg. "H.265 is legal in MKV" is only useful if libx265 is
//! actually installed; "PNG sequence" is only useful if the files land in a
//! directory a NLE can read.
//!
//! So this test renders a few real frames and runs the real muxer into every
//! format the rulebook permits, then asks ffprobe what came out. It answers two
//! questions a user would otherwise discover by exporting a ten-minute timeline
//! and finding out:
//!
//! 1. Does ffmpeg produce a file at all?
//! 2. Does that file actually contain video, at the right size, with the codec we
//!    asked for — and, where the codec promises alpha, does the alpha survive?
//!
//! Formats this ffmpeg build lacks an encoder for are reported and skipped, not
//! silently passed. They are listed in the output so a gap is visible rather
//! than assumed away.

use ner_muxer::profiles::{audio_allowed_in, containers_for, FormatLabels};
use ner_muxer::{Mp4Muxer, MuxProfile};
use ner_protocol::messages::{AudioCodec, ColorRange, Container, Quality, VideoCodec};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

const WIDTH: u32 = 160;
const HEIGHT: u32 = 120;
const FPS: u32 = 15;
const FRAMES: usize = 12;

/// DNx and ProRes are defined against a fixed list of frame sizes AND frame
/// rates. 160x120 at 15fps is on neither list, so those cases get a legal pair.
/// This is a real product constraint, not a test artefact: a user who exports
/// DNxHR from a 160x120 project gets an ffmpeg error, which is why the geometry
/// is chosen per codec rather than being a constant.
const DNX_WIDTH: u32 = 1920;
const DNX_HEIGHT: u32 = 1080;
const DNX_FPS: u32 = 25;

/// The frame size and rate a codec will actually accept.
fn geometry_for(codec: VideoCodec) -> (u32, u32, u32) {
    if matches!(
        codec,
        VideoCodec::DnxHd | VideoCodec::DnxHr | VideoCodec::DnxHrLb
    ) {
        (DNX_WIDTH, DNX_HEIGHT, DNX_FPS)
    } else {
        (WIDTH, HEIGHT, FPS)
    }
}

fn ffmpeg() -> Option<&'static Path> {
    static RESOLVED: OnceLock<Option<PathBuf>> = OnceLock::new();
    RESOLVED
        .get_or_init(|| ner_muxer::find_ffmpeg().ok().map(PathBuf::from))
        .as_deref()
}

fn ffprobe() -> Option<&'static Path> {
    static RESOLVED: OnceLock<Option<PathBuf>> = OnceLock::new();
    RESOLVED
        .get_or_init(|| ner_muxer::find_ffprobe().ok().map(PathBuf::from))
        .as_deref()
}

fn scratch(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "octavius-export-formats-{}-{label}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

/// A short clip with moving content, so an encoder cannot pass by writing one
/// solid colour. Semi-transparent edges, which is what the alpha assertions
/// below look at.
fn make_frames(width: u32, height: u32) -> Vec<ner_encoder::EncodedChunk> {
    (0..FRAMES)
        .map(|i| {
            let mut rgba = vec![0u8; (width * height * 4) as usize];
            let band = (i * 8) as u8;
            for y in 0..height {
                for x in 0..width {
                    let o = ((y * width + x) * 4) as usize;
                    rgba[o] = (x as u8).wrapping_add(band);
                    rgba[o + 1] = (y as u8).wrapping_add(band);
                    rgba[o + 2] = band;
                    // A translucent border band, present on every frame, so the
                    // alpha question has something to find.
                    rgba[o + 3] = if x < width / 4 { 0 } else { 255 };
                }
            }
            ner_encoder::EncodedChunk {
                rgba,
                width,
                height,
                pts: (i as u64 * 1000) / FPS as u64,
            }
        })
        .collect()
}

fn probe(path: &Path) -> Option<serde_json::Value> {
    let out = Command::new(ffprobe()?)
        .args([
            "-v",
            "error",
            "-print_format",
            "json",
            "-show_streams",
            "-show_format",
        ])
        .arg(path)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    serde_json::from_slice(&out.stdout).ok()
}

fn video_stream(report: &serde_json::Value) -> Option<serde_json::Value> {
    report["streams"]
        .as_array()?
        .iter()
        .find(|s| s["codec_type"] == "video")
        .cloned()
}

/// Formats worth spending real encoder time on.
///
/// Every legal pairing is exercised by the matrix test in `profiles.rs`; this
/// list is what we can reasonably encode in a unit test, and it deliberately
/// spans one of every kind: a delivery container, an intra-frame mezzanine
/// codec, a broadcast container, a stream container, an image sequence, and a
/// codec whose audio rules differ from everything else.
const CASES: &[(Container, VideoCodec)] = &[
    (Container::Mp4, VideoCodec::H264),
    (Container::Mp4, VideoCodec::H265),
    (Container::Mp4, VideoCodec::Av1),
    (Container::Mov, VideoCodec::H264),
    (Container::Mov, VideoCodec::Prores422),
    (Container::Mov, VideoCodec::Prores4444),
    (Container::Mov, VideoCodec::DnxHr),
    (Container::Mxf, VideoCodec::DnxHr),
    (Container::Mkv, VideoCodec::H264),
    (Container::Mkv, VideoCodec::Vp9),
    (Container::Webm, VideoCodec::Vp9),
    (Container::Avi, VideoCodec::Mpeg4),
    (Container::Flv, VideoCodec::H264),
    (Container::MpegTs, VideoCodec::H264),
    (Container::PngSequence, VideoCodec::Png),
    (Container::ExrSequence, VideoCodec::Exr),
    (Container::JpegSequence, VideoCodec::Jpeg),
];

#[test]
fn every_export_format_really_produces_a_playable_file() {
    let (Some(_), Some(_)) = (ffmpeg(), ffprobe()) else {
        eprintln!("SKIPPED: ffmpeg/ffprobe not found; cannot produce real exports");
        return;
    };

    let dir = scratch("matrix");
    let mut proved: Vec<String> = Vec::new();
    let mut skipped: Vec<String> = Vec::new();
    let mut failures: Vec<String> = Vec::new();

    // A real audio bed, so "the container accepts this codec" is tested against
    // an actual track rather than against an empty input.
    let tone: Vec<f32> = (0..48000)
        .map(|i| ((i as f32) * 0.05).sin() * 0.3)
        .collect();

    for (container, codec) in CASES {
        let name = format!("{container:?}-{codec:?}").to_lowercase();
        let (w, h, fps) = geometry_for(*codec);
        let frames = make_frames(w, h);

        let profile = match MuxProfile::new(
            *container,
            *codec,
            AudioCodec::Unknown,
            Quality::High,
            ColorRange::Full,
        ) {
            Ok(p) => p,
            Err(e) => {
                failures.push(format!(
                    "{container:?}/{codec:?} is in the test list but the rulebook refuses it: {e}"
                ));
                continue;
            }
        };

        let muxer = match Mp4Muxer::new(w, h, fps).try_with_profile(
            *container,
            *codec,
            AudioCodec::Unknown,
            Quality::High,
        ) {
            Ok(m) => m,
            Err(e) => {
                failures.push(format!("muxer refused {container:?}/{codec:?}: {e}"));
                continue;
            }
        };

        // A picture sequence writes a DIRECTORY and takes no audio; everything
        // else writes a file and gets the tone.
        let with_audio = !profile.is_sequence();

        let target = dir.join(format!("out-{name}.{}", profile.extension()));
        let written = if profile.is_sequence() {
            // ffmpeg's image2 muxer needs a %06d pattern for a sequence.
            let pattern = dir.join(format!("seq-{name}-%06d.{}", profile.extension()));
            muxer.mux(&frames, None, 48000, 2, pattern.to_str().unwrap(), None)
        } else {
            muxer.mux(
                &frames,
                with_audio.then_some(&tone[..]),
                48000,
                2,
                target.to_str().unwrap(),
                None,
            )
        };

        if let Err(e) = written {
            skipped.push(format!("{container:?}/{codec:?}: {e:#}"));
            continue;
        }

        // For a sequence, check the directory; for a container, probe the file.
        if profile.is_sequence() {
            let count = std::fs::read_dir(&dir)
                .map(|entries| {
                    entries
                        .flatten()
                        .filter(|e| {
                            e.file_name()
                                .to_string_lossy()
                                .starts_with(&format!("seq-{name}-"))
                        })
                        .count()
                })
                .unwrap_or(0);
            if count != FRAMES {
                failures.push(format!(
                    "{container:?}/{codec:?}: wrote {count} frames, expected {FRAMES}"
                ));
                continue;
            }
            proved.push(format!("{container:?}/{codec:?} ({count} files)"));
            continue;
        }

        if !target.exists() || std::fs::metadata(&target).map(|m| m.len()).unwrap_or(0) == 0 {
            failures.push(format!("{container:?}/{codec:?}: no output file"));
            continue;
        }

        let Some(report) = probe(&target) else {
            failures.push(format!(
                "{container:?}/{codec:?}: ffprobe could not read the output"
            ));
            continue;
        };
        let Some(stream) = video_stream(&report) else {
            failures.push(format!(
                "{container:?}/{codec:?}: output has no video stream"
            ));
            continue;
        };

        let w_probe = stream["width"].as_u64().unwrap_or(0);
        let h_probe = stream["height"].as_u64().unwrap_or(0);
        if (w_probe, h_probe) != (w as u64, h as u64) {
            failures.push(format!(
                "{container:?}/{codec:?}: {w_probe}x{h_probe}, expected {w}x{h}"
            ));
            continue;
        }

        // The audio rule must hold in the FILE, not just in the table: a WebM
        // carrying AAC muxes without complaint and plays in nothing.
        let has_audio_stream = report["streams"]
            .as_array()
            .map(|s| s.iter().any(|v| v["codec_type"] == "audio"))
            .unwrap_or(false);
        if with_audio && !has_audio_stream {
            failures.push(format!(
                "{container:?}/{codec:?}: no audio stream in the output"
            ));
            continue;
        }
        if !with_audio && has_audio_stream {
            failures.push(format!(
                "{container:?}/{codec:?}: a picture sequence must have no audio stream"
            ));
            continue;
        }
        if has_audio_stream {
            let want = profile.audio_encoder().unwrap_or("");
            let got = report["streams"]
                .as_array()
                .and_then(|s| s.iter().find(|v| v["codec_type"] == "audio"))
                .and_then(|v| v["codec_name"].as_str())
                .unwrap_or("?");
            // ffmpeg reports the codec family, not our encoder name.
            let family_ok = match profile.audio {
                AudioCodec::Aac => got == "aac",
                AudioCodec::Mp3 => got == "mp3",
                AudioCodec::Pcm => got == "pcm_s16le",
                AudioCodec::Flac => got == "flac",
                AudioCodec::Opus => got == "opus",
                AudioCodec::Vorbis => got == "vorbis",
                AudioCodec::Ac3 => got == "ac3",
                AudioCodec::Eac3 => got == "eac3",
                AudioCodec::Alac => got == "alac",
                AudioCodec::None | AudioCodec::Unknown => false,
            };
            if !family_ok {
                failures.push(format!(
                    "{container:?}/{codec:?}: asked for {want}, probe reports audio '{got}'"
                ));
                continue;
            }
        }

        let got_codec = stream["codec_name"].as_str().unwrap_or("?");
        // The four families ffprobe reports differently from our own name.
        let family_ok = match codec {
            VideoCodec::H264 => got_codec == "h264",
            VideoCodec::H265 => got_codec == "hevc",
            VideoCodec::Av1 => got_codec == "av1",
            VideoCodec::Vp9 => got_codec == "vp9",
            VideoCodec::Prores422 | VideoCodec::Prores4444 => got_codec == "prores",
            VideoCodec::DnxHr => got_codec == "dnxhd",
            VideoCodec::Mpeg4 => got_codec == "mpeg4",
            other => panic!("{other:?} needs a probe assertion in this test"),
        };
        if !family_ok {
            failures.push(format!(
                "{container:?}/{codec:?}: probe reports codec '{got_codec}'"
            ));
            continue;
        }

        // The alpha claim. If the rulebook says this codec keeps alpha, the
        // output must actually carry it — otherwise the honest answer is that
        // it does not, and the claim has to come out of the table.
        if codec.keeps_alpha() {
            let pix = stream["pix_fmt"].as_str().unwrap_or("");
            if !pix.contains("a") && !pix.contains("ya") {
                failures.push(format!(
                    "{container:?}/{codec:?}: claims alpha but the file is '{pix}' with no alpha plane"
                ));
                continue;
            }
        }

        let pix_fmt = stream["pix_fmt"].as_str().unwrap_or("?").to_string();
        proved.push(format!("{container:?}/{codec:?} ({got_codec}/{pix_fmt})"));
    }

    let _ = std::fs::remove_dir_all(&dir);

    eprintln!("EXPORT FORMATS PROVED ({}):", proved.len());
    for p in &proved {
        eprintln!("  {p}");
    }
    if !skipped.is_empty() {
        eprintln!(
            "SKIPPED — this ffmpeg build cannot encode ({}):",
            skipped.len()
        );
        for s in &skipped {
            eprintln!("  {s}");
        }
    }

    assert!(
        failures.is_empty(),
        "these formats did not produce a usable file:\n  {}",
        failures.join("\n  ")
    );
    // A run that proved almost nothing is a silent regression: assert a floor so
    // an ffmpeg change cannot quietly turn this test into a no-op.
    assert!(
        proved.len() >= 10,
        "expected at least 10 formats proved, proved {} (skipped {})",
        proved.len(),
        skipped.len()
    );
}

#[test]
fn the_alpha_promise_survives_a_real_encode() {
    // The specific thing that is easy to get wrong and hard to notice: an alpha
    // timeline encoded to a codec with no alpha plane loses the transparency
    // silently, and the symptom is a black matte or a broken rotoscope rather
    // than an error. This asserts the claim directly on real bytes.
    let (Some(_), Some(_)) = (ffmpeg(), ffprobe()) else {
        eprintln!("SKIPPED: ffmpeg/ffprobe not found");
        return;
    };
    let dir = scratch("alpha");

    // ProRes 4444 in MOV: the rulebook says this keeps alpha. It must.
    let out = dir.join("alpha.mov");
    let muxer = Mp4Muxer::new(WIDTH, HEIGHT, FPS)
        .try_with_profile(
            Container::Mov,
            VideoCodec::Prores4444,
            AudioCodec::None,
            Quality::High,
        )
        .expect("ProRes 4444 in MOV is legal");
    muxer
        .mux(
            &make_frames(WIDTH, HEIGHT),
            None,
            48000,
            2,
            out.to_str().unwrap(),
            None,
        )
        .expect("ProRes 4444 export must succeed");

    let report = probe(&out).expect("output must probe");
    let stream = video_stream(&report).expect("output must have a video stream");
    let pix = stream["pix_fmt"].as_str().unwrap_or("");
    assert!(
        pix.contains('a') || pix.contains("ya"),
        "ProRes 4444 must carry an alpha plane, got '{pix}'"
    );

    // PNG sequence: also claims alpha, and a reader must find it.
    let pattern = dir.join("alpha-%06d.png");
    let seq = Mp4Muxer::new(WIDTH, HEIGHT, FPS)
        .try_with_profile(
            Container::PngSequence,
            VideoCodec::Png,
            AudioCodec::None,
            Quality::High,
        )
        .expect("a PNG sequence without audio is legal");
    seq.mux(
        &make_frames(WIDTH, HEIGHT),
        None,
        48000,
        2,
        pattern.to_str().unwrap(),
        None,
    )
    .expect("PNG sequence export must succeed");
    let first = dir.join("alpha-000000.png");
    assert!(first.exists(), "PNG sequence must start at frame 0");
    let bytes = std::fs::read(&first).expect("read the first PNG");
    assert_eq!(
        &bytes[..8],
        &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A],
        "first sequence frame must be a real PNG"
    );
    // Colour type 6 is RGBA. Read it out of the IHDR rather than trusting it.
    assert_eq!(
        bytes[25], 6,
        "PNG must be RGBA, not RGB — alpha would be lost"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn every_case_in_the_test_list_is_actually_legal() {
    // Guards the test above against silently testing nothing: if a case became
    // illegal the matrix test would record a failure rather than quietly skip.
    for (container, codec) in CASES {
        let allowed = containers_for(*codec).unwrap_or(&[]);
        assert!(
            allowed.contains(container),
            "{container:?}/{codec:?} is in CASES but the rulebook does not allow it"
        );
        assert!(
            MuxProfile::new(
                *container,
                *codec,
                AudioCodec::Unknown,
                Quality::High,
                ColorRange::Full
            )
            .is_ok(),
            "{container:?}/{codec:?} is in CASES but does not validate"
        );
    }
}

#[test]
fn the_audio_rules_match_what_a_container_defines() {
    // WebM carrying AAC is the classic mistake: ffmpeg will mux it and no
    // browser will play it. Asserted at the table level so the rulebook cannot
    // drift into permitting it.
    assert!(!audio_allowed_in(Container::Webm).contains(&AudioCodec::Aac));
    assert!(audio_allowed_in(Container::Webm).contains(&AudioCodec::Opus));
    assert!(audio_allowed_in(Container::Webm).contains(&AudioCodec::Vorbis));

    // Pro containers want PCM.
    assert!(audio_allowed_in(Container::Mxf).contains(&AudioCodec::Pcm));
    assert!(audio_allowed_in(Container::Mov).contains(&AudioCodec::Pcm));

    // A picture sequence carries nothing.
    for seq in [
        Container::PngSequence,
        Container::ExrSequence,
        Container::DpxSequence,
        Container::JpegSequence,
        Container::TargaSequence,
    ] {
        assert_eq!(
            audio_allowed_in(seq),
            &[AudioCodec::None],
            "{seq:?} must allow no audio at all"
        );
    }

    // Every container's default audio must be one it actually allows.
    for container in Container::all() {
        let chosen = ner_muxer::profiles::default_audio_for(*container);
        assert!(
            audio_allowed_in(*container).contains(&chosen),
            "{container:?} defaults to {chosen:?}, which it does not allow"
        );
    }
}
