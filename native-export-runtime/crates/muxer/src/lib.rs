use anyhow::{Context, Result};
use ner_encoder::EncodedChunk;
use ner_protocol::messages::ColorRange;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use tokio_util::sync::CancellationToken;
use tracing::{debug, info};

// FFmpeg/ffprobe resolution is centralized in `ner_decoder::resolve_tool`
// (env override, bundled-next-to-exe, filesystem PATH scan, unix paths,
// where/which) so decode, mux and the native app use ONE resolver (Rule A).
pub fn find_ffmpeg() -> Result<String> {
    ner_decoder::find_ffmpeg()
}

pub fn find_ffprobe() -> Result<String> {
    ner_decoder::find_ffprobe()
}

pub struct Mp4Muxer {
    width: u32,
    height: u32,
    fps: u32,
    color_range: ColorRange,
}

impl Mp4Muxer {
    pub fn new(width: u32, height: u32, fps: u32) -> Self {
        Self {
            width,
            height,
            fps,
            color_range: ColorRange::Full,
        }
    }

    /// Set the color range for ffmpeg encoding metadata.
    pub fn with_color_range(mut self, range: ColorRange) -> Self {
        self.color_range = range;
        self
    }

    /// Mux video frames and optional audio into an MP4 file.
    /// Writes to a temp file first, then atomically renames on success.
    pub fn mux(
        &self,
        frames: &[EncodedChunk],
        audio_samples: Option<&[f32]>,
        audio_sample_rate: u32,
        audio_channels: u16,
        output_path: &str,
        cancel_token: Option<&CancellationToken>,
    ) -> Result<()> {
        if frames.is_empty() {
            anyhow::bail!("No frames to mux");
        }

        let output = Path::new(output_path);
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent).context("Failed to create output directory")?;
        }

        // Atomic write: write to temp file, rename on success
        let tmp_path = output.with_extension("mp4.tmp");

        if let Some(token) = cancel_token {
            if token.is_cancelled() {
                anyhow::bail!("Export cancelled");
            }
        }

        // Write audio to temp file if provided
        let audio_file = if let Some(samples) = audio_samples {
            if !samples.is_empty() {
                let wav_path = output
                    .parent()
                    .unwrap_or(Path::new("."))
                    .join("audio_temp.wav");
                write_wav(&wav_path, samples, audio_sample_rate, audio_channels)?;
                Some(wav_path)
            } else {
                None
            }
        } else {
            None
        };

        if let Some(token) = cancel_token {
            if token.is_cancelled() {
                cleanup_temp(&audio_file);
                anyhow::bail!("Export cancelled");
            }
        }

        let ffmpeg_path = find_ffmpeg().context("ffmpeg not found for muxing")?;

        // Try streaming pipe first (faster, no PNG intermediates)
        match self.mux_streaming(frames, audio_file.as_deref(), &tmp_path, &ffmpeg_path) {
            Ok(()) => {
                // Atomic rename: temp → final
                fs::rename(&tmp_path, output).context("Failed to rename temp file to output")?;
                info!("MP4 created (streaming): {}", output_path);
                Ok(())
            }
            Err(e) => {
                debug!("Streaming mux failed ({}), falling back to PNG sequence", e);
                // Fallback: PNG sequence method
                self.mux_png_fallback(frames, audio_file.as_deref(), &tmp_path, &ffmpeg_path)?;
                fs::rename(&tmp_path, output).context("Failed to rename temp file to output")?;
                info!("MP4 created (PNG fallback): {}", output_path);
                Ok(())
            }
        }
    }

    /// Stream raw RGBA frames to ffmpeg stdin (no PNG intermediates).
    fn mux_streaming(
        &self,
        frames: &[EncodedChunk],
        audio_path: Option<&Path>,
        output_path: &Path,
        ffmpeg_path: &str,
    ) -> Result<()> {
        let mut cmd = Command::new(ffmpeg_path);
        cmd.arg("-y")
            .arg("-f")
            .arg("rawvideo")
            .arg("-pix_fmt")
            .arg("rgba")
            .arg("-s")
            .arg(format!("{}x{}", self.width, self.height))
            .arg("-framerate")
            .arg(self.fps.to_string())
            .arg("-i")
            .arg("pipe:0");

        if let Some(audio) = audio_path {
            cmd.arg("-i").arg(audio);
        }

        cmd.arg("-c:v")
            .arg("libx264")
            .arg("-pix_fmt")
            .arg("yuv420p")
            .arg("-crf")
            .arg("18")
            .arg("-preset")
            .arg("ultrafast");

        // Color range metadata for sRGB/PC content
        match self.color_range {
            ColorRange::Full => {
                cmd.arg("-color_range").arg("pc");
            }
            ColorRange::Limited => {
                cmd.arg("-color_range").arg("tv");
            }
        }

        if audio_path.is_some() {
            cmd.arg("-c:a").arg("aac").arg("-b:a").arg("192k");
        } else {
            cmd.arg("-an");
        }

        cmd.arg("-f").arg("mp4");

        cmd.arg(output_path)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());

        let mut child = cmd
            .spawn()
            .context("Failed to spawn ffmpeg for streaming mux")?;

        let stdin = child
            .stdin
            .as_mut()
            .context("Failed to open ffmpeg stdin")?;

        use std::io::Write;
        for frame in frames {
            stdin
                .write_all(&frame.rgba)
                .context("Failed to write frame to ffmpeg stdin")?;
        }

        let status = child
            .wait()
            .context("Failed to wait for ffmpeg streaming mux")?;

        if !status.success() {
            anyhow::bail!("ffmpeg streaming mux failed with status: {}", status);
        }

        Ok(())
    }

    /// Fallback: write PNGs to disk, then invoke ffmpeg (original method).
    fn mux_png_fallback(
        &self,
        frames: &[EncodedChunk],
        audio_path: Option<&Path>,
        output_path: &Path,
        ffmpeg_path: &str,
    ) -> Result<()> {
        let temp_dir = tempfile::tempdir().context("Failed to create temp directory")?;
        let frames_dir = temp_dir.path().join("frames");
        fs::create_dir_all(&frames_dir).context("Failed to create frames directory")?;

        debug!("Writing {} frames as PNGs (fallback)", frames.len());
        for (i, frame) in frames.iter().enumerate() {
            let png_path = frames_dir.join(format!("frame_{:06}.png", i));
            let img = image::RgbaImage::from_raw(frame.width, frame.height, frame.rgba.clone())
                .context("Failed to create image from frame data")?;
            img.save(&png_path)
                .with_context(|| format!("Failed to save frame {}: {}", i, png_path.display()))?;
        }

        let mut cmd = Command::new(ffmpeg_path);
        cmd.arg("-y")
            .arg("-framerate")
            .arg(self.fps.to_string())
            .arg("-i")
            .arg(frames_dir.join("frame_%06d.png"));

        if let Some(audio) = audio_path {
            cmd.arg("-i").arg(audio);
        }

        cmd.arg("-c:v")
            .arg("libx264")
            .arg("-pix_fmt")
            .arg("yuv420p")
            .arg("-crf")
            .arg("18")
            .arg("-preset")
            .arg("medium");

        // Color range metadata for sRGB/PC content
        match self.color_range {
            ColorRange::Full => {
                cmd.arg("-color_range").arg("pc");
            }
            ColorRange::Limited => {
                cmd.arg("-color_range").arg("tv");
            }
        }

        if audio_path.is_some() {
            cmd.arg("-c:a").arg("aac").arg("-b:a").arg("192k");
        } else {
            cmd.arg("-an");
        }

        cmd.arg("-f").arg("mp4");
        cmd.arg(output_path);

        let output = cmd
            .output()
            .context("Failed to execute ffmpeg for PNG fallback")?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            anyhow::bail!("ffmpeg PNG fallback failed: {}", stderr);
        }

        Ok(())
    }
}

impl Mp4Muxer {
    /// Begin a streaming encode: spawns ffmpeg reading raw RGBA from stdin and
    /// writes straight to a temp MP4. Frames are piped one at a time by the
    /// caller (`StreamHandle::write_frame`) so memory stays constant regardless
    /// of project length — the interactive desktop export path uses this.
    /// `finish()` renames the temp file onto the final path atomically.
    ///
    /// `deterministic` adds `-threads 1` so repeated exports of identical
    /// input produce identical output bytes (Phase 9/20 determinism gate).
    pub fn begin_stream(
        &self,
        audio: Option<(&[f32], u32, u16)>,
        output_path: &str,
        deterministic: bool,
    ) -> Result<StreamHandle> {
        let output = Path::new(output_path);
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent).context("Failed to create output directory")?;
        }
        let tmp_path = output.with_extension("mp4.stream.tmp");
        let _ = fs::remove_file(&tmp_path);

        let audio_file = if let Some((samples, sr, ch)) = audio {
            if !samples.is_empty() {
                let wav_path = output
                    .parent()
                    .unwrap_or(Path::new("."))
                    .join(format!("audio_stream_{}.wav", std::process::id()));
                write_wav(&wav_path, samples, sr, ch)?;
                Some(wav_path)
            } else {
                None
            }
        } else {
            None
        };

        let ffmpeg_path = find_ffmpeg().context("ffmpeg not found for streaming encode")?;
        let mut cmd = Command::new(ffmpeg_path);
        cmd.arg("-y")
            .arg("-f")
            .arg("rawvideo")
            .arg("-pix_fmt")
            .arg("rgba")
            .arg("-s")
            .arg(format!("{}x{}", self.width, self.height))
            .arg("-framerate")
            .arg(self.fps.to_string())
            .arg("-i")
            .arg("pipe:0");
        if let Some(audio) = &audio_file {
            cmd.arg("-i").arg(audio);
        }
        cmd.arg("-c:v")
            .arg("libx264")
            .arg("-pix_fmt")
            .arg("yuv420p")
            .arg("-crf")
            .arg("18")
            .arg("-preset")
            .arg("ultrafast");
        if deterministic {
            // Single-threaded x264 → byte-identical output for identical input.
            cmd.arg("-threads").arg("1");
        }
        match self.color_range {
            ColorRange::Full => {
                cmd.arg("-color_range").arg("pc");
            }
            ColorRange::Limited => {
                cmd.arg("-color_range").arg("tv");
            }
        }
        if audio_file.is_some() {
            cmd.arg("-c:a").arg("aac").arg("-b:a").arg("192k");
        } else {
            cmd.arg("-an");
        }
        cmd.arg("-f").arg("mp4");
        cmd.arg(&tmp_path)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());

        let mut child = cmd
            .spawn()
            .context("Failed to spawn ffmpeg for streaming encode")?;
        let stdin = child.stdin.take().context("Failed to open ffmpeg stdin")?;
        Ok(StreamHandle {
            child: Some(child),
            stdin: Some(stdin),
            tmp_path,
            final_path: output.to_path_buf(),
            audio_file,
            frame_bytes: (self.width * self.height * 4) as usize,
        })
    }
}

/// Handle for an in-flight [`Mp4Muxer::begin_stream`] encode.
pub struct StreamHandle {
    child: Option<std::process::Child>,
    stdin: Option<std::process::ChildStdin>,
    tmp_path: std::path::PathBuf,
    final_path: std::path::PathBuf,
    audio_file: Option<std::path::PathBuf>,
    frame_bytes: usize,
}

impl StreamHandle {
    /// Pipe one RGBA frame to the encoder.
    pub fn write_frame(&mut self, rgba: &[u8]) -> Result<()> {
        use std::io::Write;
        anyhow::ensure!(
            rgba.len() >= self.frame_bytes,
            "frame size mismatch: expected {} bytes, got {}",
            self.frame_bytes,
            rgba.len()
        );
        let stdin = self
            .stdin
            .as_mut()
            .context("stream already finished or aborted")?;
        stdin
            .write_all(&rgba[..self.frame_bytes])
            .context("Failed to write frame to ffmpeg stdin (encoder may have died)")?;
        Ok(())
    }

    /// Close stdin, wait for ffmpeg, verify, and atomically rename to the
    /// final path. Returns Err (and cleans up) when cancelled or failed.
    pub fn finish(mut self) -> Result<std::path::PathBuf> {
        self.drop_stdin();
        let mut child = self.child.take().context("stream already finished")?;
        let status = child
            .wait_with_output()
            .context("Failed to wait for ffmpeg streaming encode")?;
        self.cleanup_audio();
        anyhow::ensure!(
            status.status.success(),
            "ffmpeg streaming encode failed: {}",
            String::from_utf8_lossy(&status.stderr)
        );
        fs::rename(&self.tmp_path, &self.final_path).context("Failed to finalize output file")?;
        info!("MP4 created (streaming): {}", self.final_path.display());
        Ok(self.final_path.clone())
    }

    /// Abort the encode, killing ffmpeg and removing partial files.
    pub fn abort(mut self) {
        if let Some(child) = self.child.as_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = fs::remove_file(&self.tmp_path);
        self.cleanup_audio();
    }

    pub fn is_alive(&mut self) -> bool {
        match self.child.as_mut() {
            Some(c) => matches!(c.try_wait(), Ok(None)),
            None => false,
        }
    }

    fn drop_stdin(&mut self) {
        // Explicitly drop the write end so ffmpeg sees EOF.
        let _ = self.stdin.take();
    }

    fn cleanup_audio(&mut self) {
        if let Some(wav) = self.audio_file.take() {
            let _ = fs::remove_file(wav);
        }
    }
}

impl Mp4Muxer {
    /// Mux RGBA frames to a ProRes 4444 MOV with alpha (for connector bakes).
    /// Uses prores_ks, profile 4444, yuva444p10le — Premiere/Resolve import this with alpha preserved.
    pub fn mux_prores(
        &self,
        frames: &[EncodedChunk],
        output_path: &str,
        cancel_token: Option<&CancellationToken>,
    ) -> Result<()> {
        if frames.is_empty() {
            anyhow::bail!("No frames to mux for ProRes");
        }
        let output = Path::new(output_path);
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent).context("Failed to create output directory")?;
        }
        let tmp_path = output.with_extension("mov.tmp");
        if let Some(token) = cancel_token {
            if token.is_cancelled() {
                anyhow::bail!("Bake cancelled");
            }
        }
        let ffmpeg_path = find_ffmpeg().context("ffmpeg not found for ProRes mux")?;
        // Try streaming raw RGBA → prores_ks
        match self.mux_prores_streaming(frames, &tmp_path, &ffmpeg_path) {
            Ok(()) => {
                fs::rename(&tmp_path, output).context("Failed to rename ProRes temp file")?;
                info!("ProRes MOV created: {}", output_path);
                Ok(())
            }
            Err(e) => {
                debug!("ProRes streaming mux failed ({}), falling back to PNG", e);
                self.mux_prores_png_fallback(frames, &tmp_path, &ffmpeg_path)?;
                fs::rename(&tmp_path, output).context("Failed to rename ProRes temp file")?;
                info!("ProRes MOV created (PNG fallback): {}", output_path);
                Ok(())
            }
        }
    }

    fn mux_prores_streaming(
        &self,
        frames: &[EncodedChunk],
        output_path: &Path,
        ffmpeg_path: &str,
    ) -> Result<()> {
        let mut cmd = Command::new(ffmpeg_path);
        cmd.arg("-y")
            .arg("-f")
            .arg("rawvideo")
            .arg("-pix_fmt")
            .arg("rgba")
            .arg("-s")
            .arg(format!("{}x{}", self.width, self.height))
            .arg("-framerate")
            .arg(self.fps.to_string())
            .arg("-i")
            .arg("pipe:0")
            .arg("-c:v")
            .arg("prores_ks")
            .arg("-profile:v")
            .arg("4444")
            .arg("-pix_fmt")
            .arg("yuva444p10le")
            .arg("-alpha_bits")
            .arg("16")
            .arg("-f")
            .arg("mov")
            .arg(output_path)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        let mut child = cmd
            .spawn()
            .context("Failed to spawn ffmpeg for ProRes streaming")?;
        let stdin = child
            .stdin
            .as_mut()
            .context("Failed to open ffmpeg stdin")?;
        use std::io::Write;
        for frame in frames {
            stdin
                .write_all(&frame.rgba)
                .context("Failed to write frame to ffmpeg")?;
        }
        drop(stdin);
        let output = child
            .wait_with_output()
            .context("Failed to wait for ffmpeg ProRes")?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            anyhow::bail!("ffmpeg ProRes streaming failed: {}", stderr);
        }
        Ok(())
    }

    fn mux_prores_png_fallback(
        &self,
        frames: &[EncodedChunk],
        output_path: &Path,
        ffmpeg_path: &str,
    ) -> Result<()> {
        let temp_dir = tempfile::tempdir().context("Failed to create temp directory")?;
        let frames_dir = temp_dir.path().join("frames");
        fs::create_dir_all(&frames_dir).context("Failed to create frames directory")?;
        for (i, frame) in frames.iter().enumerate() {
            let png_path = frames_dir.join(format!("frame_{:06}.png", i));
            let img = image::RgbaImage::from_raw(frame.width, frame.height, frame.rgba.clone())
                .context("Failed to create image from frame data")?;
            img.save(&png_path)
                .with_context(|| format!("Failed to save frame {}", i))?;
        }
        let mut cmd = Command::new(ffmpeg_path);
        cmd.arg("-y")
            .arg("-framerate")
            .arg(self.fps.to_string())
            .arg("-i")
            .arg(frames_dir.join("frame_%06d.png"))
            .arg("-c:v")
            .arg("prores_ks")
            .arg("-profile:v")
            .arg("4444")
            .arg("-pix_fmt")
            .arg("yuva444p10le")
            .arg("-alpha_bits")
            .arg("16")
            .arg("-f")
            .arg("mov")
            .arg(output_path);
        let output = cmd
            .output()
            .context("Failed to execute ffmpeg for ProRes PNG fallback")?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            anyhow::bail!("ffmpeg ProRes PNG fallback failed: {}", stderr);
        }
        Ok(())
    }
}

fn cleanup_temp(audio_file: &Option<std::path::PathBuf>) {
    if let Some(path) = audio_file {
        let _ = fs::remove_file(path);
    }
}

/// Write interleaved f32 samples to a WAV file.
fn write_wav(path: &Path, samples: &[f32], sample_rate: u32, channels: u16) -> Result<()> {
    use std::io::Write;

    let bits_per_sample = 16u16;
    let byte_rate = sample_rate * channels as u32 * bits_per_sample as u32 / 8;
    let block_align = channels * bits_per_sample / 8;
    let data_size = (samples.len() * 2) as u32;

    let mut file = fs::File::create(path).context("Failed to create WAV file")?;

    file.write_all(b"RIFF")?;
    file.write_all(&(36 + data_size).to_le_bytes())?;
    file.write_all(b"WAVE")?;

    file.write_all(b"fmt ")?;
    file.write_all(&16u32.to_le_bytes())?;
    file.write_all(&1u16.to_le_bytes())?;
    file.write_all(&channels.to_le_bytes())?;
    file.write_all(&sample_rate.to_le_bytes())?;
    file.write_all(&byte_rate.to_le_bytes())?;
    file.write_all(&block_align.to_le_bytes())?;
    file.write_all(&bits_per_sample.to_le_bytes())?;

    file.write_all(b"data")?;
    file.write_all(&data_size.to_le_bytes())?;

    for &sample in samples {
        let clamped = sample.clamp(-1.0, 1.0);
        let pcm = (clamped * i16::MAX as f32) as i16;
        file.write_all(&pcm.to_le_bytes())?;
    }

    Ok(())
}
