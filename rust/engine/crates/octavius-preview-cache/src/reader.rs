//! The preview segment reader.
//!
//! # Seek cost — stated plainly
//!
//! The decoder is a rawvideo pipe and a pipe is SEQUENTIAL. All-intra
//! encoding (`-g 1 -bf 0`) removes the GOP dependency — every frame is
//! independently decodable — but it does NOT make the pipe seekable.
//!
//! Reaching ordinal `k` therefore requires decoding and discarding `k`
//! frames from the segment start. For a two-second chunk at 30 fps the
//! worst case is 60 decode-and-discard steps, roughly 30 ms on the reader
//! worker.
//!
//! That cost is BOUNDED, is paid on the reader worker, and is invisible to
//! the viewer: the playback hot path simply misses the cache for those
//! frames and renders them live. The reader is never called from the live
//! render worker.
//!
//! A direct indexed decoder would remove the cost, but it is a separate
//! optimization and it is NOT assumed here.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};

use crate::codec::PreviewCodecPolicy;
use crate::error::PreviewError;

/// One decoded frame.
#[derive(Debug, Clone)]
pub struct DecodedFrame {
    /// The RGBA pixels, tightly packed.
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// A persistent sequential reader over one segment.
pub struct SegmentSequentialReader {
    child: Option<Child>,
    stdout: Option<ChildStdout>,
    frame_bytes: usize,
    next_ordinal: u64,
    width: u32,
    height: u32,
    path: PathBuf,
    ffmpeg: PathBuf,
    codec: PreviewCodecPolicy,
}

impl SegmentSequentialReader {
    /// Open a reader over `path`.
    pub fn open(
        ffmpeg: &Path,
        path: &Path,
        width: u32,
        height: u32,
        codec: &PreviewCodecPolicy,
    ) -> Result<Self, PreviewError> {
        let (child, stdout) = spawn_decoder(ffmpeg, path, codec)?;

        Ok(Self {
            child: Some(child),
            stdout: Some(stdout),
            frame_bytes: width as usize * height as usize * 4,
            next_ordinal: 0,
            width,
            height,
            path: path.to_path_buf(),
            ffmpeg: ffmpeg.to_path_buf(),
            codec: codec.clone(),
        })
    }

    /// The ordinal the reader will decode next.
    pub fn next_ordinal(&self) -> u64 {
        self.next_ordinal
    }

    /// The segment's path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Read one frame's bytes.
    fn read_frame_bytes(&mut self) -> Result<Vec<u8>, PreviewError> {
        let stdout = self.stdout.as_mut().ok_or_else(|| {
            PreviewError::DecoderFailed("the decoder stdout was already closed".into())
        })?;
        // Fallible allocation (same defect class as the shell-side
        // preview_cache_read/insert copies): an infallible
        // `vec![0u8; frame_bytes]` aborts the process under memory
        // pressure (panic=abort). Reserve first; on failure surface a
        // decode error the caller already handles as "serve live".
        let mut buffer: Vec<u8> = Vec::new();
        if let Err(err) = buffer.try_reserve_exact(self.frame_bytes) {
            ner_protocol::resource_pressure::record_allocation_pressure(
                ner_protocol::resource_pressure::AllocationPressure {
                    tag: "preview_reader_decode",
                    requested_bytes: self.frame_bytes,
                },
            );
            return Err(PreviewError::DecoderFailed(format!(
                "frame buffer allocation failed ({err}); {} bytes requested",
                self.frame_bytes
            )));
        }
        buffer.resize(self.frame_bytes, 0);
        let mut filled = 0usize;
        while filled < self.frame_bytes {
            let read = stdout
                .read(&mut buffer[filled..])
                .map_err(|e| PreviewError::DecoderFailed(format!("read frame: {e}")))?;
            if read == 0 {
                return Err(PreviewError::DecoderFailed(
                    "the decoder stream ended early".into(),
                ));
            }
            filled += read;
        }
        Ok(buffer)
    }

    /// Advance to `ordinal` and return the frame AT that ordinal.
    ///
    /// Blocking. This is the READER WORKER's method, never the playback
    /// hot path's.
    pub fn frame_at(&mut self, ordinal: u64) -> Result<DecodedFrame, PreviewError> {
        if ordinal < self.next_ordinal {
            // A backward seek: the pipe cannot rewind. Restart and skip
            // forward from the segment start.
            self.restart()?;
        }
        while self.next_ordinal < ordinal {
            self.read_frame_bytes()?;
            self.next_ordinal += 1;
        }
        let rgba = self.read_frame_bytes()?;
        self.next_ordinal += 1;
        Ok(DecodedFrame {
            rgba,
            width: self.width,
            height: self.height,
        })
    }

    /// Restart the pipe from the segment start.
    fn restart(&mut self) -> Result<(), PreviewError> {
        let (child, stdout) = spawn_decoder(&self.ffmpeg, &self.path, &self.codec)?;
        self.kill_child();
        self.child = Some(child);
        self.stdout = Some(stdout);
        self.next_ordinal = 0;
        Ok(())
    }

    /// Close the decoder.
    pub fn close(&mut self) {
        self.kill_child();
        self.stdout = None;
    }

    fn kill_child(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for SegmentSequentialReader {
    fn drop(&mut self) {
        self.kill_child();
    }
}

fn spawn_decoder(
    ffmpeg: &Path,
    path: &Path,
    codec: &PreviewCodecPolicy,
) -> Result<(Child, ChildStdout), PreviewError> {
    let mut cmd = Command::new(ffmpeg);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd.args(codec.decoder_argv(path));
    spawn_decoder_from(cmd)
}

/// The ONE stdio configuration for segment decode children.
///
/// stderr is NULL, not piped: nothing ever consumed the piped stream, and a
/// child that filled the pipe blocked forever while this reader waited on
/// stdout (reproduced by the controlled-child test). Null means the OS
/// discards the writes, so the child can never block, no drain thread or
/// buffer is needed, and memory retention is zero by construction. If
/// diagnostics are ever wanted here, they must come with a bounded,
/// lifecycle-owned drain - never a bare `piped()`.
///
/// Split out so the configuration is exercised by the controlled-child
/// lifecycle tests without a real ffmpeg.
fn spawn_decoder_from(mut cmd: Command) -> Result<(Child, ChildStdout), PreviewError> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| PreviewError::DecoderFailed(format!("spawn ffmpeg: {e}")))?;
    let Some(stdout) = child.stdout.take() else {
        // Never leave a spawned child running on an early parent error.
        let _ = child.kill();
        let _ = child.wait();
        return Err(PreviewError::DecoderFailed(
            "ffmpeg did not expose a stdout pipe".into(),
        ));
    };
    Ok((child, stdout))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encoder::PreviewSegmentEncoder;
    use crate::fps::FpsKey;

    // ─── stderr pipe-lifecycle regression ────────────────────────────────
    //
    // These drive the REAL spawn configuration and reader through a
    // controlled child (this test binary re-executed with a mode env var).
    // The child floods stderr past pipe capacity while writing marker
    // bytes to stdout; a piped-but-undrained stderr deadlocks it.

    const CHILD_MODE_ENV: &str = "OCTAVIUS_SEGMENT_READER_CHILD";
    const CHILD_SENTINEL_ENV: &str = "OCTAVIUS_SEGMENT_READER_SENTINEL";
    const MARKER_LEN: usize = 64;

    fn serial_lock() -> std::sync::MutexGuard<'static, ()> {
        static LOCK: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
        LOCK.get_or_init(|| std::sync::Mutex::new(()))
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }

    /// Child entry point. Returns immediately in a normal test run; when a
    /// parent spawns this binary with a mode set it acts as the decode child
    /// and always terminates the process. A watchdog caps every mode.
    #[test]
    fn segment_reader_stderr_child_entry() {
        let Some(mode) = std::env::var_os(CHILD_MODE_ENV) else {
            return;
        };
        let mode = mode.to_string_lossy().into_owned();
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(10));
            std::process::exit(9);
        });
        use std::io::Write as _;
        let mut out = std::io::stdout().lock();
        let mut err = std::io::stderr().lock();
        let flood = |err: &mut std::io::StderrLock<'_>| {
            for _ in 0..64 {
                let _ = err.write_all(&[b'E'; 4096]);
                let _ = err.flush();
            }
        };
        match mode.as_str() {
            // 256 KiB stderr BEFORE any frame, marker frames, more stderr.
            "flood" => {
                flood(&mut err);
                for i in 0..3u8 {
                    let _ = out.write_all(&[0x10 + i; MARKER_LEN]);
                    let _ = out.flush();
                }
                flood(&mut err);
                std::process::exit(5);
            }
            // One marker frame, then a non-zero exit.
            "short_exit" => {
                let _ = out.write_all(&[0x20; MARKER_LEN]);
                let _ = out.flush();
                std::process::exit(3);
            }
            // Lives 2 s; writes a sentinel only if it survives that long.
            "sentinel" => {
                std::thread::sleep(std::time::Duration::from_secs(2));
                if let Ok(path) = std::env::var(CHILD_SENTINEL_ENV) {
                    let _ = std::fs::write(path, b"alive");
                }
                std::process::exit(0);
            }
            _ => std::process::exit(8),
        }
    }

    /// Spawn this test binary as a decode child through the PRODUCTION stdio
    /// configuration, then wrap it in the real reader (1 byte per "frame" so
    /// every stdout byte, harness text included, can be collected).
    fn spawn_child_reader(mode: &str, sentinel: Option<&Path>) -> SegmentSequentialReader {
        let exe = std::env::current_exe().expect("test exe path");
        let (child, stdout) = {
            let _lock = serial_lock();
            std::env::set_var(CHILD_MODE_ENV, mode);
            if let Some(sentinel) = sentinel {
                std::env::set_var(CHILD_SENTINEL_ENV, sentinel);
            }
            let mut cmd = Command::new(exe);
            // Full harness path: this module is `reader::tests`, so the
            // exact name carries the parent module (unlike a crate-root
            // `tests` module).
            cmd.args([
                "--exact",
                "reader::tests::segment_reader_stderr_child_entry",
                "--nocapture",
            ]);
            let spawned = spawn_decoder_from(cmd);
            std::env::remove_var(CHILD_MODE_ENV);
            std::env::remove_var(CHILD_SENTINEL_ENV);
            spawned.expect("spawn controlled child")
        };
        SegmentSequentialReader {
            child: Some(child),
            stdout: Some(stdout),
            frame_bytes: 1,
            next_ordinal: 0,
            width: 1,
            height: 1,
            path: PathBuf::from("child.mp4"),
            ffmpeg: PathBuf::from("ffmpeg"),
            codec: PreviewCodecPolicy::ProxyH264 { crf: 18 },
        }
    }

    /// Read every byte the child produces, stopping at stream end.
    fn collect_all(reader: &mut SegmentSequentialReader) -> (Vec<u8>, Option<String>) {
        let mut all = Vec::new();
        let mut ordinal = 0u64;
        loop {
            match reader.frame_at(ordinal) {
                Ok(frame) => {
                    all.extend_from_slice(&frame.rgba);
                    ordinal += 1;
                }
                Err(e) => return (all, Some(e.to_string())),
            }
            assert!(ordinal < 1_000_000, "bounded collection");
        }
    }

    fn contains(stream: &[u8], marker: &[u8]) -> bool {
        stream.windows(marker.len()).any(|w| w == marker)
    }

    #[test]
    fn stderr_flood_does_not_deadlock_frame_delivery() {
        // 256 KiB of stderr before the first frame: far beyond any pipe
        // buffer. The reader must still deliver every marker frame.
        let mut reader = spawn_child_reader("flood", None);
        let (stream, _err) = collect_all(&mut reader);
        reader.close();
        for i in 0..3u8 {
            assert!(
                contains(&stream, &[0x10 + i; MARKER_LEN]),
                "marker frame {i} must arrive while stderr floods (got {} bytes)",
                stream.len()
            );
        }
    }

    #[test]
    fn non_zero_child_exit_is_reported_not_hung() {
        let mut reader = spawn_child_reader("short_exit", None);
        let (stream, err) = collect_all(&mut reader);
        assert!(
            contains(&stream, &[0x20; MARKER_LEN]),
            "the single marker frame is delivered before the exit"
        );
        let err = err.expect("the ended stream surfaces an error");
        assert!(
            err.contains("ended early"),
            "expected the early-end error, got: {err}"
        );
    }

    #[test]
    fn explicit_close_terminates_and_reaps_child() {
        let mut reader = spawn_child_reader("flood", None);
        reader.close();
        assert!(reader.child.is_none(), "child taken and reaped by close");
        let err = reader
            .frame_at(0)
            .expect_err("a closed reader cannot read");
        assert!(
            err.to_string().contains("already closed"),
            "got: {err}"
        );
    }

    #[test]
    fn drop_without_close_kills_the_child() {
        let sentinel = std::env::temp_dir().join(format!(
            "octavius-segment-reader-sentinel-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&sentinel);
        {
            let reader = spawn_child_reader("sentinel", Some(&sentinel));
            // Dropped immediately: the child would write the sentinel only
            // after living 2 s.
            drop(reader);
        }
        std::thread::sleep(std::time::Duration::from_secs(3));
        assert!(
            !sentinel.exists(),
            "Drop must kill the child before it can finish its work"
        );
        let _ = std::fs::remove_file(&sentinel);
    }

    #[test]
    fn encoded_canonical_chunk_can_decode_all_frames_including_marker_intervals() {
        let ffmpeg = Path::new("ffmpeg");
        let temp = std::env::temp_dir().join("test_reader_roundtrip.mp4");
        let policy = PreviewCodecPolicy::ProxyH264 { crf: 18 };
        let w = 16u32;
        let h = 16u32;
        let mut encoder = match PreviewSegmentEncoder::open(
            ffmpeg,
            &temp,
            w,
            h,
            FpsKey::from_fps(30.0).unwrap(),
            &policy,
        ) {
            Ok(e) => e,
            Err(_) => return, // if ffmpeg binary is not present in PATH in bare environment
        };

        // Write 4 distinct frames for canonical chunk [0, 4)
        for i in 0..4u8 {
            let frame = vec![i * 60; (w * h * 4) as usize];
            encoder.write_frame(&frame).unwrap();
        }
        let final_path = encoder.finish().unwrap();

        let mut reader = match SegmentSequentialReader::open(ffmpeg, &final_path, w, h, &policy) {
            Ok(r) => r,
            Err(_) => {
                let _ = std::fs::remove_file(&final_path);
                return;
            }
        };

        // Read all 4 frames in and outside marked interval (e.g. interval [1, 3))
        for ordinal in 0..4u64 {
            let decoded = reader.frame_at(ordinal).expect("frame must decode");
            assert_eq!(decoded.width, w);
            assert_eq!(decoded.height, h);
            assert_eq!(decoded.rgba.len(), (w * h * 4) as usize);
        }

        reader.close();
        let _ = std::fs::remove_file(&final_path);
    }
}
