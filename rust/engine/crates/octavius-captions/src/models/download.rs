//! Streaming GGUF download. Kept separate from the manager for line limits.
//! Hash is computed while bytes arrive; the file is published only when the
//! digest matches the pinned manifest value. Memory stays bounded at 256 KiB.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::error::{CaptionError, ErrorCode};
use crate::models::manager::{destination, resume_offset, staging_path};
use crate::models::manifest::try_entry;
use crate::models::manifest::ModelRole;
use crate::types::Profile;

pub fn download_model(
    profile: Profile,
    role: ModelRole,
    data_dir: &Path,
    progress: impl Fn(u64, u64),
    cancel: impl Fn() -> bool,
) -> Result<PathBuf, CaptionError> {
    let model = try_entry(profile, role)?;
    if !model.has_real_hash() {
        return Err(CaptionError::new(ErrorCode::ModelNotInstalled, "download", "hash not pinned"));
    }
    let dest = destination(data_dir, &model);
    let partial = staging_path(&dest);
    let offset = resume_offset(&partial, model.approx_bytes);
    let mut req = reqwest::blocking::Client::new().get(&model.url);
    if offset > 0 {
        req = req.header("Range", format!("bytes={offset}-"));
    }
    let mut response = req.send().map_err(|e| {
        CaptionError::new(ErrorCode::IoError, "download", e.to_string())
    })?;
    if !response.status().is_success() {
        return Err(CaptionError::new(
            ErrorCode::IoError, "download", format!("HTTP {}", response.status()),
        ));
    }
    // A server that ignores Range returns 200; the retained partial is then stale.
    let resumed = response.status() == reqwest::StatusCode::PARTIAL_CONTENT && offset > 0;
    let total = response.content_length().unwrap_or(model.approx_bytes)
        + if resumed { offset } else { 0 };
    if let Some(parent) = partial.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut out = if resumed {
        std::fs::OpenOptions::new().append(true).open(&partial)?
    } else {
        std::fs::File::create(&partial)?
    };
    let mut h = Sha256::new();
    if resumed {
        // Re-hash the retained prefix so the final digest covers the whole file.
        let mut prefix = std::fs::File::open(&partial)?;
        let mut pbuf = [0u8; 256 * 1024];
        let mut remaining = offset as usize;
        while remaining > 0 {
            let take = remaining.min(pbuf.len());
            let n = prefix.read(&mut pbuf[..take])?;
            if n == 0 { break; }
            h.update(&pbuf[..n]);
            remaining -= n;
        }
    }
    let mut buf = [0u8; 256 * 1024];
    let mut downloaded = if resumed { offset } else { 0u64 };
    loop {
        if cancel() {
            let _ = out.flush();
            return Err(CaptionError::new(ErrorCode::Cancelled, "download", "cancelled by user"));
        }
        let n = response.read(&mut buf).map_err(|e| {
            CaptionError::new(ErrorCode::IoError, "download", e.to_string())
        })?;
        if n == 0 { break; }
        h.update(&buf[..n]);
        out.write_all(&buf[..n])?;
        downloaded += n as u64;
        progress(downloaded, total);
    }
    out.flush()?;
    drop(out);
    let actual = format!("{:x}", h.finalize());
    if actual != model.sha256 {
        let _ = std::fs::remove_file(&partial);
        return Err(CaptionError::new(
            ErrorCode::ModelChecksumMismatch, "download",
            format!("expected {}, got {}", model.sha256, actual),
        ));
    }
    std::fs::rename(&partial, &dest)?;
    Ok(dest)
}
