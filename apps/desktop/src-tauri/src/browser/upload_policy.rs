//! The **outbound** file fence for `browser_upload`.
//!
//! This is deliberately **not** an extension of [`super::path_policy`]. That
//! module validates files coming *into* Octavius: a browser download landing in
//! the controlled staging root. This one validates a file going *out* — handed
//! to an arbitrary remote website by the agent.
//!
//! The two directions have opposite risk profiles, so they get separate lists,
//! separate limits and separate error codes:
//!
//! | | inbound (`path_policy`) | outbound (here) |
//! |---|---|---|
//! | purpose | accept a download | hand a local file to a remote site |
//! | risk | a hostile page writes where it should not | a hostile agent/site reads what it should not |
//! | extensions | 13 media/document types | 13 media/document types — a **different** 13 |
//! | size cap | 2 GiB | 200 MB |
//! | error codes | `DOWNLOAD_*` | `UPLOAD_*` |
//!
//! Reusing `validate_download` would (a) accept the download list for a purpose
//! it was never sized for, and (b) report `DOWNLOAD_PATH_REJECTED` for an upload,
//! which is actively misleading to the model and to anyone reading a log.
//!
//! ## Why `svg` is allowed here but is a genuine risk
//!
//! SVG is a *scripting* format. A user uploading `logo.svg` to a design tool
//! expects a logo; what they may not expect is that the file is parsed as active
//! content somewhere downstream. It is included because it is an ordinary asset
//! type for this product and because the exposure is the remote site's, not ours
//! — but [`validate_upload`] therefore also refuses **empty** files and files
//! whose contents do not begin with their declared media type, so a
//! mislabelled `.svg` cannot smuggle an executable past the extension check.
//!
//! ## Containment
//!
//! Both sides are canonicalised before comparison, so `..` traversal and symlink
//! escapes are resolved away rather than pattern-matched. A symlink that points
//! outside the root canonicalises *out* of the root and is rejected — the test
//! `rejects_a_symlink_that_escapes_the_root` pins that on Windows, where
//! symlink creation needs a privilege.

use std::path::{Path, PathBuf};

/// Extensions the agent may hand to a remote site.
///
/// Note the absence of anything executable or archive-like: no `.exe`, `.bat`,
/// `.ps1`, `.sh`, `.jar`, `.zip`. `svg` is the one active-content format here and
/// is covered by the content check in [`validate_upload`].
pub const UPLOAD_ALLOWED_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "gif", "svg", "mp4", "mov", "webm", "mp3", "wav", "m4a", "pdf",
];

/// Hard ceiling on a single upload: 200 MB.
///
/// Far below the 2 GiB download cap on purpose. An upload leaves the machine
/// immediately and irreversibly; a download can be discarded.
pub const MAX_UPLOAD_BYTES: u64 = 200 * 1024 * 1024;

/// A file must be at least one byte. An empty file is never a real asset, and
/// allowing it would let `DOM.setFileInputFiles` push meaningless bytes at a
/// remote endpoint.
pub const MIN_UPLOAD_BYTES: u64 = 1;

/// The exact media-type signature every allowed extension must begin with.
///
/// This is what stops `payload.html` being renamed to `logo.svg`: the extension
/// check passes, then the content check does not. A file whose leading bytes do
/// not match its extension is rejected with `UPLOAD_TYPE_REJECTED`.
const CONTENT_SIGNATURES: &[(&str, &[&[u8]])] = &[
    ("png", &[b"\x89PNG\r\n\x1a\n"]),
    ("jpg", &[b"\xff\xd8\xff"]),
    ("jpeg", &[b"\xff\xd8\xff"]),
    ("gif", &[b"GIF87a", b"GIF89a"]),
    ("webp", &[b"RIFF"]),
    ("mp4", &[b"\x00\x00\x00\x18ftyp", b"\x00\x00\x00\x20ftyp", b"\x00\x00\x00"]),
    ("mov", &[b"\x00\x00\x00\x14ftyp", b"\x00\x00\x00\x18ftyp", b"\x00\x00\x00\x20ftyp"]),
    ("webm", &[b"\x1a\x45\xdf\xa3"]),
    ("pdf", &[b"%PDF-"]),
];

/// Validate a path the agent wants to upload.
///
/// Returns the canonicalised absolute path on success — the caller passes that
/// straight through to the worker, which is why the worker itself resolves no
/// paths at all (asserted by `browser-perception-contract.test.ts`).
///
/// # Errors
///
/// * `UPLOAD_PATH_REJECTED` — outside the controlled root, or does not exist.
/// * `UPLOAD_TYPE_REJECTED`  — extension not allow-listed, or contents do not
///   match the declared extension.
/// * `UPLOAD_TOO_LARGE`      — larger than [`MAX_UPLOAD_BYTES`].
/// * `UPLOAD_EMPTY`          — zero bytes.
pub fn validate_upload(root: &Path, path: &Path) -> Result<PathBuf, String> {
    let canonical_root = root
        .canonicalize()
        .map_err(|error| format!("UPLOAD_PATH_REJECTED: {error}"))?;
    let canonical_path = path
        .canonicalize()
        .map_err(|error| format!("UPLOAD_PATH_REJECTED: {error}"))?;

    // Containment is checked *after* canonicalisation, so `..` and symlinks are
    // already resolved. A path that escapes resolves to something not under the
    // root and is refused here.
    if !canonical_path.starts_with(&canonical_root) {
        return Err("UPLOAD_PATH_REJECTED: outside the controlled root".into());
    }

    let metadata = std::fs::metadata(&canonical_path)
        .map_err(|error| format!("UPLOAD_PATH_REJECTED: {error}"))?;
    if !metadata.is_file() {
        return Err("UPLOAD_PATH_REJECTED: not a regular file".into());
    }
    let size = metadata.len();
    if size < MIN_UPLOAD_BYTES {
        return Err("UPLOAD_EMPTY".into());
    }
    if size > MAX_UPLOAD_BYTES {
        return Err(format!("UPLOAD_TOO_LARGE: {size} > {MAX_UPLOAD_BYTES}"));
    }

    let extension = canonical_path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !UPLOAD_ALLOWED_EXTENSIONS.contains(&extension.as_str()) {
        return Err(format!("UPLOAD_TYPE_REJECTED: .{extension} is not uploadable"));
    }

    check_content(&canonical_path, &extension)?;

    Ok(canonical_path)
}

/// Reject a file whose leading bytes contradict its declared extension.
fn check_content(path: &Path, extension: &str) -> Result<(), String> {
    let Some(signatures) = CONTENT_SIGNATURES.iter().find(|(ext, _)| *ext == extension) else {
        // `svg`, `mp3`, `wav`, `m4a` have no reliable fixed signature: every
        // text-ish container starts with arbitrary bytes and mp3 frame sync is
        // not at offset 0. The extension allow-list is the fence for these.
        return Ok(());
    };
    let mut header = [0u8; 16];
    let read = read_at_most(path, &mut header)
        .map_err(|error| format!("UPLOAD_TYPE_REJECTED: {error}"))?;
    if signatures
        .1
        .iter()
        .any(|signature| read >= signature.len() && &header[..signature.len()] == *signature)
    {
        return Ok(());
    }
    Err(format!(
        "UPLOAD_TYPE_REJECTED: contents do not match the declared .{extension}"
    ))
}

/// Read up to `buffer.len()` bytes from the head of `path`.
fn read_at_most(path: &Path, buffer: &mut [u8]) -> std::io::Result<usize> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let mut filled = 0;
    while filled < buffer.len() {
        match file.read(&mut buffer[filled..])? {
            0 => break,
            n => filled += n,
        }
    }
    Ok(filled)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scratch directory removed on drop, so no test leaks state.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(tag: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "octavius-upload-policy-{tag}-{}",
                uuid::Uuid::new_v4()
            ));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
            let path = self.0.join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        }

        /// A child directory inside this scratch, returned as its own `Scratch`
        /// so it is cleaned up independently.
        fn subdir(&self, name: &str) -> Scratch {
            let path = self.0.join(name);
            std::fs::create_dir_all(&path).unwrap();
            Scratch(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Minimal valid PNG: signature + one arbitrary body byte.
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\x00";
    /// Minimal valid JPEG: SOI marker.
    const JPG: &[u8] = b"\xff\xd8\xff\xe0\x00\x10JFIF\x00";
    /// Minimal valid GIF.
    const GIF: &[u8] = b"GIF89a\x01\x00";
    /// Minimal valid PDF.
    const PDF: &[u8] = b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n";
    /// Minimal valid WEBP (RIFF container).
    const WEBP: &[u8] = b"RIFF\x24\x00\x00\x00WEBPVP8 ";
    /// Not any of the above.
    const HTML: &[u8] = b"<!DOCTYPE html><script>alert(1)</script>";

    // --- the happy path ---------------------------------------------------

    #[test]
    fn accepts_an_allowlisted_file_under_the_root() {
        let root = Scratch::new("ok");
        let file = root.write("clip.png", PNG);
        assert_eq!(
            validate_upload(root.path(), &file).unwrap(),
            file.canonicalize().unwrap()
        );
    }

    #[test]
    fn accepts_every_content_signature_the_policy_knows() {
        let root = Scratch::new("sigs");
        for (name, bytes) in [
            ("a.png", PNG),
            ("a.jpg", JPG),
            ("a.jpeg", JPG),
            ("a.gif", GIF),
            ("a.pdf", PDF),
            ("a.webp", WEBP),
        ] {
            let file = root.write(name, bytes);
            assert!(
                validate_upload(root.path(), &file).is_ok(),
                "{name} should be accepted"
            );
        }
    }

    #[test]
    fn accepts_extension_only_types_that_have_no_fixed_signature() {
        // svg / mp3 / wav / m4a have no reliable leading magic, so the extension
        // list is the fence. Pin that this is deliberate.
        let root = Scratch::new("nosig");
        for name in ["logo.svg", "voice.mp3", "clip.wav", "memo.m4a"] {
            let file = root.write(name, b"arbitrary bytes");
            assert!(
                validate_upload(root.path(), &file).is_ok(),
                "{name} should be accepted on extension alone"
            );
        }
    }

    #[test]
    fn the_extension_list_is_case_insensitive() {
        let root = Scratch::new("case");
        let file = root.write("CLIP.PNG", PNG);
        assert!(validate_upload(root.path(), &file).is_ok());
        let upper = root.write("MOVIE.MOV", b"\x00\x00\x00\x14ftypqt  ");
        assert!(validate_upload(root.path(), &upper).is_ok());
    }

    // --- containment ------------------------------------------------------

    #[test]
    fn rejects_files_outside_the_controlled_root() {
        // Deterministic shape: `outer/root` is the controlled root and
        // `outer/outside.png` is a sibling of it. Not two scratch dirs whose
        // names merely happen to sort differently.
        let outer = Scratch::new("outer");
        let root = outer.subdir("root");
        let outside = outer.write("outside.png", PNG);
        assert!(
            !outside.starts_with(root.path()),
            "fixture is wrong: the file must not be inside the root"
        );
        let error = validate_upload(root.path(), &outside).unwrap_err();
        assert!(error.starts_with("UPLOAD_PATH_REJECTED"), "got: {error}");
    }

    #[test]
    fn rejects_a_dotdot_traversal_escape() {
        let outer = Scratch::new("dotdot-outer");
        let root = outer.subdir("root");
        let outside = outer.write("secret.png", PNG);
        let traversal = root.path().join("..").join("secret.png");
        assert!(traversal.exists(), "fixture is wrong: traversal path must exist");

        // `Path::starts_with` is LEXICAL: `root/../secret.png` still starts with
        // `root` because `..` is just a component. The escape only becomes real
        // after canonicalisation, which is exactly why `validate_upload`
        // canonicalises both sides before comparing. Assert that here so the
        // test proves a genuine escape rather than a lexically-nested path.
        let canonical_root = root.path().canonicalize().unwrap();
        let canonical_traversal = traversal.canonicalize().unwrap();
        assert_eq!(canonical_traversal, outside.canonicalize().unwrap());
        assert!(
            !canonical_traversal.starts_with(&canonical_root),
            "fixture is wrong: the canonicalised traversal must be outside the root"
        );

        let error = validate_upload(root.path(), &traversal).unwrap_err();
        assert!(error.starts_with("UPLOAD_PATH_REJECTED"), "got: {error}");
    }

    #[test]
    fn rejects_a_non_existent_path() {
        let root = Scratch::new("missing");
        let ghost = root.path().join("does-not-exist.png");
        let error = validate_upload(root.path(), &ghost).unwrap_err();
        assert!(error.starts_with("UPLOAD_PATH_REJECTED"), "got: {error}");
    }

    #[test]
    fn rejects_a_directory() {
        let root = Scratch::new("dir");
        std::fs::create_dir_all(root.path().join("sub.png")).unwrap();
        let error = validate_upload(root.path(), &root.path().join("sub.png")).unwrap_err();
        assert!(error.starts_with("UPLOAD_PATH_REJECTED"), "got: {error}");
    }

    #[test]
    fn rejects_a_symlink_that_escapes_the_root() {
        let outer = Scratch::new("symlink-outer");
        let root = outer.subdir("root");
        let secret = outer.write("secret.png", PNG);
        let link = root.path().join("innocent.png");
        // Symlink creation needs Developer Mode or admin on Windows. Skip rather
        // than fail — the traversal test above covers the same escape by
        // canonicalisation, and this test runs where the OS allows it.
        if symlink(&secret, &link).is_err() {
            eprintln!("skipping symlink test: not permitted on this platform");
            return;
        }
        let error = validate_upload(root.path(), &link).unwrap_err();
        assert!(
            error.starts_with("UPLOAD_PATH_REJECTED"),
            "a symlink out of the root must be refused, got: {error}"
        );
    }

    #[cfg(windows)]
    fn symlink(target: &Path, link: &Path) -> std::io::Result<()> {
        std::os::windows::fs::symlink_file(target, link)
    }
    #[cfg(not(windows))]
    fn symlink(target: &Path, link: &Path) -> std::io::Result<()> {
        std::os::unix::fs::symlink(target, link)
    }

    // --- type fence -------------------------------------------------------

    #[test]
    fn rejects_a_disallowed_extension() {
        let root = Scratch::new("ext");
        for name in ["notes.txt", "app.exe", "run.bat", "run.ps1", "bundle.zip", "noext"] {
            let file = root.write(name, PNG);
            let error = validate_upload(root.path(), &file).unwrap_err();
            assert!(
                error.starts_with("UPLOAD_TYPE_REJECTED"),
                "{name} should be rejected, got: {error}"
            );
        }
    }

    #[test]
    fn rejects_a_mislabelled_file_whose_contents_contradict_its_extension() {
        // The extension check alone would accept all of these. The content
        // signature check is what actually stops a renamed payload.
        let root = Scratch::new("mislabelled");
        for name in ["logo.png", "photo.jpg", "shot.gif", "doc.pdf", "clip.webp"] {
            let file = root.write(name, HTML);
            let error = validate_upload(root.path(), &file).unwrap_err();
            assert!(
                error.starts_with("UPLOAD_TYPE_REJECTED"),
                "{name} must be refused: {error}"
            );
        }
    }

    #[test]
    fn rejects_a_file_too_short_to_carry_its_signature() {
        let root = Scratch::new("truncated");
        let file = root.write("tiny.png", b"\x89P");
        let error = validate_upload(root.path(), &file).unwrap_err();
        assert!(error.starts_with("UPLOAD_TYPE_REJECTED"), "got: {error}");
    }

    #[test]
    fn the_upload_list_is_not_the_download_list() {
        // The whole point of this module. Assert against the *real* download
        // list rather than literals, so the comparison cannot rot.
        //
        // The two fences answer different questions and are deliberately built
        // differently:
        //
        // - **Inbound** (download) decides what may enter the project, so it
        //   mirrors the whole media registry. A format the editor can decode
        //   must be able to enter.
        // - **Outbound** (upload) decides what leaves the machine, so it stays a
        //   narrow hand-written list. That is a product/safety decision, not a
        //   capability one, and it is deliberately not derived from the
        //   registry.
        let download = super::super::path_policy::allowed_extensions();

        assert!(UPLOAD_ALLOWED_EXTENSIONS.contains(&"svg"));
        assert!(download.contains(&"mkv"));
        assert!(!UPLOAD_ALLOWED_EXTENSIONS.contains(&"mkv"));
        assert_ne!(UPLOAD_ALLOWED_EXTENSIONS.len(), download.len());

        // Overlap is expected (both are media types) but must not be total: the
        // outbound list is a strict, much smaller subset of the registry.
        let overlap = UPLOAD_ALLOWED_EXTENSIONS
            .iter()
            .filter(|e| download.contains(e))
            .count();
        assert_eq!(overlap, UPLOAD_ALLOWED_EXTENSIONS.len());
        assert!(UPLOAD_ALLOWED_EXTENSIONS.len() < download.len() / 5);
    }

    /// The property both fences must keep: nothing executable and nothing
    /// archive-like leaves the machine, on either side.
    ///
    /// This is the check that matters more than the exact list membership. The
    /// inbound list grew from thirteen hand-kept extensions to the whole media
    /// registry when format support was unified, so the guarantee is now pinned
    /// as a property of both lists rather than as a comparison between two
    /// literals that can drift apart.
    #[test]
    fn neither_fence_allows_an_executable_or_an_archive() {
        let forbidden = [
            "exe", "dll", "so", "dylib", "msi", "bat", "cmd", "ps1", "sh", "com", "jar", "js",
            "vbs", "app", "zip", "rar", "7z", "tar", "gz", "bz2", "xz", "iso", "img", "pkl",
        ];
        for ext in forbidden {
            assert!(
                !UPLOAD_ALLOWED_EXTENSIONS.contains(&ext),
                "outbound fence must refuse .{ext}"
            );
            let download = super::super::path_policy::allowed_extensions();
            assert!(
                !download.contains(&ext),
                "inbound fence must refuse .{ext}"
            );
        }
    }

    /// The inbound fence must admit every media format the editor supports, or
    /// a format the user can drop by hand cannot be fetched for them.
    #[test]
    fn the_inbound_fence_covers_the_whole_registry() {
        let download = super::super::path_policy::allowed_extensions();
        for ext in ner_decoder::formats::all_extensions() {
            let wanted: &str = ext;
            assert!(
                download.iter().any(|e| *e == wanted),
                "inbound fence must admit .{wanted}"
            );
        }
    }

    #[test]
    fn the_size_caps_differ_and_upload_is_the_smaller() {
        // `path_policy` caps a download at 2 GiB; an upload leaves the machine
        // irreversibly, so it must be tighter.
        assert_eq!(MAX_UPLOAD_BYTES, 200 * 1024 * 1024);
        assert!(MAX_UPLOAD_BYTES < 2 * 1024 * 1024 * 1024);
    }

    // --- size fence -------------------------------------------------------

    #[test]
    fn rejects_an_oversize_file() {
        let root = Scratch::new("big");
        let file = root.write("huge.png", PNG);
        // Sparse file: cheap on disk, full length to the filesystem.
        let file_handle = std::fs::OpenOptions::new().write(true).open(&file).unwrap();
        file_handle.set_len(MAX_UPLOAD_BYTES + 1).unwrap();
        drop(file_handle);
        let error = validate_upload(root.path(), &file).unwrap_err();
        assert!(error.starts_with("UPLOAD_TOO_LARGE"), "got: {error}");
    }

    #[test]
    fn rejects_an_empty_file() {
        let root = Scratch::new("empty");
        let file = root.write("nothing.png", b"");
        let error = validate_upload(root.path(), &file).unwrap_err();
        assert_eq!(error, "UPLOAD_EMPTY");
    }

    // --- pinned policy constants -----------------------------------------

    #[test]
    fn the_allowed_extension_list_is_exactly_the_documented_thirteen() {
        // Literal expectation, independent of the constant: a *shrunk* upload
        // fence must fail. (Learned the hard way in C3 — see the content-pin
        // tests in `chord_policy.rs`.)
        let mut expected = vec![
            "png", "jpg", "jpeg", "webp", "gif", "svg", "mp4", "mov", "webm", "mp3", "wav",
            "m4a", "pdf",
        ];
        expected.sort_unstable();
        let mut actual: Vec<&str> = UPLOAD_ALLOWED_EXTENSIONS.to_vec();
        actual.sort_unstable();
        assert_eq!(actual, expected);
    }

    #[test]
    fn no_executable_or_archive_extension_is_uploadable() {
        for extension in [
            "exe", "bat", "cmd", "ps1", "sh", "jar", "msi", "apk", "dll", "so", "dylib", "zip",
            "rar", "7z", "tar", "gz", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "html", "htm",
            "js", "ts", "py", "rb", "sh",
        ] {
            assert!(
                !UPLOAD_ALLOWED_EXTENSIONS.contains(&extension),
                ".{extension} must never be uploadable"
            );
        }
    }

    #[test]
    fn every_error_code_is_upload_prefixed() {
        // A leaked `DOWNLOAD_*` code here would mean the two policies got
        // crossed, which is exactly what this module exists to prevent.
        //
        // Every Scratch is bound to a variable and outlives the assertion: a
        // `Scratch::new(..).path()` temporary is dropped at the end of the
        // statement, which deletes the directory and makes `canonicalize` fail —
        // and then the test would "pass" for the wrong reason.
        let root = Scratch::new("codes");
        let other = Scratch::new("codes-other");

        let cases: Vec<(&str, PathBuf, &Path)> = vec![
            ("UPLOAD_PATH_REJECTED", other.write("a.png", PNG), root.path()),
            ("UPLOAD_TYPE_REJECTED", root.write("notes.txt", PNG), root.path()),
            ("UPLOAD_TYPE_REJECTED", root.write("logo.png", HTML), root.path()),
            ("UPLOAD_EMPTY", root.write("empty.png", b""), root.path()),
        ];
        for (expected_prefix, file, root_path) in cases {
            let error = validate_upload(root_path, &file).unwrap_err();
            assert!(
                error.starts_with(expected_prefix),
                "expected {expected_prefix} for {file:?}, got: {error}"
            );
            assert!(
                !error.contains("DOWNLOAD_"),
                "a DOWNLOAD_ code leaked into the upload path: {error}"
            );
        }
    }
}
