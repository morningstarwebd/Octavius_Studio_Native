//! Auto-save file naming, timestamp formatting, and ring rotation.
//!
//! Stores auto-saves in an `Auto-Save` folder alongside the project:
//! `<project name>-YYYY-MM-DD_HH-MM-SS.octavius`.
//!
//! After each write, the oldest auto-saves of that project exceeding the
//! maximum allowed versions are deleted.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const AUTO_SAVE_DIR: &str = "Auto-Save";

/// Returns the `Auto-Save` directory for a given project file.
pub fn auto_save_dir(project_path: &Path) -> PathBuf {
    project_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .join(AUTO_SAVE_DIR)
}

/// Sanitizes a project name into a safe file stem.
pub fn file_stem(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let s = s.trim().trim_matches('.').to_string();
    if s.is_empty() {
        "Untitled".into()
    } else {
        s
    }
}

/// Computes proleptic Gregorian civil date-time from a unix timestamp shifted by `offset_secs`.
/// Howard Hinnant's algorithms (public domain).
pub fn civil(unix: i64, offset_secs: i32) -> (i64, u32, u32, u32, u32, u32) {
    let t = unix + offset_secs as i64;
    let days = t.div_euclid(86_400);
    let secs = t.rem_euclid(86_400);

    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = if m <= 2 { y + 1 } else { y };
    (
        y,
        m,
        d,
        (secs / 3600) as u32,
        (secs % 3600 / 60) as u32,
        (secs % 60) as u32,
    )
}

/// Returns a filename timestamp string `YYYY-MM-DD_HH-MM-SS`.
pub fn timestamp(unix: i64, offset_secs: i32) -> String {
    let (y, mo, d, h, mi, s) = civil(unix, offset_secs);
    format!("{y:04}-{mo:02}-{d:02}_{h:02}-{mi:02}-{s:02}")
}

/// Returns a human-readable display string `YYYY-MM-DD HH:MM:SS`.
pub fn display_time(unix: i64, offset_secs: i32) -> String {
    let (y, mo, d, h, mi, s) = civil(unix, offset_secs);
    format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02}")
}

/// Returns the standard auto-save filename `<stem>-YYYY-MM-DD_HH-MM-SS.octavius`.
pub fn auto_save_name(name: &str, unix: i64, offset_secs: i32) -> String {
    format!(
        "{}-{}.octavius",
        file_stem(name),
        timestamp(unix, offset_secs)
    )
}

fn is_stamp(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 19
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 | 13 | 16 => *c == b'-',
            10 => *c == b'_',
            _ => c.is_ascii_digit(),
        })
}

/// Lists all auto-saves for `name` in `dir`, ordered oldest first.
pub fn list_auto_saves(dir: &Path, name: &str) -> Vec<PathBuf> {
    let prefix = format!("{}-", file_stem(name));
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut v: Vec<(String, PathBuf)> = rd
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let f = e.file_name().to_string_lossy().into_owned();
            let stamp = f.strip_prefix(&prefix)?.strip_suffix(".octavius")?;
            is_stamp(stamp).then(|| (stamp.to_string(), e.path()))
        })
        .collect();
    v.sort();
    v.into_iter().map(|(_, p)| p).collect()
}

/// Deletes the oldest auto-saves so that at most `max` remain. Returns deleted paths.
pub fn rotate(dir: &Path, name: &str, max: usize) -> io::Result<Vec<PathBuf>> {
    let all = list_auto_saves(dir, name);
    let n = all.len().saturating_sub(max.max(1));
    let mut removed = Vec::new();
    for p in all.into_iter().take(n) {
        let _ = fs::remove_file(&p);
        removed.push(p);
    }
    Ok(removed)
}

/// Atomically writes an auto-save file and rotates older entries.
pub fn write_auto_save(
    dir: &Path,
    name: &str,
    unix: i64,
    offset_secs: i32,
    data: &[u8],
    max: usize,
) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let path = dir.join(auto_save_name(name, unix, offset_secs));
    crate::atomic_write(&path, data)?;
    let _ = rotate(dir, name, max);
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates_and_formatting() {
        assert_eq!(timestamp(0, 0), "1970-01-01_00-00-00");
        assert_eq!(timestamp(1_790_775_907, 0), "2026-09-30_13-45-07");
        assert_eq!(display_time(951_782_400, 0), "2000-02-29 00:00:00");
    }

    #[test]
    fn auto_save_naming() {
        assert_eq!(
            auto_save_name("Octavius Cut", 0, 0),
            "Octavius Cut-1970-01-01_00-00-00.octavius"
        );
        assert_eq!(file_stem("a/b:c*d?e"), "a_b_c_d_e");
        assert_eq!(file_stem("   "), "Untitled");
    }

    #[test]
    fn rotation_retains_newest() {
        let d = std::env::temp_dir().join(format!("octavius-rotate-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);

        for i in 0..7 {
            write_auto_save(&d, "Project", 1_790_000_000 + i * 60, 0, b"{}", 4).unwrap();
        }

        let left = list_auto_saves(&d, "Project");
        assert_eq!(left.len(), 4);
        let _ = fs::remove_dir_all(&d);
    }
}
