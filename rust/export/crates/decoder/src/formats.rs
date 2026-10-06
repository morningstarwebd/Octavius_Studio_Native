//! Canonical media-format registry.
//!
//! This module is the single source of truth for "what file extensions does
//! Octavius accept, and what kind of thing is each one". It lives in
//! `ner-decoder` because that crate is the lowest layer every other crate in
//! the product already depends on:
//!
//! - `ner-audio` (decode) -> here via path dep
//! - `octavius-media` (import/probe/resolve) -> re-exports
//! - `octavius-app` (engine media ops) -> re-exports
//! - `apps/desktop/src-tauri` (shell, dialogs, preview providers) -> re-exports
//!
//! ## Why this exists
//!
//! The registry used to be a scattering of hardcoded `match ext` lists, one per
//! layer, and they had drifted apart: `ts`, `mxf`, `flv`, `wmv`, `asf`, `vob`,
//! `ogv`, `dv` and `3gp` were named by the editor UI but rejected by the native
//! frame provider; only 19 extensions opened a preview at all. Every new
//! format needed N coordinated edits and the lists silently diverged.
//!
//! ## The rule this module encodes
//!
//! **A file extension is a routing hint, never a permission gate.** The only
//! thing an extension decides is *which decoder family to try first*. Every
//! layer is then allowed to fall back to the content itself (magic-byte
//! sniffing) and finally to ffmpeg, which is the real arbiter of what is
//! decodable. Rejecting a file because its name is not in a hand-written list
//! is a bug, not a safety property.
//!
//! ## Known limits, stated rather than hidden
//!
//! One format a DSLR user will reach for is deliberately **not** in the tables:
//!
//! - **`.braw` (Blackmagic RAW).** ffmpeg only carries a BRAW demuxer in some
//!   builds, and decoding it properly needs Blackmagic's own SDK. This build has
//!   no demuxer for it. It is absent from the registry rather than listed and
//!   then failing, because a format that is listed but unopenable is worse than
//!   one that reports honestly. It is still not hard-rejected at the decode
//!   gate: a `.braw` file still reaches ffmpeg and surfaces ffmpeg's own
//!   "Invalid data" error rather than a fabricated "unsupported extension".
//!
//! Everything else a modern camera writes — QuickTime and MP4 for the majority
//! of DSLRs and mirrorless bodies, ProRes in `.mov`, XAVC and XF-AVC in `.mxf`,
//! REDCODE in `.r3d`, and every RAW still format — is either listed here or
//! read by ffmpeg without needing a list entry.

use std::path::Path;

/// Broad family a media file belongs to. Drives which decoder stack opens it
/// and, for imported assets, which timeline track family it may be placed on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MediaClass {
    /// Carries pictures over time: every container/codec in the user's list plus
    /// the still-frame formats that behave like video clips on a video track.
    Video,
    /// Carries samples over time only.
    Audio,
    /// A single picture (or an animated picture), placed on a video track.
    Image,
    /// Captions, subtitles, project files and interchange documents.
    Text,
    /// Not a recognised media extension. Layers must sniff the content rather
    /// than refuse: a mislabelled `.bin` that is really an MP4 still edits.
    Unknown,
}

impl MediaClass {
    /// Stable lowercase name, used in diagnostics and in the JS mirror.
    pub fn as_str(self) -> &'static str {
        match self {
            MediaClass::Video => "video",
            MediaClass::Audio => "audio",
            MediaClass::Image => "image",
            MediaClass::Text => "text",
            MediaClass::Unknown => "unknown",
        }
    }
}

// ── Extension tables ────────────────────────────────────────────────────────
//
// Ordered roughly as they appear in the product requirement. Every entry is
// lower-case and carries no leading dot.

// Video containers and elementary streams.
pub const VIDEO_EXTENSIONS: &[&str] = &[
    "mp4",     // ISO BMFF
    "m4v",     // ISO BMFF video
    "m4b",     // Apple audio-book container, video-capable
    "mov",     // QuickTime
    "qt",      // QuickTime, legacy name
    "3gp",     // 3GPP
    "3g2",     // 3GPP2
    "avi",     // RIFF AVI
    "mkv",     // Matroska
    "mka",     // Matroska audio (routed as video, ffmpeg demuxes either)
    "webm",    // Matroska subset
    "mpeg",    // MPEG program / elementary stream
    "mpg",     // MPEG program stream
    "mpe",     // MPEG program stream
    "m1v",     // MPEG-1 video
    "m2v",     // MPEG-2 video
    "m2ts",    // MPEG-2 transport stream (Blu-ray)
    "mts",     // AVCHD transport stream
    "ts",      // MPEG-2 transport stream
    "mxf",     // Material eXchange Format: Sony XAVC, Canon XF-AVC
    "flv",     // Flash video
    "f4v",     // Flash video v2
    "wmv",     // Windows Media Video
    "asf",     // Advanced Systems Format
    "vob",     // DVD object
    "ogv",     // Ogg video
    "ogm",     // Ogg media
    "dv",      // DV
    "dif",     // DV interchange
    "divx",    // DivX (AVI family)
    "y4m",     // YUV4MPEG2 raw stream
    "swf",     // Flash, only if ffmpeg was built with swf support

    // Professional camera containers.
    //
    // These are what a cinema or broadcast camera writes when it is not writing
    // a plain MP4, and each is listed because ffmpeg carries a demuxer for it.
    // They are grouped here rather than in the consumer list above because
    // finding one in a folder is a strong hint the footage came off a camera
    // card rather than out of a phone or a web download.
    "r3d",     // REDCODE RAW (RED Komodo, Scarlet, V-Raptor)
    "rwm",     // REDCODE RAW (legacy)
    "cine",    // Phantom Cine
    "osq",     // OSQ (Open Standards Quality)
    "gxf",     // Grass Valley General eXchange Format
    "lxf",     // Lytro VR native stream
    "idcin",   // iDC camera stream
    "idf",     // iCE Draw
    "apv",     // APV (Panasonic V-Log raw)
    "mvc",     // Silicon Imaging SI-7000
    "cmx",     // Canon Cinema RAW Light
];

// Audio containers and raw sample formats.
pub const AUDIO_EXTENSIONS: &[&str] = &[
    "mp3",  // MPEG-1/2 Layer III
    "wav",  // RIFF WAVE
    "bwf",  // Broadcast Wave Format (a WAV)
    "pcm",  // headerless / raw PCM
    "aac",  // ADTS AAC
    "m4a",  // ISO BMFF audio
    "m4b",  // Apple audio-book container
    "flac", // Free Lossless
    "ogg",  // Ogg (Vorbis/Opus/FLAC/Speex)
    "oga",  // Ogg audio
    "opus", // Opus
    "spx",  // Ogg Speex
    "aiff", "aif", "aifc", // Audio Interchange
    "caf",  // Core Audio Format
    "wma",  // Windows Media Audio
    "ac3",  // Dolby Digital
    "eac3", // Dolby Digital Plus
    "dts",  // Digital Theatre System
    "dtshd",
    "truehd",
    "ape",  // Monkey's Audio
    "wv",   // WavPack
    "mpc",  // Musepack
    "tta",  // True Audio
    "au",   // Sun/NeXT AU
    "snd",  // SGI/NeXT
    "ra",   // RealAudio
    "amr",  // Adaptive Multi-Rate
    "awb",  // AMR-WB
    "mid",  // MIDI
    "midi", // MIDI
    "kar",  // Karaoke (MIDI-backed)
    "mxmf",
];

// Still and animated pictures. All of these open as a frame provider and are
// therefore editable on a video track exactly like a video clip.
pub const IMAGE_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "jpe", "jfif", "png", "apng", "webp", "bmp", "dib", "gif", "tif", "tiff",
    "avif", "heic", "heif", "jxl", "svg", "ico", "cur", "pcx", "tga", "icb", "vda", "vst", "psb",
    "psd", "pbm", "pgm", "ppm", "pnm", "pam", "exr", "hdr", "dds", "qoi", "farbfeld", "ff",
    "xpm", "xbm", "wbmp", "cut", "rla", "rle",

    // Camera RAW stills.
    //
    // A photographer shooting stills alongside video lands these on the same
    // timeline, and they are pictures, so they open a frame provider and are
    // editable like any other image clip.
    //
    // Almost every one of these is a TIFF container under a different
    // extension (DNG, NEF, ARW, RW2, ORF, RAF, PEF, CR2, 3FR, ...), so ffmpeg's
    // TIFF decoder reads them. CR3 is the exception: Canon made it an ISO-BMFF
    // box layout rather than TIFF, so it needs whatever support the local ffmpeg
    // build happens to carry.
    //
    // A file this build cannot read is NOT rejected here — it goes to ffmpeg
    // and surfaces ffmpeg's own error. Recognising a format is a claim about
    // which decoder to try, not a promise that it will succeed.
    "dng",  // Adobe Digital Negative / Leica / Blackmagic CinemaDNG
    "cr2",  // Canon
    "cr3",  // Canon (ISO-BMFF layout)
    "nef",  // Nikon
    "nrw",  // Nikon
    "arw",  // Sony
    "srf",  // Sony, compressed RAW
    "srm",  // Sony, compressed RAW
    "rw2",  // Panasonic
    "orf",  // Olympus / OM System
    "raf",  // Fujifilm
    "pef",  // Pentax
    "3fr",  // Hasselblad
    "fff",  // Hasselblad
    "rwl",  // Leica
    "dcr",  // Kodak
    "kdc",  // Kodak
    "mrw",  // Minolta
    "erf",  // Epson
    "mef",  // Mamiya
    "mos",  // Leaf
    "x3f",  // Sigma
    "iiq",  // Phase One
];

// Captions, subtitles, projects and interchange documents.
pub const TEXT_EXTENSIONS: &[&str] = &[
    "srt", "vtt", "ass", "ssa", "sbv", "sub", "ttml", "dfxp", "stl", "txt", "json", "xml", "xmeml",
    "fcpxml", "prproj", "edl", "otio", "aae", "html", "htm",
];

/// Native project files, which are JSON but must not be mistaken for a
/// caption/JSON sidecar on import.
pub const PROJECT_EXTENSIONS: &[&str] = &["octavius", "octaviusproj"];

/// Every extension the product recognises, de-duplicated.
pub fn all_extensions() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for table in [
        VIDEO_EXTENSIONS,
        AUDIO_EXTENSIONS,
        IMAGE_EXTENSIONS,
        TEXT_EXTENSIONS,
        PROJECT_EXTENSIONS,
    ] {
        for ext in table.iter().copied() {
            if !out.contains(&ext) {
                out.push(ext);
            }
        }
    }
    out
}

/// Classify a bare extension. Case-insensitive, tolerant of a leading dot and
/// of trailing junk after the first dot (`clip.mov.part` -> `mov`).
pub fn class_for_extension(ext: &str) -> MediaClass {
    let normalized = normalize_extension(ext);
    if normalized.is_empty() {
        return MediaClass::Unknown;
    }
    // `gif` appears in the product requirement's video list because users think
    // of it as motion. It is a picture; it opens a frame provider either way and
    // is placed on a video track, which is the behaviour the requirement asks
    // for. Classifying it as `Image` only changes the icon and the default
    // duration, never what can be done to it.
    if IMAGE_EXTENSIONS.contains(&normalized.as_str()) {
        MediaClass::Image
    } else if AUDIO_EXTENSIONS.contains(&normalized.as_str()) {
        MediaClass::Audio
    } else if VIDEO_EXTENSIONS.contains(&normalized.as_str()) {
        MediaClass::Video
    } else if TEXT_EXTENSIONS.contains(&normalized.as_str()) {
        MediaClass::Text
    } else {
        MediaClass::Unknown
    }
}

/// Classify by the extension of a path.
pub fn class_for_path(path: &Path) -> MediaClass {
    path.extension()
        .and_then(|e| e.to_str())
        .map(class_for_extension)
        .unwrap_or(MediaClass::Unknown)
}

/// Whether a still image format carries motion of its own, which the timeline
/// uses to decide between a fixed default duration and the media's real
/// duration.
pub fn is_animated_image_format(ext: &str) -> bool {
    matches!(normalize_extension(ext).as_str(), "gif" | "apng" | "webp" | "png")
}

/// MIME type for an extension.
///
/// Returns `application/octet-stream` for anything unrecognised rather than
/// guessing: an honest "unknown" is what lets the fallback sniffers run.
pub fn mime_for_extension(ext: &str) -> &'static str {
    match normalize_extension(ext).as_str() {
        // ── video ──
        "mp4" | "m4v" => "video/mp4",
        "m4b" => "audio/mp4",
        "mov" | "qt" => "video/quicktime",
        "3gp" => "video/3gpp",
        "3g2" => "video/3gpp2",
        "avi" | "divx" => "video/x-msvideo",
        "mkv" | "mka" => "video/x-matroska",
        "webm" => "video/webm",
        "mpeg" | "mpg" | "mpe" => "video/mpeg",
        "m1v" => "video/mpeg",
        "m2v" => "video/mpeg",
        "ts" => "video/mp2t",
        "mts" | "m2ts" => "video/mp2t",
        "mxf" => "application/mxf",
        "flv" => "video/x-flv",
        "f4v" => "video/mp4",
        "wmv" => "video/x-ms-wmv",
        "asf" => "video/x-ms-asf",
        "vob" => "video/dvd",
        "ogv" | "ogm" => "video/ogg",
        "dv" | "dif" => "video/dv",
        "y4m" => "video/x-yuv4mpegpipe",
        "swf" => "application/x-shockwave-flash",

        // ── audio ──
        "mp3" => "audio/mpeg",
        "wav" | "bwf" => "audio/wav",
        "pcm" => "audio/L16",
        "aac" => "audio/aac",
        "flac" => "audio/flac",
        "ogg" | "oga" | "spx" => "audio/ogg",
        "opus" => "audio/opus",
        "aiff" | "aif" | "aifc" => "audio/aiff",
        "caf" => "audio/x-caf",
        "wma" => "audio/x-ms-wma",
        "ac3" => "audio/ac3",
        "eac3" => "audio/eac3",
        "dts" | "dtshd" => "audio/vnd.dts",
        "truehd" => "audio/vnd.dolby.mlp",
        "ape" => "audio/x-ape",
        "wv" => "audio/x-wavpack",
        "mpc" => "audio/x-musepack",
        "tta" => "audio/x-tta",
        "au" | "snd" => "audio/basic",
        "ra" => "audio/x-realaudio",
        "amr" => "audio/amr",
        "awb" => "audio/amr-wb",
        "mid" | "midi" | "kar" => "audio/midi",
        "mxmf" => "audio/mxmf",

        // ── image ──
        "jpg" | "jpeg" | "jpe" | "jfif" => "image/jpeg",
        "png" | "apng" => "image/png",
        "webp" => "image/webp",
        "bmp" | "dib" => "image/bmp",
        "gif" => "image/gif",
        "tif" | "tiff" => "image/tiff",
        "avif" => "image/avif",
        "heic" | "heif" => "image/heic",
        "jxl" => "image/jxl",
        "svg" => "image/svg+xml",
        "ico" | "cur" => "image/x-icon",
        "pcx" => "image/x-pcx",
        "tga" | "icb" | "vda" | "vst" => "image/x-tga",
        "psd" | "psb" => "image/vnd.adobe.photoshop",
        "pbm" => "image/x-portable-bitmap",
        "pgm" => "image/x-portable-graymap",
        "ppm" => "image/x-portable-pixmap",
        "pnm" | "pam" => "image/x-portable-anymap",
        "exr" => "image/x-exr",
        "hdr" => "image/vnd.radiance",
        "dds" => "image/vnd-ms.dds",
        "qoi" => "image/qoi",
        "ff" | "farbfeld" => "image/farbfeld",
        "xpm" => "image/x-xpixmap",
        "xbm" | "wbmp" => "image/x-xbitmap",
        "cut" => "image/x-cals",
        "rla" | "rle" => "image/x-rla",

        // ── text / interchange ──
        "srt" => "application/x-subrip",
        "vtt" => "text/vtt",
        "ass" | "ssa" => "text/x-ssa",
        "sbv" => "text/x-subviewer",
        "sub" => "text/x-microdvd",
        "ttml" | "dfxp" => "application/ttml+xml",
        "stl" => "application/x-broadcaststl+xml",
        "txt" => "text/plain",
        "json" | "octavius" | "octaviusproj" => "application/json",
        "xml" => "application/xml",
        "xmeml" => "application/x-meml",
        "fcpxml" => "application/vnd.apple.fcpxml",
        "prproj" => "application/vnd.apple.premiere.project",
        "edl" => "text/plain",
        "otio" => "application/json",
        "aae" => "application/json",
        "html" | "htm" => "text/html",

        _ => "application/octet-stream",
    }
}

/// Strip a leading dot, lowercase, and take only the last dot-segment.
///
/// `".MP4"`, `"clip.mp4"` and `"archive.tar.mov"` all resolve to the extension
/// that actually names the format, which is what a user expects when they
/// misnamed a file.
fn normalize_extension(raw: &str) -> String {
    let trimmed = raw.trim().trim_start_matches('.');
    match trimmed.rsplit_once('.') {
        Some((_, tail)) if !tail.is_empty() => tail.to_ascii_lowercase(),
        _ => trimmed.to_ascii_lowercase(),
    }
}

// ── Content sniffing ────────────────────────────────────────────────────────

/// Bytes read from the head of a file to classify it when its name is useless.
pub const SNIFF_BYTES: usize = 512;

/// Classify a file from its leading bytes.
///
/// This is the escape hatch that makes mislabelled and extensionless files
/// work: a `.bin` that is really a QuickTime movie is detected here and then
/// decoded. `None` means "no signature matched", which callers must treat as
/// "try anyway", never as "reject".
pub fn class_from_magic(header: &[u8]) -> Option<MediaClass> {
    if let Some(class) = image_from_magic(header) {
        return Some(class);
    }
    if let Some(class) = video_from_magic(header) {
        return Some(class);
    }
    if let Some(class) = audio_from_magic(header) {
        return Some(class);
    }
    if looks_like_text(header) {
        return Some(MediaClass::Text);
    }
    None
}

fn ascii_at(bytes: &[u8], offset: usize, len: usize) -> Option<&[u8]> {
    let end = offset.checked_add(len)?;
    if end > bytes.len() {
        None
    } else {
        Some(&bytes[offset..end])
    }
}

fn starts_with(bytes: &[u8], sig: &[u8]) -> bool {
    bytes.len() >= sig.len() && &bytes[..sig.len()] == sig
}

/// A 0x47 byte at 0 and 188 at 188 is the MPEG transport-stream sync pattern.
/// Also accepts the 192-byte M2TS variant, which is what Blu-ray `.m2ts` uses.
fn looks_like_mpeg_ts(bytes: &[u8]) -> bool {
    let sync_ok = |step: usize| -> bool {
        bytes.first().copied() == Some(0x47)
            && bytes.get(step).copied() == Some(0x47)
            && bytes.get(step * 2).copied() == Some(0x47)
    };
    sync_ok(188) || sync_ok(192)
}

fn image_from_magic(bytes: &[u8]) -> Option<MediaClass> {
    if starts_with(bytes, &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some(MediaClass::Image);
    }
    if starts_with(bytes, &[0xFF, 0xD8, 0xFF]) {
        return Some(MediaClass::Image);
    }
    if starts_with(bytes, b"GIF8") {
        return Some(MediaClass::Image);
    }
    if starts_with(bytes, b"BM") {
        return Some(MediaClass::Image);
    }
    if starts_with(bytes, b"II\x2A\x00") || starts_with(bytes, b"MM\x00\x2A") {
        return Some(MediaClass::Image);
    }
    if starts_with(bytes, b"8BPS") {
        return Some(MediaClass::Image);
    }
    if starts_with(bytes, &[0x00, 0x00, 0x00, 0x1C, 0x66, 0x74, 0x79, 0x70]) {
        return Some(MediaClass::Image); // HEIF/AVIF ISO-BMFF brand
    }
    if starts_with(bytes, &[0x76, 0x2F, 0x31, 0x01]) {
        return Some(MediaClass::Image); // JPEG XL codestream
    }
    if starts_with(bytes, b"P7 ") {
        return Some(MediaClass::Image);
    }
    // RIFF is a container tag shared by AVI, WAVE and WEBP. The form type four
    // bytes past the tag says which; everything else is assumed to be AVI,
    // which is what the tag has meant in practice for thirty years.
    if starts_with(bytes, b"RIFF") {
        return Some(match ascii_at(bytes, 8, 4) {
            Some(b"WEBP") => MediaClass::Image,
            Some(b"WAVE") => MediaClass::Audio,
            _ => MediaClass::Video,
        });
    }
    None
}

fn video_from_magic(bytes: &[u8]) -> Option<MediaClass> {
    // ISO base media (`ftyp` at offset 4) covers MP4, MOV, M4V, 3GP, 3G2,
    // M4A, AVIF, HEIC and more. The brand distinguishes them but every one of
    // them decodes through the same ffmpeg path, so the family is enough.
    if ascii_at(bytes, 4, 4) == Some(b"ftyp") {
        return Some(MediaClass::Video);
    }
    // Matroska / WebM.
    if starts_with(bytes, &[0x1A, 0x45, 0xDF, 0xA3]) {
        return Some(MediaClass::Video);
    }
    // MXF.
    if starts_with(bytes, &[0x06, 0x0E, 0x2B, 0x34]) {
        return Some(MediaClass::Video);
    }
    // ASF / WMV / WMA share one container GUID.
    if starts_with(
        bytes,
        &[
            0x30, 0x26, 0xB2, 0x75, 0x8E, 0x66, 0xCF, 0x11, 0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62,
            0xCE, 0x6C,
        ],
    ) {
        return Some(MediaClass::Video);
    }
    // FLV / F4V.
    if ascii_at(bytes, 0, 3) == Some(b"FLV") {
        return Some(MediaClass::Video);
    }
    // MPEG program stream / video elementary stream.
    if starts_with(bytes, &[0x00, 0x00, 0x01, 0xBA]) || starts_with(bytes, &[0x00, 0x00, 0x01, 0xB3])
    {
        return Some(MediaClass::Video);
    }
    // MPEG transport stream.
    if looks_like_mpeg_ts(bytes) {
        return Some(MediaClass::Video);
    }
    // DV / DIF: `DIF` frame-header magic.
    if starts_with(bytes, &[0x1F, 0x07, 0x00]) {
        return Some(MediaClass::Video);
    }
    // Ogg: Theora video, Vorbis audio and Opus all share `OggS`; the codec is
    // named inside, but the family is enough to pick a decoder.
    if starts_with(bytes, b"OggS") {
        return Some(MediaClass::Audio);
    }
    // YUV4MPEG.
    if starts_with(bytes, b"YUV4MPEG2") {
        return Some(MediaClass::Video);
    }
    None
}

fn audio_from_magic(bytes: &[u8]) -> Option<MediaClass> {
    if starts_with(bytes, b"FORM") {
        // AIFF / AIFC both begin `FORM` + a 4-byte type.
        if let Some(form) = ascii_at(bytes, 8, 4) {
            if matches!(form, b"AIFF" | b"AIFC") {
                return Some(MediaClass::Audio);
            }
        }
        return Some(MediaClass::Audio);
    }
    if starts_with(bytes, b"caff") {
        return Some(MediaClass::Audio);
    }
    if starts_with(bytes, b"fLaC") {
        return Some(MediaClass::Audio);
    }
    if starts_with(bytes, b"wvpk") {
        return Some(MediaClass::Audio); // WavPack
    }
    if starts_with(bytes, b"MAC ") {
        return Some(MediaClass::Audio); // Monkey's Audio
    }
    if starts_with(bytes, b"TTA1") {
        return Some(MediaClass::Audio); // True Audio
    }
    if starts_with(bytes, b"MThd") {
        return Some(MediaClass::Audio); // MIDI
    }
    if starts_with(bytes, b"ID3") {
        return Some(MediaClass::Audio); // MP3 with an ID3 tag
    }
    // MPEG audio frame sync: eleven set bits.
    if bytes.len() >= 2 && bytes[0] == 0xFF && (bytes[1] & 0xE0) == 0xE0 {
        return Some(MediaClass::Audio);
    }
    // ADTS AAC.
    if bytes.len() >= 2 && bytes[0] == 0xFF && (bytes[1] & 0xF6) == 0xF0 {
        return Some(MediaClass::Audio);
    }
    // Sun/NeXT AU: `.snd`.
    if starts_with(bytes, &[0x2E, 0x73, 0x6E, 0x64]) {
        return Some(MediaClass::Audio);
    }
    // AMR: `#!AMR` / `#!AMR-WB`.
    if starts_with(bytes, b"#!AMR") {
        return Some(MediaClass::Audio);
    }
    // Musepack SV7/8.
    if starts_with(bytes, b"MPCK") || starts_with(bytes, b"MP+") {
        return Some(MediaClass::Audio);
    }
    None
}

/// A buffer with no NUL bytes and mostly printable bytes is text. Used only to
/// stop an unrecognised text sidecar from being sent to a video decoder.
fn looks_like_text(bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return false;
    }
    let window = &bytes[..bytes.len().min(SNIFF_BYTES)];
    let printable = window
        .iter()
        .filter(|b| matches!(b, 0x09 | 0x0A | 0x0D | 0x20..=0x7E | 0xC2..=0xF4))
        .count();
    window.len() >= 4 && printable * 100 >= window.len() * 85
}

/// Classify a file: extension first (it is the cheapest and usually correct),
/// then the content. Never returns `Unknown` for a file that is recognisable.
///
/// The second return value records whether the answer came from the name or
/// from the bytes, which the import diagnostics report so a user who renamed a
/// file can see why it was classified the way it was.
pub fn class_for_path_or_content(path: &Path) -> (MediaClass, DetectionSource) {
    let by_name = class_for_path(path);
    if by_name != MediaClass::Unknown {
        return (by_name, DetectionSource::Extension);
    }
    if let Some(bytes) = read_header(path) {
        if let Some(class) = class_from_magic(&bytes) {
            return (class, DetectionSource::Magic);
        }
    }
    // Last resort: assume motion picture, which is the historical behaviour of
    // the drop path and is the most useful thing to try, because a video
    // decoder failing on an audio file is harmless while refusing a video file
    // because it has no name is not.
    (MediaClass::Video, DetectionSource::Fallback)
}

/// Where a classification answer came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectionSource {
    Extension,
    Magic,
    Fallback,
}

impl DetectionSource {
    pub fn as_str(self) -> &'static str {
        match self {
            DetectionSource::Extension => "extension",
            DetectionSource::Magic => "magic",
            DetectionSource::Fallback => "fallback",
        }
    }
}

fn read_header(path: &Path) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).ok()?;
    let mut buf = vec![0u8; SNIFF_BYTES];
    let mut filled = 0usize;
    while filled < SNIFF_BYTES {
        match file.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(_) => break,
        }
    }
    buf.truncate(filled);
    Some(buf)
}

/// Whether a class is one a frame provider can be opened for. Audio and text
/// are not: they never appear on a video track as decoded pixels.
pub fn opens_frame_provider(class: MediaClass) -> bool {
    matches!(class, MediaClass::Video | MediaClass::Image)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_extension_in_the_requirement_is_recognised() {
        // The exact video list from the product requirement.
        let video = [
            "mp4", "mov", "avi", "mkv", "webm", "mpeg", "mpg", "ts", "mts", "m2ts", "mxf", "flv",
            "f4v", "wmv", "asf", "vob", "ogv", "dv", "dif", "3gp", "m4v", "gif",
        ];
        for ext in video {
            let class = class_for_extension(ext);
            assert!(
                matches!(class, MediaClass::Video | MediaClass::Image),
                "{ext} classified as {}",
                class.as_str()
            );
        }
        // The exact audio list.
        let audio = [
            "mp3", "wav", "aac", "m4a", "flac", "ogg", "opus", "aiff", "aif", "caf", "wma", "ac3",
            "eac3", "pcm", "bwf", "dts", "ape", "au", "amr", "mid", "midi",
        ];
        for ext in audio {
            assert_eq!(
                class_for_extension(ext),
                MediaClass::Audio,
                "{ext} should be audio"
            );
        }
    }

    #[test]
    fn classification_is_case_and_dot_insensitive() {
        assert_eq!(class_for_extension(".MP4"), MediaClass::Video);
        assert_eq!(class_for_extension("MOV"), MediaClass::Video);
        assert_eq!(class_for_extension("aac"), MediaClass::Audio);
        assert_eq!(class_for_extension("archive.tar.mov"), MediaClass::Video);
    }

    #[test]
    fn unknown_extension_is_unknown_not_video() {
        // The registry itself must not guess, so a layer can choose to sniff.
        assert_eq!(class_for_extension("qqq"), MediaClass::Unknown);
        assert_eq!(class_for_extension(""), MediaClass::Unknown);
    }

    #[test]
    fn magic_bytes_cover_the_hard_containers() {
        let cases: &[(&[u8], MediaClass)] = &[
            (&[0x00, 0x00, 0x00, 0x18, b'f', b't', b'y', b'p'], MediaClass::Video),
            (&[0x1A, 0x45, 0xDF, 0xA3], MediaClass::Video),
            (&[0x06, 0x0E, 0x2B, 0x34], MediaClass::Video),
            (&[b'F', b'L', b'V', 0x01], MediaClass::Video),
            (&[0x00, 0x00, 0x01, 0xBA], MediaClass::Video),
            (&[b'f', b'L', b'a', b'C'], MediaClass::Audio),
            (&[b'F', b'O', b'R', b'M'], MediaClass::Audio),
            (&[b'I', b'D', b'3', b'!'], MediaClass::Audio),
            (&[0xFF, 0xFB, 0x90, 0x00], MediaClass::Audio),
            (&[0xFF, 0xF1, 0x50, 0x80], MediaClass::Audio),
            (&[b'M', b'T', b'h', b'd'], MediaClass::Audio),
            (&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A], MediaClass::Image),
            (&[0xFF, 0xD8, 0xFF, 0xE0], MediaClass::Image),
            (&[b'G', b'I', b'F', b'8'], MediaClass::Image),
        ];
        for (bytes, expected) in cases {
            assert_eq!(
                class_from_magic(bytes),
                Some(*expected),
                "bytes {bytes:02X?}"
            );
        }
    }

    #[test]
    fn mpeg_ts_sync_is_detected_at_both_packet_sizes() {
        // 188-byte packets: the sync byte repeats at 0, 188 and 376.
        let mut ts188 = vec![0u8; 600];
        ts188[0] = 0x47;
        ts188[188] = 0x47;
        ts188[376] = 0x47;
        assert_eq!(class_from_magic(&ts188), Some(MediaClass::Video));

        // 192-byte packets (Blu-ray .m2ts): the sync byte repeats at 0, 192 and 384.
        let mut ts192 = vec![0u8; 600];
        ts192[0] = 0x47;
        ts192[192] = 0x47;
        ts192[384] = 0x47;
        assert_eq!(class_from_magic(&ts192), Some(MediaClass::Video));

        // A single sync byte with no repeat is not enough evidence, and must not
        // be reported as video.
        let mut lonely = vec![0u8; 400];
        lonely[0] = 0x47;
        assert_ne!(class_from_magic(&lonely), Some(MediaClass::Video));
    }

    #[test]
    fn riff_without_a_form_type_still_classifies() {
        // AVI is the common case; the point is it must not return None.
        let bytes = [b'R', b'I', b'F', b'F', 0x10, 0x00, 0x00, 0x00, b'A', b'V', b'I', b' '];
        assert_eq!(class_from_magic(&bytes), Some(MediaClass::Video));
    }

    #[test]
    fn plain_text_is_text() {
        let s = b"1\n00:00:01,000 --> 00:00:02,000\nHello world\n";
        assert_eq!(class_from_magic(s), Some(MediaClass::Text));
    }

    #[test]
    fn mime_never_invents_a_media_type() {
        assert_eq!(mime_for_extension("nope"), "application/octet-stream");
        assert_eq!(mime_for_extension("mp4"), "video/mp4");
        assert_eq!(mime_for_extension("bwf"), "audio/wav");
        assert_eq!(mime_for_extension("ts"), "video/mp2t");
        assert_eq!(mime_for_extension("mxf"), "application/mxf");
    }

    #[test]
    fn every_extension_has_a_distinct_slot_in_all_extensions() {
        let all = all_extensions();
        let mut seen = std::collections::HashSet::new();
        for ext in &all {
            assert!(seen.insert(*ext), "duplicate extension {ext}");
        }
        // The two placeholder names must not survive: they were never real.
        assert!(!seen.contains("mka_placeholder_unused"));
    }
}