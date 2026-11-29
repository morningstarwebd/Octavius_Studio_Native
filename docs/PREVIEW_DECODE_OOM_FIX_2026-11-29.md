# Preview decode OOM crash — debug report (2026-11-29)

## Symptom

Editor aborted during native preview while opening frame 0 of a 720x1280 H.264 clip:

```
[DECODE] Hardware acceleration failed ... falling back to CPU software decoding
[DECODE] attempt=1/3 ... FAILED
[MEDIA_DECODE] decoded=false error=still acquisition rejected: DecodeFailed fallback=create_blank_texture reason=decode_failed
memory allocation of 3686400 bytes failed
exit code 0xc0000409 (STATUS_STACK_BUFFER_OVERRUN)
```

`preview frame fetch failed: ... DecodeError` was surfaced in the browser. The asset URL (`http://asset.localhost/C%3A%5C...`) resolves correctly; the file exists and ffprobe reports a valid 30.56 s H.264 720x1280 stream. 3,686,400 = 720 * 1280 * 4 RGBA bytes.

## Root cause

Two problems on the decode-failure path, not a URL bug and not a Source Monitor regression:

1. `rust/export/crates/decoder/src/video_provider.rs` used `-threads 0` for every CPU fallback rung after hardware acceleration failed. On this memory-constrained box, ffmpeg expands to all cores and exhausts the process heap.
2. `rust/export/crates/gpu/src/executor/passes.rs::create_blank_texture` then allocated a full `w*h*4` CPU buffer (3.5 MiB for this clip) for the black fallback texture. With the heap exhausted, Rust's allocation failure handler aborts the process. `catch_unwind` cannot catch an allocation abort, so the carefully propagated `DecodeFailed` error never reached the UI as a normal error before the process died.

The asset URL decoders (`octavius-media/src/source.rs`, `decoder/src/asset_store.rs`) correctly turn `%3A`/`%5C` into `C:\...`; the log reached ffmpeg with a real path, so path resolution is excluded.

## Fix

- `video_provider.rs`: CPU fallback now uses a bounded thread count (`cpu_decode_threads()`, default 2, capped at 4, optional `OCTAVIUS_CPU_DECODE_THREADS` override). `-threads 0` is gone from the decoder.
- `passes.rs`: `create_blank_texture` clears the render target with `wgpu::CommandEncoder::clear_texture` instead of allocating and uploading a full-frame CPU RGBA buffer. The texture already has `COPY_DST`, so no new usage flags are needed.

Two files changed; both fixes are on the failure path, so successful decodes are unaffected.

## Evidence

- `cargo check --manifest-path rust/export/Cargo.toml -p ner-gpu -p ner-decoder -j 1`: finished with 0 errors.
- `cargo test --manifest-path rust/export/Cargo.toml -p ner-decoder cpu_decode_threads -j 1`: 1 passed, 0 failed (new `cpu_decode_threads_is_bounded` test).
- `cargo test --manifest-path rust/export/Cargo.toml -p ner-gpu --lib -j 1`: 17 passed, 0 failed.
- Manual ffmpeg check on the exact failing file with `-threads 2`: produced exactly 3,686,400 RGBA bytes, exit 0.

## Remaining limitations

- The original hardware decode failure still logs a `DecodeError`; with the fix it stays a typed preview error and the monitor keeps its last frame instead of aborting. We did not run a GUI click-driver reproduction in this session.
- `apps/desktop/scripts/dev.mjs` (untracked local mitigation) still forces `OCTAVIUS_HWACCEL=cuda`. It is harmless with the bounded fallback, but the forced value can still be wrong on a busy GPU.
- `octavius-media/src/source.rs` does not strip `?`/`#` from asset URLs, unlike the export decoder's `asset_store.rs`. Not involved here (no query string), recorded as separate hardening.

Status: DONE_WITH_CONCERNS (root cause found and fixed, Rust checks/tests pass; live GUI reproduction not run).

## Follow-up (same-day, after a live play session)

The `clear_texture` half of this fix was **incomplete and actively harmful**.
`device.rs:130` requests `Features::empty()`, so every call to
`CommandEncoder::clear_texture` raised a wgpu validation error:
"To use clear_texture the CLEAR_TEXTURE feature needs to be enabled".
On live playback with decoder misses, this fired on every frame and flooded the
dev terminal; the Node dev process ultimately died with
`FATAL ERROR: MarkCompactCollector: young object promotion failed ... heap out of memory`.

Fixed by clearing the texture with a zero-draw render pass
(`LoadOp::Clear` + `StoreOp::Store`) in
`rust/export/crates/gpu/src/executor/passes.rs::create_blank_texture`. This needs
no optional wgpu feature and still allocates no full-frame CPU buffer, so the
original OOM protection is preserved. Verified: `cargo check -p ner-gpu` clean;
`cargo test -p ner-gpu --lib` 17 passed / 0 failed. No GUI rerun in this session.
