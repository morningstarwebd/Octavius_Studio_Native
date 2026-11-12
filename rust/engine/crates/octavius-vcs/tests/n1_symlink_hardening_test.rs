//! F-N1-1 — symlink-gate hardening, permanent witnesses (2026-11-11).
//!
//! Residual defect after N-1 audit: `Repository::open_or_init` and
//! `require_refs_manifest` used `Path::exists()` (follows symlinks) to accept
//! repository metadata and the refs manifest. A valid symlink redirected the
//! engine's identity/reference bytes from outside the store. The correction
//! accepts ONLY a real regular file (`symlink_metadata().is_file()`); all other
//! entry types run the fail-closed evidence/manifest policies. These witnesses
//! are platform-aware: file-symlink creation requires a privilege that the
//! audit host does not hold (`os error 1314`); there, the symlink-specific
//! witnesses report the limitation explicitly and the non-regular-entry
//! witnesses (plain directories — no privilege needed) exercise the same
//! fail-closed branches.

use octavius_core::fixtures::create_test_project;
use octavius_vcs::repository::REPO_META_FILE;
use octavius_vcs::{sha256_hex, VcsEngine};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use tempfile::tempdir;

fn repo_root(proj_dir: &Path) -> PathBuf {
    proj_dir.join(".octavius-vcs")
}

fn refs_path(proj_dir: &Path) -> PathBuf {
    repo_root(proj_dir).join("refs.json")
}

fn meta_path(proj_dir: &Path) -> PathBuf {
    repo_root(proj_dir).join(REPO_META_FILE)
}

fn working_file(proj_dir: &Path, proj_id: &str) -> PathBuf {
    proj_dir.join(format!("{proj_id}.octavius"))
}

/// Symlink-aware inventory: regular files → `<sha256>`; directories → `"DIR"`;
/// symlinks recorded with their literal target (never traversed). Lets refusal
/// prove ZERO writes. Directory entries intentionally recorded once as "DIR".
fn inventory(root: &Path) -> BTreeMap<String, String> {
    fn rec(dir: &Path, prefix: &str, out: &mut BTreeMap<String, String>) {
        for e in fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            let rel = format!(
                "{prefix}{}",
                p.file_name().unwrap().to_string_lossy().replace('\\', "/")
            );
            let ft = e.file_type().unwrap();
            if ft.is_symlink() {
                let target = fs::read_link(&p).unwrap();
                out.insert(rel, format!("SYM:{}", target.display()));
                continue;
            }
            if ft.is_dir() {
                out.insert(format!("{rel}/"), "DIR".to_string());
                rec(&p, &format!("{rel}/"), out);
                continue;
            }
            out.insert(rel, sha256_hex(&fs::read(&p).unwrap()));
        }
    }
    let mut m = BTreeMap::new();
    if root.exists() {
        rec(root, "", &mut m);
    }
    m
}

fn populated_repo(proj_dir: &Path, proj_id: &str) {
    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    let p1 = create_test_project(proj_id);
    fs::write(
        working_file(proj_dir, proj_id),
        octavius_format::encode_project_file(&p1).expect("encode"),
    )
    .expect("write working file");
    engine.save_version(&p1, Some("v1".into()), None, None).expect("save");
}

fn refs_file(proj_dir: &Path) -> Vec<u8> {
    fs::read(refs_path(proj_dir)).unwrap()
}

fn make_file_symlink(link: &Path, target: &Path) -> io::Result<()> {
    // Windows requires SeCreateSymbolicLinkPrivilege (admin or developer mode);
    // creation refused → tests skip loudly, never fake coverage.
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, link)
    }
    #[cfg(windows)]
    {
        std::os::windows::fs::symlink_file(target, link)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (link, target);
        Err(io::Error::new(io::ErrorKind::Unsupported, "symlink unsupported"))
    }
}

// ---------------- witness 1: repository.json -> valid external symlink ----------------

#[test]
fn n1h_meta_symlink_valid_external_target_refuses_dataloss_precondition() {
    let temp = tempdir().expect("tempdir");
    let donor = tempdir().expect("tempdir");
    let donor_proj = donor.path().to_path_buf();
    let proj_dir = temp.path().to_path_buf();
    populated_repo(&donor_proj, "n1h-donor-meta");
    populated_repo(&proj_dir, "n1h-meta-symlink");
    let external_before = std::fs::read(repo_root(&donor_proj).join(REPO_META_FILE)).unwrap();

    fs::remove_file(meta_path(&proj_dir)).unwrap();
    if let Err(e) = make_file_symlink(&meta_path(&proj_dir), &meta_path(&donor_proj)) {
        println!("SKIP: file symlinks unavailable on this host ({e})");
        return;
    }
    let before = inventory(&repo_root(&proj_dir));
    let err = VcsEngine::open_or_init(&proj_dir, &"n1h-meta-symlink".to_string())
        .err()
        .expect("must refuse");
    println!("refusal: {err}");
    assert!(err.to_string().contains("DataLossPrecondition"));
    let after = inventory(&repo_root(&proj_dir));
    assert_eq!(before, after, "refusal must not mutate the store");
    assert_eq!(fs::read(meta_path(&donor_proj)).unwrap(), external_before, "external target untouched");

    let exe = std::env::current_exe().expect("current exe");
    let st = std::process::Command::new(exe)
        .arg("--exact")
        .arg("n1h_subprocess_worker_meta_symlink")
        .arg("--nocapture")
        .env("OCTAVIUS_N1H_REPO", proj_dir.to_str().unwrap())
        .env("OCTAVIUS_N1H_ID", "n1h-meta-symlink")
        .status()
        .expect("spawn");
    assert_eq!(st.code(), Some(42));
}

#[test]
fn n1h_meta_symlink_dangling_refuses_dataloss_precondition() {
    let temp = tempdir().expect("tempdir");
    let proj_dir = temp.path().to_path_buf();
    populated_repo(&proj_dir, "n1h-meta-dangling");

    fs::remove_file(meta_path(&proj_dir)).unwrap();
    if let Err(e) = make_file_symlink(&meta_path(&proj_dir), &temp.path().join("no_such_meta_target")) {
        println!("SKIP: file symlinks unavailable on this host ({e})");
        return;
    }
    let before = inventory(&repo_root(&proj_dir));
    let err = VcsEngine::open_or_init(&proj_dir, &"n1h-meta-dangling".to_string())
        .err()
        .expect("must refuse");
    assert!(err.to_string().contains("DataLossPrecondition"));
    let after = inventory(&repo_root(&proj_dir));
    assert_eq!(before, after);
}

#[test]
fn n1h_refs_symlink_valid_external_target_refuses_missing_refs_manifest() {
    let temp = tempdir().expect("tempdir");
    let donor = tempdir().expect("tempdir");
    let donor_proj = donor.path().to_path_buf();
    let proj_dir = temp.path().to_path_buf();
    populated_repo(&donor_proj, "n1h-donor-refs");
    populated_repo(&proj_dir, "n1h-refs-symlink");
    let external_before = refs_file(&donor_proj);

    fs::remove_file(refs_path(&proj_dir)).unwrap();
    if let Err(e) = make_file_symlink(&refs_path(&proj_dir), &refs_path(&donor_proj)) {
        println!("SKIP: file symlinks unavailable on this host ({e})");
        return;
    }
    let before = inventory(&repo_root(&proj_dir));
    let err = VcsEngine::open_or_init(&proj_dir, &"n1h-refs-symlink".to_string())
        .err()
        .expect("must refuse");
    let msg = err.to_string();
    assert!(msg.contains("MissingRefsManifest"));
    assert!(!msg.contains("DataLossPrecondition"));
    let after = inventory(&repo_root(&proj_dir));
    assert_eq!(before, after);
    assert_eq!(fs::read(refs_path(&donor_proj)).unwrap(), external_before, "external target untouched");

    let exe = std::env::current_exe().expect("exe");
    let st = std::process::Command::new(exe)
        .arg("--exact")
        .arg("n1h_subprocess_worker_refs_symlink")
        .arg("--nocapture")
        .env("OCTAVIUS_N1H_REPO", proj_dir.to_str().unwrap())
        .env("OCTAVIUS_N1H_ID", "n1h-refs-symlink")
        .status()
        .expect("spawn");
    assert_eq!(st.code(), Some(42));
}

#[test]
fn n1h_refs_symlink_dangling_refuses_missing_refs_manifest() {
    let temp = tempdir().expect("tempdir");
    let proj_dir = temp.path().to_path_buf();
    populated_repo(&proj_dir, "n1h-refs-dangling");
    fs::remove_file(refs_path(&proj_dir)).unwrap();
    if let Err(e) = make_file_symlink(&refs_path(&proj_dir), &temp.path().join("no_such_refs_target")) {
        println!("SKIP: file symlinks unavailable on this host ({e})");
        return;
    }
    let before = inventory(&repo_root(&proj_dir));
    let err = VcsEngine::open_or_init(&proj_dir, &"n1h-refs-dangling".to_string())
        .err()
        .expect("must refuse");
    assert!(err.to_string().contains("MissingRefsManifest"));
    let after = inventory(&repo_root(&proj_dir));
    assert_eq!(before, after);
}

#[test]
fn n1h_directory_in_place_of_metadata_refuses_dataloss_precondition() {
    let temp = tempdir().expect("tempdir");
    let proj_dir = temp.path().to_path_buf();
    populated_repo(&proj_dir, "n1h-dir-as-meta");
    fs::remove_file(meta_path(&proj_dir)).unwrap();
    fs::create_dir(meta_path(&proj_dir)).expect("directory where metadata lived");
    let before = inventory(&repo_root(&proj_dir));
    let err = VcsEngine::open_or_init(&proj_dir, &"n1h-dir-as-meta".to_string())
        .err()
        .expect("must refuse");
    let msg = err.to_string();
    println!("refusal: {msg}");
    assert!(msg.contains("DataLossPrecondition"));
    let after = inventory(&repo_root(&proj_dir));
    assert_eq!(before, after);
}

#[test]
fn n1h_directory_in_place_of_refs_refuses_missing_refs_manifest() {
    let temp = tempdir().expect("tempdir");
    let proj_dir = temp.path().to_path_buf();
    populated_repo(&proj_dir, "n1h-dir-as-refs");
    fs::remove_file(refs_path(&proj_dir)).unwrap();
    fs::create_dir(refs_path(&proj_dir)).expect("directory where refs.json lived");
    let before = inventory(&repo_root(&proj_dir));
    let err = VcsEngine::open_or_init(&proj_dir, &"n1h-dir-as-refs".to_string())
        .err()
        .expect("must refuse");
    let msg = err.to_string();
    assert!(msg.contains("MissingRefsManifest"));
    assert!(!msg.contains("DataLossPrecondition"));
    let after = inventory(&repo_root(&proj_dir));
    assert_eq!(before, after);
}

#[test]
fn n1h_subprocess_worker_meta_symlink() {
    let Ok(repo) = std::env::var("OCTAVIUS_N1H_REPO") else {
        return;
    };
    let Ok(id) = std::env::var("OCTAVIUS_N1H_ID") else {
        return;
    };
    match VcsEngine::open_or_init(Path::new(&repo), &id) {
        Ok(_) => std::process::exit(1),
        Err(e) => {
            println!("worker meta refusal: {e}");
            std::process::exit(42);
        }
    }
}

#[test]
fn n1h_subprocess_worker_refs_symlink() {
    let Ok(repo) = std::env::var("OCTAVIUS_N1H_REPO") else {
        return;
    };
    let Ok(id) = std::env::var("OCTAVIUS_N1H_ID") else {
        return;
    };
    match VcsEngine::open_or_init(Path::new(&repo), &id) {
        Ok(_) => std::process::exit(1),
        Err(e) => {
            println!("worker refs refusal: {e}");
            std::process::exit(42);
        }
    }
}

#[test]
fn n1h_fresh_process_refuses_redirected_metadata() {
    let exe = std::env::current_exe().expect("exe");
    let temp = tempdir().expect("tempdir");
    let proj_dir = temp.path().to_path_buf();
    populated_repo(&proj_dir, "n1h-fresh-guard");
    fs::remove_file(meta_path(&proj_dir)).unwrap();
    fs::create_dir(meta_path(&proj_dir)).unwrap();
    let before = inventory(&repo_root(&proj_dir));
    let st = std::process::Command::new(exe)
        .arg("--exact")
        .arg("n1h_subprocess_worker_fresh_guard")
        .arg("--nocapture")
        .env("OCTAVIUS_N1H_REPO", proj_dir.to_str().unwrap())
        .env("OCTAVIUS_N1H_ID", "n1h-fresh-guard")
        .status()
        .expect("spawn");
    assert_eq!(st.code(), Some(42));
    let after = inventory(&repo_root(&proj_dir));
    assert_eq!(before, after);
}

#[test]
fn n1h_subprocess_worker_fresh_guard() {
    let Ok(repo) = std::env::var("OCTAVIUS_N1H_REPO") else {
        return;
    };
    let Ok(id) = std::env::var("OCTAVIUS_N1H_ID") else {
        return;
    };
    match VcsEngine::open_or_init(Path::new(&repo), &id) {
        Ok(_) => std::process::exit(1),
        Err(e) => {
            println!("worker fresh-guard refusal: {e}");
            std::process::exit(42);
        }
    }
}

#[test]
fn n1h_healthy_regular_metadata_and_refs_open_normally() {
    let temp = tempdir().expect("tempdir");
    let proj_dir = temp.path().to_path_buf();
    populated_repo(&proj_dir, "n1h-healthy");
    let engine = VcsEngine::open_or_init(&proj_dir, &"n1h-healthy".to_string()).expect("healthy open");
    let head = engine.repo.get_head_branch().unwrap().head_commit_id.unwrap();
    assert!(!head.is_empty());
    let manifest = octavius_vcs::repository::RefsManifest::load(&repo_root(&proj_dir)).unwrap();
    assert_eq!(manifest.generation, 2);
}

#[test]
fn n1h_empty_scaffold_still_initializes() {
    let temp = tempdir().expect("tempdir");
    let proj_dir = temp.path().to_path_buf();
    let root = proj_dir.join(".octavius-vcs");
    fs::create_dir_all(root.join("objects/snapshots")).unwrap();
    fs::create_dir_all(root.join("refs/heads")).unwrap();
    fs::create_dir_all(root.join("transactions")).unwrap();
    VcsEngine::open_or_init(&proj_dir, &"n1h-scaffold-fresh".to_string()).expect("empty scaffold initializes");
}
