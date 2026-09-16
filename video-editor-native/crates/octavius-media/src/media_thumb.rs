//! Thumbnail extraction via `ffmpeg` single-frame PNG. TS analog:
//! `media/thumbs/thumbnail-extractor.ts` (uses `<canvas>` + `HTMLVideoElement`
//! in the browser; native writes a PNG via the same seek time).

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result};

/// Seek to `time_ms` and dump a single PNG frame to `out_png`.
pub fn extract_thumbnail(src: &Path, time_ms: f64, out_png: &Path) -> Result<()> {
    let ffmpeg = find_ffmpeg()?;
    if let Some(parent) = out_png.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("create {}", parent.display()))?;
        }
    }
    let secs = time_ms.max(0.0) / 1000.0;
    let status = Command::new(&ffmpeg)
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-y")
        .arg("-ss")
        .arg(format!("{secs:.3}"))
        .arg("-i")
        .arg(src)
        .arg("-frames:v")
        .arg("1")
        .arg("-pix_fmt")
        .arg("rgba")
        .arg(out_png)
        .status()
        .with_context(|| format!("failed to spawn ffmpeg ({ffmpeg})"))?;
    if !status.success() {
        anyhow::bail!(
            "ffmpeg exit {:?} for {} → {}",
            status.code(),
            src.display(),
            out_png.display()
        );
    }
    Ok(())
}

fn find_ffmpeg() -> Result<String> {
    if let Ok(env) = std::env::var("OCTAVIUS_FFMPEG") {
        if !env.is_empty() {
            return Ok(env);
        }
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            for name in ["ffmpeg.exe", "ffmpeg"] {
                let p = dir.join(name);
                if p.is_file() {
                    return Ok(p.to_string_lossy().into_owned());
                }
            }
        }
    }
    for candidate in ["/usr/bin/ffmpeg", "/usr/local/bin/ffmpeg"] {
        if Path::new(candidate).is_file() {
            return Ok(candidate.to_string());
        }
    }
    anyhow::bail!("ffmpeg not found; set OCTAVIUS_FFMPEG or update PATH")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ffmpeg_missing_or_present_does_not_panic() {
        // Resolver may find ffmpeg on this machine or not — either is fine
        // (the public surface is the spawn error it surfaces when called
        // against a real video). The probe is here to keep CI coverage.
        let res = find_ffmpeg();
        match res {
            Ok(_) => {}
            Err(e) => assert!(
                format!("{e:?}").contains("ffmpeg"),
                "expected ffmpeg-not-found error, got {e:?}"
            ),
        }
    }
}
