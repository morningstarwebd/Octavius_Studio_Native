//! Media validator: consumes BYTES, not websites. Runs the six contract
//! stages in order against a staged file:
//!
//! ```text
//! HTTP status → content → magic signature → container → stream → codec
//! ```
//!
//! Trust posture: the extension, the Content-Type, the status code, and
//! the page metadata prove nothing. An HTML error page served with HTTP
//! 200 and `video/mp4` is still HTML — the magic stage catches it before
//! any parser runs, and a real parser (ffprobe, the same one Octavius
//! imports through) confirms container, stream, and codec after that.
//!
//! Every failure names its stage. "Invalid file" explains nothing;
//! "magic signature mismatch after HTTP 200 with text/html" does.

use std::path::Path;

use super::acquisition_engine::FetchedFile;
use super::research_acquisition::{AcquisitionFailure, MediaKind, ValidationStage};

/// The confirmed facts about a validated file. Container and codec name
/// what the decoder saw — never the extension, never the header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaFacts {
    pub container: String,
    pub codec: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration_ms: Option<u64>,
}

/// What the first bytes say. Pure, dependency-free, and total: short or
/// empty input is `Unknown`, never a panic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MagicKind {
    Mp4,
    WebM,
    /// Ogg container (`OggS`). Legitimate video (Theora) and audio; 8.2 found
    /// real `.ogv` files served as `application/ogg` being refused purely
    /// because this arm was missing — the fail-closed behaviour was right,
    /// the accepted set was incomplete. Magic still runs first and ffprobe
    /// still has to confirm container/stream/codec afterwards.
    Ogg,
    Png,
    Jpeg,
    Gif,
    WebP,
    /// A motion-picture or picture container that the canonical media registry
    /// recognises but that has no arm above.
    ///
    /// The arms above are deliberately narrow and exact — they are a
    /// fail-closed content check, so a loose arm would weaken it. But a narrow
    /// accepted set is not the same as a safe one: it refused QuickTime
    /// (`qt  `), 3GPP (`3gp4`/`3gp5`), AVIF/HEIF, MXF, Matroska-without-WebM-
    /// marker, FLV, ASF, MPEG-TS and MPEG-PS, i.e. formats the editor decodes
    /// perfectly well. Those now resolve through the shared registry, which is
    /// only consulted after the exact arms above have declined and which still
    /// has to name a concrete picture or motion-picture container to answer.
    RegistryVideo,
    /// Same, for a picture the registry recognises.
    RegistryImage,
    Unknown,
}

/// Recognized MP4 compatible-brand markers (the `ftyp` box's major brand).
const MP4_BRANDS: &[&[u8]] = &[
    b"isom", b"iso2", b"iso3", b"iso4", b"iso5", b"iso6", b"mp41", b"mp42", b"avc1", b"mmp4",
    b"dash", b"msdh", b"msix",
];

pub fn detect_magic(bytes: &[u8]) -> MagicKind {
    if bytes.len() >= 12
        && &bytes[4..8] == b"ftyp"
        && MP4_BRANDS.iter().any(|brand| &bytes[8..12] == *brand)
    {
        return MagicKind::Mp4;
    }
    if bytes.len() >= 4 && &bytes[0..4] == [0x1A, 0x45, 0xDF, 0xA3] {
        return MagicKind::WebM;
    }
    // Ogg: the capture pattern "OggS" plus the version byte. Only the exact
    // four-byte capture pattern qualifies — "Ogg" alone, or "OggS" with a
    // nonsense version, stays Unknown so this arm cannot become permissive.
    if bytes.len() >= 5 && &bytes[0..4] == b"OggS" && bytes[4] == 0 {
        return MagicKind::Ogg;
    }
    if bytes.len() >= 8 && &bytes[0..8] == [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A] {
        return MagicKind::Png;
    }
    if bytes.len() >= 3 && &bytes[0..3] == [0xFF, 0xD8, 0xFF] {
        return MagicKind::Jpeg;
    }
    if bytes.len() >= 6 && (bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")) {
        return MagicKind::Gif;
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return MagicKind::WebP;
    }
    // Everything else the product supports, decided by the shared registry.
    //
    // Only a picture or motion-picture container counts. The registry also
    // answers `Audio` and `Text`; neither is accepted here, because this
    // validator's job is to prove a fetched file is the media it claimed to be,
    // and `MediaKind` has no audio arm to check against. Text in particular
    // must stay refused — an HTML error page is printable, and printing is not
    // evidence of media.
    match ner_decoder::formats::class_from_magic(bytes) {
        Some(ner_decoder::MediaClass::Video) => MagicKind::RegistryVideo,
        Some(ner_decoder::MediaClass::Image) => MagicKind::RegistryImage,
        _ => MagicKind::Unknown,
    }
}

fn magic_matches_kind(magic: MagicKind, kind: &MediaKind) -> bool {
    match kind {
        MediaKind::Video => matches!(
            magic,
            MagicKind::Mp4
                | MagicKind::WebM
                | MagicKind::Ogg
                | MagicKind::RegistryVideo
        ),
        MediaKind::Image => matches!(
            magic,
            MagicKind::Png
                | MagicKind::Jpeg
                | MagicKind::Gif
                | MagicKind::WebP
                | MagicKind::RegistryImage
        ),
    }
}

fn magic_name(magic: MagicKind) -> &'static str {
    match magic {
        MagicKind::Mp4 => "mp4",
        MagicKind::WebM => "webm",
        MagicKind::Ogg => "ogg",
        MagicKind::Png => "png",
        MagicKind::Jpeg => "jpeg",
        MagicKind::Gif => "gif",
        MagicKind::WebP => "webp",
        MagicKind::RegistryVideo => "video",
        MagicKind::RegistryImage => "image",
        MagicKind::Unknown => "unknown",
    }
}

/// Read at most the first 64 KiB for magic detection. Streaming the whole
/// file for a header check would be wasteful; 64 KiB covers every magic
/// this validator knows.
fn read_head(path: &Path) -> Result<Vec<u8>, AcquisitionFailure> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).map_err(|error| {
        AcquisitionFailure::ValidationFailed {
            stage: ValidationStage::ContentReceived,
            detail: format!("cannot read staged file: {error}"),
        }
    })?;
    let mut head = vec![0u8; 65536];
    let n = file.read(&mut head).map_err(|error| {
        AcquisitionFailure::ValidationFailed {
            stage: ValidationStage::ContentReceived,
            detail: format!("cannot read staged file: {error}"),
        }
    })?;
    head.truncate(n);
    Ok(head)
}

/// Run all six stages. `expected` is what the acquisition claimed — a
/// mismatch fails at the magic stage, loudly, with both sides named.
pub fn validate_file(
    fetched: &FetchedFile,
    expected: &MediaKind,
) -> Result<MediaFacts, AcquisitionFailure> {
    let fail = |stage: ValidationStage, detail: String| AcquisitionFailure::ValidationFailed {
        stage,
        detail,
    };

    // Stage 1 — HTTP status. The engine only returns success statuses, so
    // this is a belt-and-braces assertion at the validator boundary: the
    // validator never assumes its caller checked.
    if !(200..300).contains(&fetched.http_status) {
        return Err(fail(
            ValidationStage::HttpStatus,
            format!("HTTP {} is not a success status", fetched.http_status),
        ));
    }

    // Stage 2 — content. Zero bytes validate nothing.
    if fetched.byte_length == 0 {
        return Err(fail(
            ValidationStage::ContentReceived,
            "zero bytes received".to_string(),
        ));
    }

    // Stage 3 — magic signature. The HTML-pretending-to-be-video case dies
    // here: text has no media magic, whatever the headers claimed.
    let head = read_head(&fetched.staged_path)?;
    let magic = detect_magic(&head);
    if !magic_matches_kind(magic, expected) {
        return Err(fail(
            ValidationStage::MagicSignature,
            format!(
                "magic signature is {} but expected {:?}; claimed content type was '{}'",
                magic_name(magic),
                expected,
                fetched.content_type
            ),
        ));
    }

    // Stages 4–6 — container, stream, codec. One ffprobe invocation, the
    // same prober Octavius imports through: ffprobe either decodes the
    // streams or it errors, and an error here means the bytes are not
    // playable media no matter what the magic said.
    let probe = octavius_media::media_probe::probe_file(&fetched.staged_path).map_err(|error| {
        fail(
            ValidationStage::Container,
            format!("media parser rejected the container: {error:#}"),
        )
    })?;
    match expected {
        MediaKind::Video => {
            let (width, height) = (probe.width, probe.height);
            if width.is_none() || height.is_none() {
                return Err(fail(
                    ValidationStage::StreamPresent,
                    "container carries no video stream with dimensions".to_string(),
                ));
            }
            let codec = probe.video_codec.clone();
            if codec.as_deref().unwrap_or("").trim().is_empty() {
                return Err(fail(
                    ValidationStage::CodecReadable,
                    "video stream has no identifiable codec".to_string(),
                ));
            }
            Ok(MediaFacts {
                container: probe
                    .format_name
                    .clone()
                    .unwrap_or_else(|| magic_name(magic).to_string()),
                codec,
                width,
                height,
                duration_ms: probe.duration_ms.map(|ms| ms as u64),
            })
        }
        MediaKind::Image => {
            // ffprobe decodes stills through the same path; dimensions
            // prove the image stream is present and readable.
            let (width, height) = (probe.width, probe.height);
            if width.is_none() || height.is_none() {
                return Err(fail(
                    ValidationStage::StreamPresent,
                    "no decodable image stream".to_string(),
                ));
            }
            Ok(MediaFacts {
                container: probe
                    .format_name
                    .clone()
                    .unwrap_or_else(|| magic_name(magic).to_string()),
                codec: Some(magic_name(magic).to_string()),
                width,
                height,
                duration_ms: None,
            })
        }
    }
}

#[cfg(test)]
mod acquisition_validate_tests {
    use super::*;

    #[test]
    fn magic_detects_real_signatures() {
        let mut mp4 = vec![0u8; 12];
        mp4[4..8].copy_from_slice(b"ftyp");
        mp4[8..12].copy_from_slice(b"isom");
        assert_eq!(detect_magic(&mp4), MagicKind::Mp4);

        assert_eq!(
            detect_magic(&[0x1A, 0x45, 0xDF, 0xA3, 0x00]),
            MagicKind::WebM
        );
        assert_eq!(
            detect_magic(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]),
            MagicKind::Png
        );
        assert_eq!(detect_magic(&[0xFF, 0xD8, 0xFF, 0xE0]), MagicKind::Jpeg);
        assert_eq!(detect_magic(b"GIF89a..."), MagicKind::Gif);
        let mut webp = vec![0u8; 12];
        webp[0..4].copy_from_slice(b"RIFF");
        webp[8..12].copy_from_slice(b"WEBP");
        assert_eq!(detect_magic(&webp), MagicKind::WebP);
    }

    #[test]
    fn magic_is_total_on_short_and_hostile_input() {
        // Truncated downloads and text pages are Unknown, never a panic.
        assert_eq!(detect_magic(&[]), MagicKind::Unknown);
        assert_eq!(detect_magic(b"<"), MagicKind::Unknown);
        assert_eq!(
            detect_magic(b"<!DOCTYPE html><html>not a video</html>"),
            MagicKind::Unknown
        );
        assert_eq!(detect_magic(b"ftyp"), MagicKind::Unknown);
    }

    #[test]
    fn kind_matching_is_strict_across_media_types() {
        assert!(magic_matches_kind(MagicKind::Mp4, &MediaKind::Video));
        assert!(magic_matches_kind(MagicKind::WebM, &MediaKind::Video));
        assert!(!magic_matches_kind(MagicKind::Mp4, &MediaKind::Image));
        assert!(!magic_matches_kind(MagicKind::Png, &MediaKind::Video));
        assert!(magic_matches_kind(MagicKind::Jpeg, &MediaKind::Image));
        assert!(!magic_matches_kind(MagicKind::Unknown, &MediaKind::Video));
    }

    #[test]
    fn ogg_is_recognised_only_in_its_exact_capture_pattern() {
        // The positive: a real Ogg header (`OggS` + version 0), which is what
        // Wikimedia serves for .ogv.
        let mut ogg = Vec::new();
        ogg.extend_from_slice(b"OggS");
        ogg.extend_from_slice(&[0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
        assert_eq!(detect_magic(&ogg), MagicKind::Ogg);
        assert!(magic_matches_kind(MagicKind::Ogg, &MediaKind::Video));

        // The negatives that keep the arm honest: a near-miss prefix, a wrong
        // version byte, and Ogg bytes that are not media (an image must never
        // pass as video).
        assert_eq!(detect_magic(b"Ogg"), MagicKind::Unknown);
        assert_eq!(detect_magic(b"OggS"), MagicKind::Unknown);
        assert_eq!(detect_magic(b"OggX\x00\x02"), MagicKind::Unknown);
        let mut wrong_version = b"OggS".to_vec();
        wrong_version.push(0x7f);
        assert_eq!(detect_magic(&wrong_version), MagicKind::Unknown);
        assert!(
            !magic_matches_kind(MagicKind::Ogg, &MediaKind::Image),
            "an Ogg stream is never image evidence"
        );
    }

    /// The formats the editor decodes but this validator used to refuse: MOV,
    /// 3GP, AVIF, MXF, FLV, ASF/WMV, MPEG-PS and MPEG-TS. Each was refused
    /// because the accepted set was a short allowlist of signatures rather than
    /// because the content was wrong.
    #[test]
    fn the_containers_the_editor_supports_are_no_longer_refused() {
        let mut mov = b"\x00\x00\x00\x14ftypqt  ".to_vec(); mov.extend_from_slice(&[0u8; 16]);
        assert_eq!(detect_magic(&mov), MagicKind::RegistryVideo);
        assert!(magic_matches_kind(detect_magic(&mov), &MediaKind::Video));

        let mut three_gp = b"\x00\x00\x00\x18ftyp3gp5".to_vec(); three_gp.extend_from_slice(&[0u8; 16]);
        assert!(magic_matches_kind(detect_magic(&three_gp), &MediaKind::Video));

        let mut mxf = b"\x06\x0e\x2b\x34".to_vec(); mxf.extend_from_slice(&[0u8; 32]);
        assert!(magic_matches_kind(detect_magic(&mxf), &MediaKind::Video));

        let mut flv = b"FLV\x01".to_vec(); flv.extend_from_slice(&[0u8; 32]);
        assert!(magic_matches_kind(detect_magic(&flv), &MediaKind::Video));

        let asf: Vec<u8> = [
            0x30, 0x26, 0xB2, 0x75, 0x8E, 0x66, 0xCF, 0x11, 0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62,
            0xCE, 0x6C, 0, 0, 0,
        ]
        .to_vec();
        assert!(magic_matches_kind(detect_magic(&asf), &MediaKind::Video));

        let mut ts = vec![0u8; 600];
        ts[0] = 0x47;
        ts[188] = 0x47;
        ts[376] = 0x47;
        assert!(magic_matches_kind(detect_magic(&ts), &MediaKind::Video));

        let mut avif = b"\x00\x00\x00\x1cftypavif".to_vec(); avif.extend_from_slice(&[0u8; 24]);
        assert!(magic_matches_kind(detect_magic(&avif), &MediaKind::Image));
    }

    /// Broadening the accepted set must not weaken the fence: text, audio and
    /// unrecognised bytes still fail, and a registry container still never
    /// satisfies the wrong claimed kind.
    #[test]
    fn broadening_the_set_did_not_weaken_the_fence() {
        // Printable HTML is not media, whatever the server claimed.
        assert_eq!(
            detect_magic(b"<!DOCTYPE html><html><body>404</body></html>"),
            MagicKind::Unknown
        );
        // FLAC and MP3 are audio; this validator has no audio kind to match.
        assert_eq!(detect_magic(b"fLaC\x00\x00\x00\x22"), MagicKind::Unknown);
        assert_eq!(detect_magic(&[0xFF, 0xFB, 0x90, 0x00]), MagicKind::Unknown);
        // A video container is never image evidence.
        assert!(!magic_matches_kind(
            MagicKind::RegistryVideo,
            &MediaKind::Image
        ));
        assert!(!magic_matches_kind(
            MagicKind::RegistryImage,
            &MediaKind::Video
        ));
    }

    #[test]
    fn an_html_page_fails_at_magic_with_both_sides_named() {
        let dir = std::env::temp_dir().join("octavius-acq-test-html");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("fake.mp4");
        std::fs::write(&path, b"<!DOCTYPE html><html><body>Error</body></html>").unwrap();
        let fetched = FetchedFile {
            staged_path: path.clone(),
            byte_length: 48,
            http_status: 200,
            content_type: "video/mp4".to_string(),
            acquisition_url: "https://cdn.example/fake.mp4".to_string(),
            final_url: "https://cdn.example/fake.mp4".to_string(),
        };
        // The exact production lie: HTTP 200, video/mp4, .mp4 URL — HTML bytes.
        let failure = validate_file(&fetched, &MediaKind::Video)
            .expect_err("HTML must not validate as video");
        match failure {
            AcquisitionFailure::ValidationFailed { stage, detail } => {
                assert_eq!(stage, ValidationStage::MagicSignature);
                assert!(detail.contains("unknown"), "got {detail}");
                assert!(detail.contains("video/mp4"), "got {detail}");
            }
            other => panic!("wrong failure shape: {other:?}"),
        }
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn zero_bytes_fail_at_content_not_magic() {
        let fetched = FetchedFile {
            staged_path: std::path::PathBuf::from("nonexistent"),
            byte_length: 0,
            http_status: 200,
            content_type: "video/mp4".to_string(),
            acquisition_url: "https://cdn.example/empty.mp4".to_string(),
            final_url: "https://cdn.example/empty.mp4".to_string(),
        };
        let failure = validate_file(&fetched, &MediaKind::Video)
            .expect_err("zero bytes must fail");
        assert!(matches!(
            failure,
            AcquisitionFailure::ValidationFailed {
                stage: ValidationStage::ContentReceived,
                ..
            }
        ));
    }
}
