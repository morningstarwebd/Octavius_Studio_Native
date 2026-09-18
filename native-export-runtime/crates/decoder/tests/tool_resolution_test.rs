//! Tool-resolution regression tests.
//!
//! Context: the export path reported `ffmpeg not found` on a machine where
//! `which ffmpeg` resolved fine. Root cause was a malformed `PATH`: an
//! installer had written `PATH="C:\a;C:\b;C:\c"` with **literal quotes**, and
//! `std::env::split_paths` treats a quoted element as one path, so the whole
//! tail of `PATH` collapsed into a single unusable entry and every directory
//! behind it became invisible. `split_path_entries` recovers the real dirs.

use std::ffi::OsStr;

#[test]
fn plain_path_splits_on_semicolons() {
    let dirs = ner_decoder::split_path_entries(OsStr::new(r"C:\a;C:\b;C:\c"));
    let got: Vec<String> = dirs
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    assert_eq!(got, vec![r"C:\a", r"C:\b", r"C:\c"]);
}

#[test]
fn quoted_glued_path_still_splits_into_real_dirs() {
    // The exact shape observed in the wild: one quoted element holding many
    // semicolon-joined directories. `std::env::split_paths` returns this as a
    // single element; ours must recover all of them.
    let raw = r#""C:\Users\x\AppData\Local\PowerToys\DSCModules;C:\Program Files\Git\cmd;C:\Users\x\.cargo\bin;C:\ffmpeg\ffmpeg-8.1.2-essentials_build\bin;""#;
    let dirs = ner_decoder::split_path_entries(OsStr::new(raw));
    let got: Vec<String> = dirs
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    assert_eq!(got.len(), 4, "expected 4 recovered dirs, got {got:?}");
    assert_eq!(got[0], r"C:\Users\x\AppData\Local\PowerToys\DSCModules");
    assert_eq!(got[1], r"C:\Program Files\Git\cmd");
    assert_eq!(got[2], r"C:\Users\x\.cargo\bin");
    assert_eq!(got[3], r"C:\ffmpeg\ffmpeg-8.1.2-essentials_build\bin");
}

#[test]
fn empty_and_whitespace_entries_are_dropped() {
    let dirs = ner_decoder::split_path_entries(OsStr::new(r"C:\a;;   ;C:\b;"));
    let got: Vec<String> = dirs
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    assert_eq!(got, vec![r"C:\a", r"C:\b"]);
}

#[test]
fn quoted_glued_path_is_not_split_by_std_split_paths() {
    // Documents *why* the custom splitter exists: the standard helper fails
    // on this input. If this assertion ever starts failing, the custom
    // splitter may be retired.
    let raw = r#""C:\a;C:\b;""#;
    let std_dirs: Vec<String> = std::env::split_paths(OsStr::new(raw))
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        std_dirs.len(),
        1,
        "std::env::split_paths unexpectedly split a quoted element: {std_dirs:?}"
    );
}

#[test]
fn env_var_override_wins_over_scanning() {
    // `resolve_tool` must honour the documented override first. Point it at a
    // file that definitely exists (the test binary itself).
    let exe = std::env::current_exe().expect("current_exe");
    let dir = exe.parent().expect("exe parent");
    let fake = dir.join("ner-decoder-test-override-probe.exe");
    std::fs::write(&fake, b"probe").expect("write probe");
    // SAFETY: single-threaded test-local env mutation, restored below.
    unsafe { std::env::set_var("NER_TEST_TOOL_OVERRIDE", &fake) };
    let resolved = ner_decoder::resolve_tool(
        "NER_TEST_TOOL_OVERRIDE",
        &["definitely-not-a-real-tool-name"],
        &[],
    );
    unsafe { std::env::remove_var("NER_TEST_TOOL_OVERRIDE") };
    let _ = std::fs::remove_file(&fake);
    assert_eq!(resolved.as_deref(), Some(fake.to_string_lossy().as_ref()));
}

#[test]
fn bogus_env_var_override_is_ignored_and_search_continues() {
    // SAFETY: single-threaded test-local env mutation, restored below.
    unsafe { std::env::set_var("NER_TEST_TOOL_BOGUS", r"C:\does\not\exist\tool.exe") };
    let resolved = ner_decoder::resolve_tool(
        "NER_TEST_TOOL_BOGUS",
        &["definitely-not-a-real-tool-name-xyz"],
        &[],
    );
    unsafe { std::env::remove_var("NER_TEST_TOOL_BOGUS") };
    assert_eq!(resolved, None);
}

#[test]
fn bundled_binary_outranks_a_path_scan_match() {
    // N13 ("located deterministically") is the contract that a binary bundled
    // next to the executable — the "ship ffmpeg with the app" path — is
    // preferred over any copy found on PATH. Resolution is a fixed-order
    // ladder (env → bundled-exe → PATH scan → well-known → unix → where), so
    // the bundled step (2) must run before the PATH scan (3). If those two
    // steps are ever reordered, an install that bundles its own ffmpeg would
    // silently fall back to a possibly-different system ffmpeg.
    //
    // Fully hermetic: a uniquely-named fake is written into the test binary's
    // own directory (the bundled location) AND into a temp dir placed on PATH,
    // then both are removed. No system directory is touched.
    let exe = std::env::current_exe().expect("current_exe");
    let dir = exe.parent().expect("exe parent");
    let name = "ner-decoder-bundle-rank-probe.exe";
    let bundled = dir.join(name);
    std::fs::write(&bundled, b"probe").expect("write bundled probe");

    let tmp = std::env::temp_dir().join(format!(
        "ner-decoder-bundle-rank-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&tmp).expect("mkdir tmp");
    std::fs::write(tmp.join(name), b"probe").expect("write path probe");

    let original_path = std::env::var_os("PATH");
    unsafe { std::env::set_var("PATH", &tmp) };

    let resolved = ner_decoder::resolve_tool("NER_TEST_BUNDLE_RANK_OVERRIDE", &[name], &[]);

    // Restore environment before any assertion so a later failure leaves the
    // process clean for sibling tests.
    unsafe { std::env::remove_var("NER_TEST_BUNDLE_RANK_OVERRIDE") };
    std::env::set_var("PATH", original_path.unwrap_or_default());
    let _ = std::fs::remove_file(&bundled);
    let _ = std::fs::remove_file(tmp.join(name));
    let _ = std::fs::remove_dir_all(&tmp);

    assert_eq!(
        resolved.as_deref(),
        Some(bundled.to_string_lossy().as_ref()),
        "a binary bundled next to the exe must outrank a PATH-located copy"
    );
}
