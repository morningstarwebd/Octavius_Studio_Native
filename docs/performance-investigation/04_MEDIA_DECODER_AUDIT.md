# 04 — Media Source and Decoder Audit

## Findings

### DEC-001 — Out-of-Process `ffmpeg` Subprocess + Raw RGBA Stdout Pipe per Video Stream
- **Status**: CONFIRMED BOTTLENECK
- **Severity**: Critical | **Classification**: Decoder bottleneck / Memory bandwidth / IPC overhead
- **Source**: `rust/export/crates/decoder/src/streaming/process.rs:61-230, 329-372`
- **Technical Cause**: `StreamingVideoProvider::spawn_stream` spawns an external `ffmpeg.exe` child process (`-f rawvideo -pix_fmt rgba -`), runs `-vf scale=W:H` and YUV->RGBA conversion inside `ffmpeg`, and reads raw uncompressed RGBA8 frames (`W * H * 4` bytes/frame) over an OS `stdout` pipe in `reader_loop` (allocating `vec![0u8; frame_bytes]` per frame).
- **Impact**:
  1. Every seek miss / stream respawn pays OS process spawn + FFmpeg demuxer/decoder init latency.
  2. Piping uncompressed RGBA8 (e.g., 1920x1080x4 = ~8.3 MB/frame; ~500 MB/s at 60fps) through an OS pipe + `vec!` heap allocation per frame saturates memory bandwidth and allocator.
  3. Multiple overlapping clips or transitions spawn multiple concurrent `ffmpeg` child processes (`slots.rs`).
- **Correction**: Migrate from out-of-process `ffmpeg` stdout piping to in-process `libavcodec`/`libavformat` (or Media Foundation / D3D11VA zero-copy NV12 textures uploaded directly to wgpu for GPU YUV->RGBA conversion).

### DEC-002 — Software Decode Forced in Dev (`OCTAVIUS_HWACCEL=none`) & Disabled by Default in Prod
- **Status**: CONFIRMED CONFIGURATION / BOTTLENECK
- **Severity**: High | **Classification**: Decoder bottleneck / CPU bottleneck
- **Source**:
  - `apps/desktop/scripts/dev.mjs:12-14` (`OCTAVIUS_HWACCEL = "none"`)
  - `rust/export/crates/decoder/src/streaming/process.rs:107-144` (`OCTAVIUS_PREVIEW_HWACCEL` defaults to software decode with 1..=4 threads)
- **Technical Cause**: Because `StreamingVideoProvider` requires CPU RGBA8 over `stdout`, enabling `-hwaccel cuda|d3d11va` forces a GPU->CPU->pipe->GPU bounce that measured slower (0.21x) than software decode. Software decode is capped at 1..=4 threads to avoid OOM, which limits 4K and high-FPS (60/120fps) decode throughput.
- **Correction**: Hardware decode is only beneficial when paired with zero-copy GPU surface sharing (NV12/P010 -> wgpu) rather than `stdout` RGBA8 pipes.

### DEC-003 — `reader_loop` Allocates a Fresh `Vec<u8>` per Decoded Frame
- **Status**: CONFIRMED BOTTLENECK
- **Severity**: Medium | **Classification**: Memory allocation
- **Source**: `rust/export/crates/decoder/src/streaming/process.rs:340`
- **Technical Cause**: `let mut data = vec![0u8; frame_bytes];` allocates and zero-initializes ~8.3 MB (1080p) on every single decoded frame instead of reusing a bounded buffer pool.
