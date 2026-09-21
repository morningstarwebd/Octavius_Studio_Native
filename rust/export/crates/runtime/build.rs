//! Build identity: stamps the git commit hash and UTC build time into env
//! vars read at compile time. Surfaced via the hello_ok handshake, the
//! service.json registration, and the startup banner so a stale runtime
//! binary serving the editor's exports is instantly detectable.

use std::process::Command;

fn main() {
    // Try "git" then "git.exe" (Windows PATH quirks in build-script env).
    let git_hash = ["git", "git.exe"]
        .into_iter()
        .find_map(|bin| {
            Command::new(bin)
                .args(["rev-parse", "--short", "HEAD"])
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .filter(|s| !s.is_empty())
        })
        // Fallback: walk up from the crate dir to find .git/HEAD.
        .or_else(|| {
            let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
            let mut dir = std::path::Path::new(&manifest).to_path_buf();
            for _ in 0..6 {
                let head = dir.join(".git/HEAD");
                if head.exists() {
                    if let Ok(s) = std::fs::read_to_string(&head) {
                        let s = s.trim().to_string();
                        if s.starts_with("ref: ") {
                            let ref_file = dir.join(format!(".git/{}", &s[5..]));
                            if let Ok(c) = std::fs::read_to_string(ref_file) {
                                return Some(c.trim()[..7.min(c.trim().len())].to_string());
                            }
                        } else if !s.is_empty() {
                            return Some(s[..7.min(s.len())].to_string());
                        }
                    }
                    break;
                }
                if !dir.pop() {
                    break;
                }
            }
            None
        })
        .unwrap_or_else(|| "unknown".to_string());

    let dirty = ["git", "git.exe"]
        .into_iter()
        .find_map(|bin| {
            Command::new(bin)
                .args(["status", "--porcelain"])
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| !o.stdout.is_empty())
        })
        .unwrap_or(false);
    let git_hash = if dirty && git_hash != "unknown" {
        format!("{git_hash}-dirty")
    } else {
        git_hash
    };

    // UTC timestamp at compile time (second precision is plenty).
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    println!("cargo:rustc-env=NER_BUILD_GIT={git_hash}");
    println!("cargo:rustc-env=NER_BUILD_TS={now}");
    println!("cargo:rerun-if-changed=../../../.git/HEAD");
    println!("cargo:rerun-if-changed=build.rs");
}
