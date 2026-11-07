//! Secure path verification and bounded reading utilities conforming to §10.1, §10.2, and §15.8.
//!
//! Provides defense-in-depth against:
//! - Directory traversal attacks (`..` components).
//! - Symlink escapes (parent-dir symlinks and symlink target files).
//! - TOCTOU file replacement attacks.
//! - Unbounded heap allocation (stream-level bounded lines and file size ceilings).

use std::fs::{self, File};
use std::io::{self, BufRead, Read};
use std::path::{Component, Path};

/// Verifies that `target_path` is strictly contained within `repo_root`, contains no
/// traversal components, and involves no symlinks in any directory component or the target itself.
pub fn verify_secure_path(repo_root: &Path, target_path: &Path) -> io::Result<()> {
    // 1. Reject explicit parent-dir traversal components
    for comp in target_path.components() {
        if let Component::ParentDir = comp {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("Parent directory traversal '..' rejected in path: {target_path:?}"),
            ));
        }
    }

    // 2. Canonical containment check if repo_root exists
    if repo_root.exists() {
        let root_canonical = repo_root.canonicalize()?;
        if target_path.exists() {
            let target_canonical = target_path.canonicalize()?;
            if !target_canonical.starts_with(&root_canonical) {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    format!("Path {target_path:?} escapes repository root {repo_root:?}"),
                ));
            }
        } else {
            // Check nearest existing ancestor
            let mut ancestor = target_path.parent();
            while let Some(anc) = ancestor {
                if anc.exists() {
                    let anc_canonical = anc.canonicalize()?;
                    if !anc_canonical.starts_with(&root_canonical) {
                        return Err(io::Error::new(
                            io::ErrorKind::PermissionDenied,
                            format!("Path ancestor {anc:?} escapes repository root {repo_root:?}"),
                        ));
                    }
                    break;
                }
                ancestor = anc.parent();
            }
        }
    }

    // 3. Symlink rejection along path components and target file
    let relative = target_path.strip_prefix(repo_root).unwrap_or(target_path);
    let mut current = repo_root.to_path_buf();
    for comp in relative.components() {
        current.push(comp);
        if let Ok(sym_meta) = fs::symlink_metadata(&current) {
            if sym_meta.file_type().is_symlink() {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    format!("Symlink rejected in path component: {current:?}"),
                ));
            }
        }
    }

    if let Ok(sym_meta) = fs::symlink_metadata(target_path) {
        if sym_meta.file_type().is_symlink() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("Symlink target file rejected: {target_path:?}"),
            ));
        }
    }

    Ok(())
}

#[cfg(windows)]
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;

/// Safely opens a file after verifying path security and size constraints.
/// Uses platform-specific non-following open flags (`FILE_FLAG_OPEN_REPARSE_POINT` on Windows,
/// `O_NOFOLLOW` on Unix) to prevent target-file symlink/junction redirection at the OS level,
/// and validates the opened handle's metadata directly.
pub fn open_secure_file(
    repo_root: &Path,
    target_path: &Path,
    max_bytes: u64,
) -> io::Result<(File, u64)> {
    verify_secure_path(repo_root, target_path)?;

    let mut opts = fs::OpenOptions::new();
    opts.read(true);

    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opts.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }

    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(0o400000); // libc::O_NOFOLLOW
    }

    #[cfg(target_os = "macos")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(0x0100); // libc::O_NOFOLLOW
    }

    let file = opts.open(target_path)?;

    // Inspect the opened handle itself via file.metadata() (handle-based, not path-based)
    let meta = file.metadata()?;
    if meta.file_type().is_symlink() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("Symlink or reparse point target handle rejected: {target_path:?}"),
        ));
    }

    let len = meta.len();
    if len > max_bytes {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("File {target_path:?} size {len} exceeds limit of {max_bytes} bytes"),
        ));
    }

    Ok((file, len))
}

/// Safely reads the entire contents of a file up to `max_bytes` with streaming bounds.
pub fn read_bounded_bytes(
    repo_root: &Path,
    target_path: &Path,
    max_bytes: u64,
) -> io::Result<Vec<u8>> {
    let (file, len) = open_secure_file(repo_root, target_path, max_bytes)?;
    let mut reader = file.take(max_bytes + 1);
    let mut buf = Vec::with_capacity(len.min(64 * 1024) as usize);
    reader.read_to_end(&mut buf)?;
    if buf.len() as u64 > max_bytes {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("File {target_path:?} exceeded {max_bytes} bytes limit during streaming read"),
        ));
    }
    Ok(buf)
}

/// Reads a single line from a buffered stream, aborting immediately if the line
/// exceeds `max_bytes` BEFORE unbounded memory allocation can occur.
pub fn read_bounded_line<R: BufRead>(reader: &mut R, max_bytes: usize) -> io::Result<Option<String>> {
    let mut buf = Vec::new();
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            if buf.is_empty() {
                return Ok(None);
            }
            break;
        }

        let (done, used) = match available.iter().position(|&b| b == b'\n') {
            Some(pos) => (true, pos + 1),
            None => (false, available.len()),
        };

        if buf.len() + used > max_bytes + 2 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Line exceeds limit of {max_bytes} bytes"),
            ));
        }

        buf.extend_from_slice(&available[..used]);
        reader.consume(used);

        if done {
            break;
        }
    }

    // Strip trailing \r and \n
    while buf.last() == Some(&b'\n') || buf.last() == Some(&b'\r') {
        buf.pop();
    }

    let s = String::from_utf8(buf).map_err(|e| {
        io::Error::new(io::ErrorKind::InvalidData, format!("Invalid UTF-8 in line: {e}"))
    })?;

    Ok(Some(s))
}
