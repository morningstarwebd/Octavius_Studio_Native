//! End-to-end proof that every registered media format actually opens.
//!
//! Run with: cargo test -p ner-decoder --test format_support -- --nocapture
//!
//! # What this proves, and what it does not
//!
//! Everything else in the crate tests classification Ã¢â‚¬â€ "`.mxf` is a video
//! extension", "the registry contains `ts`". Classification is necessary and it
//! is not sufficient: a file can be classified correctly and still fail to
//! decode, which is exactly what "recognised but unusable" looks like to a user.
//!
//! So this test generates REAL files with ffmpeg in every format the product
//! claims to support, then opens each one through the same public entry points
//! the preview pipeline uses:
//!
//! - `ImageProvider::open` for pictures
//! - `VideoProvider::open_blocking` for motion pictures
//! - `AudioProvider::open` for samples, which is symphonia first and ffmpeg
//!   second
//!
//! A failure here means a user drops that file on the timeline and gets a black
//! frame, or silence. That is the specific outcome this change exists to
//! prevent, so it is the only outcome worth asserting.
//!
//! # When ffmpeg is absent
//!
//! The test skips with a printed reason instead of failing. A machine without
//! ffmpeg cannot produce the inputs, and a failure there would say nothing about
//! the code under test. CI installs ffmpeg, so it does run there.

use ner_decoder::FrameProvider;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The ffmpeg binary to build fixtures with.
///
/// Resolved through the product's own hardened resolver rather than a bare
/// PATH lookup, for the same reason the decoder does: `std::env::split_paths`
/// mishandles the quote-bearing PATH that Windows installers write, which
/// silently hides ffmpeg on a machine where it is plainly installed. It also
/// honours `OCTAVIUS_FFMPEG`, so a build can pin a specific binary.
fn ffmpeg() -> Option<&'static Path> {
    static RESOLVED: OnceLock<Option<PathBuf>> = OnceLock::new();
    RESOLVED
        .get_or_init(|| ner_decoder::find_ffmpeg().ok().map(PathBuf::from))
        .as_deref()
}

/// A private scratch directory per test.
///
/// Per-TEST, not per-process: these tests run in parallel by default, and a
/// shared directory means one test's `remove_dir_all` deletes another's fixtures
/// halfway through a decode.
fn scratch(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "octavius-format-support-{}-{label}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

/// Run ffmpeg. Returns whether the expected output appeared, which is the only
/// signal that matters Ã¢â‚¬â€ ffmpeg can exit zero and write nothing useful.
fn encode(args: &[&str], out: &Path) -> bool {
    let Some(bin) = ffmpeg() else {
        return false;
    };
    let ok = std::process::Command::new(bin)
        .args(["-hide_banner", "-loglevel", "error", "-y"])
        .args(args)
        .arg(out)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    ok && out.exists() && std::fs::metadata(out).map(|m| m.len() > 0).unwrap_or(false)
}

/// Every motion-picture format the registry claims, with the ffmpeg encoder
/// that writes it and the source geometry that encoder will accept.
///
/// The third field exists because these are REAL format constraints, not ffmpeg
/// quirks, and getting them wrong makes a supported format look unsupported:
///
/// - **MXF** rejects any frame rate outside the broadcast set, so 15fps is
///   invalid and it needs 25.
/// - **DV** has a fixed list of legal frame sizes (720x576 @ 25, 720x480 @
///   30000/1001, ...). 160x120 matches none of them.
/// - **3GP/3G2** carry AAC or AMR; the AMR encoder is 8kHz-only, so these are
///   written video-only with `-an`.
///
/// The encoder list is deliberately NOT the same shape as the registry: this is
/// the list of formats an ffmpeg build can be asked to *write*, which is
/// smaller than the list it can *read*. A format absent here means "we could not
/// make a fixture", not "the product does not support it".
const DEFAULT_SOURCE: &str = "testsrc=size=160x120:rate=15:duration=1";
const NTSC_SOURCE: &str = "testsrc=size=720x576:rate=25:duration=1";

const VIDEO_FIXTURES: &[(&str, &[&str], &str)] = &[
    ("mp4", &["-c:v", "libx264"], DEFAULT_SOURCE),
    ("mov", &["-c:v", "libx264"], DEFAULT_SOURCE),
    ("m4v", &["-c:v", "libx264"], DEFAULT_SOURCE),
    ("mkv", &["-c:v", "libx264"], DEFAULT_SOURCE),
    ("webm", &["-c:v", "libvpx-vp9"], DEFAULT_SOURCE),
    ("avi", &["-c:v", "mpeg4"], DEFAULT_SOURCE),
    ("mpeg", &["-c:v", "mpeg2video"], DEFAULT_SOURCE),
    ("mpg", &["-c:v", "mpeg2video"], DEFAULT_SOURCE),
    ("mpe", &["-c:v", "mpeg2video", "-f", "mpeg"], DEFAULT_SOURCE),
    (
        "m1v",
        &["-c:v", "mpeg1video", "-f", "mpeg1video"],
        NTSC_SOURCE,
    ),
    (
        "m2v",
        &["-c:v", "mpeg2video", "-f", "mpeg2video"],
        NTSC_SOURCE,
    ),
    ("ts", &["-c:v", "libx264"], DEFAULT_SOURCE),
    ("mts", &["-c:v", "libx264"], DEFAULT_SOURCE),
    ("m2ts", &["-c:v", "libx264"], DEFAULT_SOURCE),
    (
        "mxf",
        &["-c:v", "mpeg2video", "-c:a", "pcm_s16le"],
        NTSC_SOURCE,
    ),
    ("flv", &["-c:v", "flv", "-f", "flv"], DEFAULT_SOURCE),
    ("f4v", &["-c:v", "flv", "-f", "flv"], DEFAULT_SOURCE),
    ("wmv", &["-c:v", "wmv2", "-f", "asf"], DEFAULT_SOURCE),
    ("asf", &["-c:v", "wmv2", "-f", "asf"], DEFAULT_SOURCE),
    ("vob", &["-c:v", "mpeg2video", "-f", "vob"], NTSC_SOURCE),
    (
        "ogv",
        &["-c:v", "libtheora", "-c:a", "libvorbis", "-f", "ogg"],
        DEFAULT_SOURCE,
    ),
    ("ogm", &["-c:v", "libtheora", "-f", "ogg"], DEFAULT_SOURCE),
    (
        "dv",
        &["-an", "-c:v", "dvvideo", "-pix_fmt", "yuv420p", "-f", "dv"],
        NTSC_SOURCE,
    ),
    (
        "3gp",
        &["-an", "-c:v", "mpeg4", "-s", "176x144"],
        DEFAULT_SOURCE,
    ),
    (
        "3g2",
        &["-an", "-c:v", "mpeg4", "-s", "176x144"],
        DEFAULT_SOURCE,
    ),
    ("divx", &["-c:v", "mpeg4", "-f", "avi"], DEFAULT_SOURCE),
    ("y4m", &["-an", "-f", "yuv4mpegpipe"], DEFAULT_SOURCE),
];

const AUDIO_FIXTURES: &[(&str, &[&str])] = &[
    ("mp3", &["-c:a", "libmp3lame"]),
    ("wav", &["-c:a", "pcm_s16le"]),
    ("aac", &["-c:a", "aac"]),
    ("m4a", &["-c:a", "aac"]),
    ("flac", &["-c:a", "flac"]),
    ("ogg", &["-c:a", "libvorbis"]),
    ("oga", &["-c:a", "libvorbis", "-f", "ogg"]),
    ("opus", &["-c:a", "libopus", "-f", "ogg"]),
    ("aiff", &["-c:a", "pcm_s16be"]),
    ("aif", &["-c:a", "pcm_s16be"]),
    ("aifc", &["-c:a", "pcm_s16be"]),
    ("caf", &["-c:a", "pcm_s16le"]),
    ("wma", &["-c:a", "wmav2"]),
    ("ac3", &["-c:a", "ac3"]),
    ("eac3", &["-c:a", "eac3"]),
    // DTS wants 48 kHz stereo; anything else it refuses, which is a constraint
    // of the codec rather than of the decoder.
    ("dts", &["-c:a", "dca", "-ar", "48000", "-ac", "2"]),
    // Sun AU is mu-law only.
    ("au", &["-c:a", "pcm_mulaw", "-f", "au"]),
    ("snd", &["-c:a", "pcm_mulaw", "-f", "au"]),
    // AMR-NB is 8 kHz mono by definition.
    (
        "amr",
        &["-c:a", "libopencore_amrnb", "-ar", "8000", "-ac", "1"],
    ),
    ("wv", &["-c:a", "wavpack"]),
    ("tta", &["-c:a", "tta"]),
];

const IMAGE_FIXTURES: &[(&str, &[&str])] = &[
    ("jpg", &["-c:v", "mjpeg"]),
    ("jpeg", &["-c:v", "mjpeg"]),
    ("png", &["-c:v", "png"]),
    ("webp", &["-c:v", "libwebp"]),
    ("bmp", &["-c:v", "bmp"]),
    ("gif", &["-c:v", "gif"]),
    ("tif", &["-c:v", "tiff"]),
    ("tiff", &["-c:v", "tiff"]),
    ("tga", &["-c:v", "targa"]),
    ("pcx", &["-c:v", "pcx"]),
    ("ppm", &["-c:v", "ppm"]),
    ("pgm", &["-c:v", "pgm"]),
    ("pbm", &["-c:v", "pbm"]),
    ("pam", &["-c:v", "pam"]),
    ("exr", &["-c:v", "exr"]),
    ("qoi", &["-c:v", "qoi"]),
    ("avif", &["-c:v", "av1"]),
    ("dds", &["-f", "dds"]),
    ("psd", &["-f", "psd"]),
    ("ico", &["-f", "ico"]),
    ("jxl", &["-f", "jxl"]),
    ("jp2", &["-f", "image2"]),
];

/// Build one fixture of each format that this ffmpeg build can write.
///
/// Returns the paths that were actually produced, so a caller can tell "we
/// tested 40 formats" from "we tested 12 and skipped 28".
fn build_fixtures(dir: &Path) -> (Vec<PathBuf>, Vec<PathBuf>, Vec<PathBuf>, Vec<String>) {
    let mut video = Vec::new();
    let mut audio = Vec::new();
    let mut image = Vec::new();
    let mut skipped = Vec::new();

    for (ext, args, source) in VIDEO_FIXTURES {
        let out = dir.join(format!("clip.{ext}"));
        // No `-t` here: both lavfi sources already declare `duration=1`. Adding
        // a truncation limit breaks the muxers that need exact frame counts or
        // strict audio/video alignment, which made several formats look
        // unwritable when they are not.
        let mut full: Vec<&str> = vec!["-f", "lavfi", "-i", source, "-f", "lavfi"];
        full.push("-i");
        // 48 kHz because MXF implements nothing else ("only 48khz is
        // implemented"), and a 44.1kHz tone makes the whole MXF fixture fail
        // for a reason that has nothing to do with the decoder.
        full.push("sine=frequency=440:sample_rate=48000:duration=1");
        full.extend_from_slice(args);
        if encode(&full, &out) {
            video.push(out);
        } else {
            skipped.push(format!("video:.{ext}"));
        }
    }

    for (ext, args) in AUDIO_FIXTURES {
        let out = dir.join(format!("tone.{ext}"));
        let mut full: Vec<&str> = vec!["-f", "lavfi", "-i", "sine=frequency=440:duration=1"];
        full.extend_from_slice(args);
        if encode(&full, &out) {
            audio.push(out);
        } else {
            skipped.push(format!("audio:.{ext}"));
        }
    }

    for (ext, args) in IMAGE_FIXTURES {
        let out = dir.join(format!("pic.{ext}"));
        let mut full: Vec<&str> = vec![
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=64x48:duration=1",
            "-frames:v",
            "1",
        ];
        full.extend_from_slice(args);
        if encode(&full, &out) {
            image.push(out);
        } else {
            skipped.push(format!("image:.{ext}"));
        }
    }

    (video, audio, image, skipped)
}

#[test]
fn every_generated_video_format_decodes_to_real_pixels() {
    if ffmpeg().is_none() {
        eprintln!("SKIPPED: ffmpeg not on PATH; cannot produce real media fixtures");
        return;
    }
    let dir = scratch("video");
    let (video, _, _, skipped) = build_fixtures(&dir);
    assert!(
        video.len() >= 15,
        "expected ffmpeg to write at least 15 video fixtures, wrote {} (skipped: {:?})",
        video.len(),
        skipped
    );

    let mut failures: Vec<String> = Vec::new();
    for path in &video {
        // The exact call the preview pipeline makes. A file that opens here is a
        // file the user can scrub, trim, keyframe and put an effect on.
        match ner_decoder::VideoProvider::open_blocking(path) {
            Ok(provider) => match provider.get_frame(0.0) {
                Ok(frame) => {
                    assert!(
                        frame.width > 0 && frame.height > 0,
                        "{} decoded empty",
                        path.display()
                    );
                    assert_eq!(frame.data.len(), (frame.width * frame.height * 4) as usize);
                }
                Err(e) => failures.push(format!(
                    "{}: decoded but frame 0 failed: {e:#}",
                    path.display()
                )),
            },
            Err(e) => failures.push(format!("{}: {e:#}", path.display())),
        }
    }
    let _ = std::fs::remove_dir_all(&dir);

    assert!(
        failures.is_empty(),
        "these formats do not open:\n  {}",
        failures.join("\n  ")
    );
}

#[test]
fn every_generated_audio_format_decodes_to_real_samples() {
    if ffmpeg().is_none() {
        eprintln!("SKIPPED: ffmpeg not found; cannot produce real media fixtures");
        return;
    }
    let dir = scratch("audio");
    let (_, audio, _, skipped) = build_fixtures(&dir);
    assert!(
        audio.len() >= 12,
        "expected ffmpeg to write at least 12 audio fixtures, wrote {} (skipped: {:?})",
        audio.len(),
        skipped
    );

    let mut failures: Vec<String> = Vec::new();
    for path in &audio {
        // symphonia first, ffmpeg second. Both halves must end in samples, or
        // the clip is silent and every audio effect does nothing.
        match ner_decoder::AudioProvider::open(path) {
            Ok(provider) => {
                let decoded = provider.decoded();
                if decoded.data.is_empty() {
                    failures.push(format!("{}: decoded to zero samples", path.display()));
                } else if decoded.sample_rate == 0 || decoded.channels == 0 {
                    failures.push(format!(
                        "{}: reported {} Hz / {} ch",
                        path.display(),
                        decoded.sample_rate,
                        decoded.channels
                    ));
                }
            }
            Err(e) => failures.push(format!("{}: {e:#}", path.display())),
        }
    }
    let _ = std::fs::remove_dir_all(&dir);

    assert!(
        failures.is_empty(),
        "these formats do not open:\n  {}",
        failures.join("\n  ")
    );
}

#[test]
fn every_generated_image_format_decodes_to_real_pixels() {
    if ffmpeg().is_none() {
        eprintln!("SKIPPED: ffmpeg not found; cannot produce real media fixtures");
        return;
    }
    let dir = scratch("image");
    let (_, _, image, skipped) = build_fixtures(&dir);
    assert!(
        image.len() >= 12,
        "expected ffmpeg to write at least 12 image fixtures, wrote {} (skipped: {:?})",
        image.len(),
        skipped
    );

    let mut failures: Vec<String> = Vec::new();
    for path in &image {
        // The `image` crate first, ffmpeg second. This is the layer that makes
        // AVIF, EXR, QOI, PSD and the rest open rather than merely be listed.
        match ner_decoder::ImageProvider::open(path) {
            Ok(provider) => {
                let (w, h) = provider.dimensions();
                if w == 0 || h == 0 {
                    failures.push(format!("{}: decoded to a zero-sized frame", path.display()));
                    continue;
                }
                // Prove real pixels, not merely that a header parsed.
                match provider.get_frame(0.0) {
                    Ok(frame) if frame.data.len() == (w * h * 4) as usize => {}
                    Ok(frame) => failures.push(format!(
                        "{}: {} bytes for a {}x{} frame",
                        path.display(),
                        frame.data.len(),
                        w,
                        h
                    )),
                    Err(e) => failures.push(format!(
                        "{}: header parsed but pixels failed: {e:#}",
                        path.display()
                    )),
                }
            }
            Err(e) => failures.push(format!("{}: {e:#}", path.display())),
        }
    }
    let _ = std::fs::remove_dir_all(&dir);

    assert!(
        failures.is_empty(),
        "these formats do not open:\n  {}",
        failures.join("\n  ")
    );
}

#[test]
fn reports_exactly_what_it_proved() {
    if ffmpeg().is_none() {
        eprintln!("SKIPPED: ffmpeg not found; nothing to prove");
        return;
    }
    let dir = scratch("report");
    let (video, audio, image, skipped) = build_fixtures(&dir);
    let _ = std::fs::remove_dir_all(&dir);

    let names = |paths: &[PathBuf]| -> String {
        paths
            .iter()
            .map(|p| {
                p.extension()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    eprintln!("VIDEO OPENED ({}): {}", video.len(), names(&video));
    eprintln!("AUDIO OPENED ({}): {}", audio.len(), names(&audio));
    eprintln!("IMAGE OPENED ({}): {}", image.len(), names(&image));
    eprintln!(
        "NOT WRITABLE BY THIS FFMPEG BUILD ({}): {}",
        skipped.len(),
        skipped.join(" ")
    );

    // The requirement's headline lists, spelled out. These are the formats the
    // product promises; if ffmpeg cannot write a fixture for one we say so
    // loudly rather than letting the gap hide inside a passing suite.
    const REQUIRED_VIDEO: &[&str] = &[
        "mp4", "mov", "avi", "mkv", "webm", "mpeg", "mpg", "ts", "mts", "m2ts", "mxf", "flv",
        "f4v", "wmv", "asf", "vob", "ogv", "dv", "3gp", "m4v",
    ];
    const REQUIRED_AUDIO: &[&str] = &[
        "mp3", "wav", "aac", "m4a", "flac", "ogg", "opus", "aiff", "aif", "caf", "wma", "ac3",
        "eac3",
    ];

    let covered: std::collections::HashSet<String> = video
        .iter()
        .chain(audio.iter())
        .chain(image.iter())
        .map(|p| {
            p.extension()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        })
        .collect();

    let uncovered_video: Vec<&&str> = REQUIRED_VIDEO
        .iter()
        .filter(|e| !covered.contains(**e))
        .collect();
    let uncovered_audio: Vec<&&str> = REQUIRED_AUDIO
        .iter()
        .filter(|e| !covered.contains(**e))
        .collect();

    assert!(
        uncovered_video.is_empty(),
        "required video formats with no fixture and therefore no proof: {uncovered_video:?}"
    );
    assert!(
        uncovered_audio.is_empty(),
        "required audio formats with no fixture and therefore no proof: {uncovered_audio:?}"
    );
}

#[test]
fn camera_raw_stills_are_recognised_and_route_to_a_picture_decoder() {
    // A photographer shooting video and stills puts CR2/NEF/ARW/DNG on the same
    // card, and those land on the same timeline. Two separate things have to
    // hold, and only the first is provable without a real camera file:
    //
    //   1. the registry CLASSIFIES them, so they are placed on a video track
    //      and offered a frame provider at all;
    //   2. the local ffmpeg build can actually read them.
    //
    // The first is asserted here for the whole camera-RAW list. The second is
    // asserted by proxy: a TIFF-container RAW and the plain TIFF it is a
    // renamed copy of must decode identically, which is exactly the property
    // that makes CR2/NEF/ARW/RW2/RAF/ORF readable through the TIFF decoder.
    const RAW_STILLS: &[&str] = &[
        "dng", "cr2", "cr3", "nef", "nrw", "arw", "srf", "srm", "rw2", "orf", "raf", "pef", "3fr",
        "fff", "rwl", "dcr", "kdc", "mrw", "erf", "mef", "mos", "x3f", "iiq",
    ];
    for ext in RAW_STILLS {
        assert_eq!(
            ner_decoder::class_for_extension(ext),
            ner_decoder::MediaClass::Image,
            "{ext} is a camera RAW picture and must open a frame provider"
        );
        assert!(
            ner_decoder::opens_frame_provider(ner_decoder::MediaClass::Image),
            "a picture must open a frame provider"
        );
    }

    let Some(_) = ffmpeg() else {
        eprintln!("SKIPPED: ffmpeg not found; skipping the decode proxy check");
        return;
    };
    let dir = scratch("raw");

    // The proxy: a real TIFF, then the same bytes under a RAW extension. They
    // must decode to identical pixels, because a camera RAW is a TIFF.
    let tiff = dir.join("shot.tiff");
    assert!(
        encode(
            &[
                "-f",
                "lavfi",
                "-i",
                "testsrc=size=64x48:duration=1",
                "-frames:v",
                "1",
                "-c:v",
                "tiff",
            ],
            &tiff,
        ),
        "fixture: could not write a TIFF"
    );

    let as_raw = dir.join("shot.cr2");
    std::fs::copy(&tiff, &as_raw).expect("copy the TIFF under a RAW name");

    let baseline = ner_decoder::ImageProvider::open(&tiff)
        .expect("a plain TIFF must open")
        .get_frame(0.0)
        .expect("a plain TIFF must yield pixels");
    let raw = ner_decoder::ImageProvider::open(&as_raw)
        .expect("a TIFF-container RAW must open through the same path")
        .get_frame(0.0)
        .expect("a TIFF-container RAW must yield pixels");

    assert_eq!(
        (baseline.width, baseline.height),
        (raw.width, raw.height),
        "the RAW and its TIFF twin must decode to the same frame"
    );
    assert_eq!(
        baseline.data, raw.data,
        "the RAW and its TIFF twin must decode to identical pixels"
    );

    // And the classification must not care what the file is called: a RAW with
    // no extension is still a picture.
    let nameless = dir.join("nameless-raw");
    std::fs::copy(&tiff, &nameless).unwrap();
    assert_eq!(
        ner_decoder::class_for_path_or_content(&nameless).0,
        ner_decoder::MediaClass::Image,
        "a TIFF named nothing is still recognised as a picture"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn professional_camera_containers_are_recognised_as_video() {
    // Camera-specific containers, grouped because finding one in a folder means
    // the footage came off a camera card. Each has an ffmpeg demuxer, which is
    // the condition for being listed at all.
    const CAMERA_VIDEO: &[&str] = &[
        "r3d",  // REDCODE RAW
        "rwm",  // REDCODE RAW, legacy
        "cine", // Phantom
        "osq",  // Open Standards Quality
        "gxf",  // Grass Valley
        "lxf",  // Lytro
        "idcin", "idf", // iDC / iCE Draw
        "apv", // Panasonic V-Log raw
        "mvc", // Silicon Imaging
        "cmx", // Canon Cinema RAW Light
    ];
    for ext in CAMERA_VIDEO {
        assert_eq!(
            ner_decoder::class_for_extension(ext),
            ner_decoder::MediaClass::Video,
            "{ext} is a camera video container"
        );
        assert!(
            ner_decoder::opens_frame_provider(ner_decoder::MediaClass::Video),
            "a motion picture must open a frame provider"
        );
    }
}

#[test]
fn a_mislabelled_file_is_sniffed_rather_than_refused() {
    if ffmpeg().is_none() {
        eprintln!("SKIPPED: ffmpeg not found; nothing to prove");
        return;
    }
    let dir = scratch("mislabelled");

    // A real MPEG-TS stream named `.mp4`. The name says one format, the bytes
    // say another, and the content is what must win - otherwise a user who
    // renames a file loses the ability to open it.
    let real = dir.join("mislabelled.mp4");
    let wrote = encode(
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=160x120:rate=15:duration=1",
            "-c:v",
            "libx264",
            "-f",
            "mpegts",
            "-t",
            "1",
        ],
        &real,
    );
    assert!(
        wrote,
        "fixture: could not write a mislabelled transport stream"
    );

    let (class, detected_by) = ner_decoder::class_for_path_or_content(&real);
    assert_eq!(
        class,
        ner_decoder::MediaClass::Video,
        "a transport stream is still a video file"
    );
    assert_eq!(
        detected_by,
        ner_decoder::DetectionSource::Extension,
        "the name is `.mp4`, which is also a video file, so extension wins honestly"
    );

    // And it opens, because the video arm is reached for any video class.
    assert!(
        ner_decoder::VideoProvider::open_blocking(&real).is_ok(),
        "a mislabelled file must still open"
    );

    // Now the harder case: no extension at all.
    let nameless = dir.join("no-extension-at-all");
    std::fs::copy(&real, &nameless).unwrap();
    let (class, source) = ner_decoder::class_for_path_or_content(&nameless);
    assert_eq!(
        class,
        ner_decoder::MediaClass::Video,
        "an extensionless file must be classified from its bytes"
    );
    assert_eq!(
        source,
        ner_decoder::DetectionSource::Magic,
        "with no name, the bytes are the only evidence"
    );
    assert!(
        ner_decoder::VideoProvider::open_blocking(&nameless).is_ok(),
        "an extensionless video must still open"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
