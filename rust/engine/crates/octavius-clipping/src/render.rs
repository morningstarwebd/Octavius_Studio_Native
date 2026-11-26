//! Port of `backend/services/rendering_service.py:10-45`: three input ranges
//! concatenated with ffmpeg's `concat` filter. The shell resolves the bundled
//! ffmpeg binary via `ner_decoder::find_ffmpeg()` and passes it in; this crate
//! never downloads or discovers anything by itself.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::types::{ClipCandidate, ClippingError, Result};

/// Validate the three source ranges before touching ffmpeg (fail closed).
pub fn validate_ranges(clip: &ClipCandidate) -> Result<()> {
    for (start, end) in clip.ranges() {
        if !start.is_finite() || !end.is_finite() || start < 0.0 || end <= start {
            return Err(ClippingError::InvalidInput(format!(
                "invalid render range {}..{} in clip {}",
                start, end, clip.id
            )));
        }
    }
    Ok(())
}

/// Build the exact ffmpeg argument vector used by Trimora.
#[must_use]
pub fn render_args(ffmpeg: &Path, source: &Path, output: &Path, clip: &ClipCandidate) -> Vec<OsString> {
    let mut args: Vec<OsString> = Vec::with_capacity(32);
    args.push(ffmpeg.as_os_str().to_os_string());
    args.push("-y".into());
    for (start, end) in clip.ranges() {
        args.push("-ss".into());
        args.push(start.to_string().into());
        args.push("-to".into());
        args.push(end.to_string().into());
        args.push("-i".into());
        args.push(source.as_os_str().to_os_string());
    }
    args.push("-filter_complex".into());
    args.push("[0:v][0:a][1:v][1:a][2:v][2:a]concat=n=3:v=1:a=1[outv][outa]".into());
    args.push("-map".into());
    args.push("[outv]".into());
    args.push("-map".into());
    args.push("[outa]".into());
    args.push("-c:v".into());
    args.push("libx264".into());
    args.push("-preset".into());
    args.push("fast".into());
    args.push("-c:a".into());
    args.push("aac".into());
    args.push("-b:a".into());
    args.push("128k".into());
    args.push(output.as_os_str().to_os_string());
    args
}

fn command(ffmpeg: &Path, source: &Path, output: &Path, clip: &ClipCandidate) -> Result<Command> {
    validate_ranges(clip)?;
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent).map_err(|e| ClippingError::MediaIo(e.to_string()))?;
    }
    let args = render_args(ffmpeg, source, output, clip);
    let mut cmd = Command::new(&args[0]);
    cmd.args(&args[1..]);
    Ok(cmd)
}

/// Render one candidate. All failures are typed; no partial file is published
/// as a successful result.
pub fn render_one(ffmpeg: &Path, source: &Path, output: &Path, clip: &ClipCandidate) -> Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut cmd = command(ffmpeg, source, output, clip)?;
        cmd.creation_flags(CREATE_NO_WINDOW);
        let status = cmd.status().map_err(|e| ClippingError::MediaIo(e.to_string()))?;
        if !status.success() {
            return Err(ClippingError::MediaIo(format!(
                "ffmpeg failed for clip {}",
                clip.id
            )));
        }
    }
    #[cfg(not(windows))]
    {
        let status = command(ffmpeg, source, output, clip)?
            .status()
            .map_err(|e| ClippingError::MediaIo(e.to_string()))?;
        if !status.success() {
            return Err(ClippingError::MediaIo(format!(
                "ffmpeg failed for clip {}",
                clip.id
            )));
        }
    }
    if !output.is_file() {
        return Err(ClippingError::MediaIo(format!(
            "ffmpeg produced no output for clip {}",
            clip.id
        )));
    }
    Ok(())
}

/// Render every candidate into `output_dir`.
///
/// `name_prefix` makes file names unique per job so a new run can never
/// overwrite media referenced by an already-imported, previously published
/// set. Cancellation is checked between clips, never mid-ffmpeg.
pub fn render_all(
    ffmpeg: &Path,
    source: &Path,
    output_dir: &Path,
    candidates: &[ClipCandidate],
    name_prefix: &str,
    cancelled: &dyn Fn() -> bool,
    mut on_progress: impl FnMut(usize, usize),
) -> Result<Vec<PathBuf>> {
    std::fs::create_dir_all(output_dir).map_err(|e| ClippingError::Persistence(e.to_string()))?;
    let mut outputs = Vec::with_capacity(candidates.len());
    for (index, clip) in candidates.iter().enumerate() {
        if cancelled() {
            return Err(ClippingError::Cancelled);
        }
        let output = output_dir.join(format!("{name_prefix}clip_{:03}.mp4", index + 1));
        render_one(ffmpeg, source, &output, clip)?;
        outputs.push(output);
        on_progress(index + 1, candidates.len());
    }
    Ok(outputs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate() -> ClipCandidate {
        ClipCandidate {
            id: "clip_a_b_c".into(), title: "t".into(),
            hook_start: 1.0, hook_end: 5.0, body_start: 6.0, body_end: 30.0,
            ending_start: 31.0, ending_end: 35.0, duration: 34.0,
            hook_score: 0.8, body_score: 0.8, ending_score: 0.8, flow_score: 0.9,
            total_score: 0.8, status: "preview".into(), transcript_snippet: "s".into(),
            hook_text: "h".into(), body_text: "b".into(), ending_text: "e".into(),
            segment_ids: vec![], story_name: None,
        }
    }

    #[test]
    fn args_match_the_python_concat_recipe() {
        let args = render_args(
            Path::new("ffmpeg"), Path::new("source.mp4"), Path::new("out.mp4"), &candidate(),
        );
        let text: Vec<String> = args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(text[0], "ffmpeg");
        assert_eq!(text[1], "-y");
        assert!(text.windows(4).any(|w| w == ["-ss", "1", "-to", "5"]));
        assert!(text.iter().any(|a| a.contains("concat=n=3:v=1:a=1[outv][outa]")));
        assert!(text.ends_with(&["-b:a".to_string(), "128k".to_string(), "out.mp4".to_string()]));
    }

    #[test]
    fn invalid_ranges_fail_closed() {
        let mut invalid = candidate();
        invalid.hook_start = 10.0;
        invalid.hook_end = 5.0;
        assert!(validate_ranges(&invalid).is_err());
    }
}
