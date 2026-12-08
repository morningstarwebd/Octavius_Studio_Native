# 09 — Performance and Stress-Test Report

Every number here is either measured in this audit (source noted as RUNTIME) or an
accepted prior measurement quoted with its source. Nothing is a target or an estimate.

## Environment

- Windows, 8 GB RAM (repo `cargo` config pins `jobs = 1` because parallel rustc
  jobs crash the link with allocation failures), high memory pressure during the
  session.
- GPU: NVIDIA GeForce GTX 1650 (Vulkan, used by wgpu) + Intel integrated GPU whose
  DXVA driver (`igd12dxva64.dll`) is involved in the hardware-decode crash.
- Runtime preview pass used software H.264 decode (`GST_PLUGIN_FEATURE_RANK`
  demotion of d3d11/d3d12/mf/dxva decoders) because hardware decode crashed
  (see 07 and 05). Production decoder selection was not changed.
- Frame budget at 30 fps: 33.3 ms; at 60 fps: 16.7 ms.

## Runtime measurements (this audit)

| Metric | Measured | Source |
|---|---|---|
| Media import, 32 KB clip.mp4 (copy+hash+probe+commit) | 116 ms total; slot wait 571 µs, probe 73 ms, copy+hash 1.7 ms, commit 0.8 ms | RUNTIME shell log `import stage timings` |
| Project asset sync after import registration | 624 µs | RUNTIME |
| Timeline edit command latency (move/trim/split/delete/undo/redo, IPC round trip incl. project read) | 9–44 ms per step | RUNTIME driver |
| Playback clock advancement | 0 → 249 ms playhead in 250 ms wall (real time) | RUNTIME |
| Render underruns, ~1.5 s software-decoded playback with 1–2 clips | 17 total (2 before playback) | RUNTIME `octavius_preview_diag` |
| Render overruns, same interval | 22 | RUNTIME supply diagnostics |
| Frames dropped as stale, same interval | 51 | RUNTIME `dropped_stale` |
| Live render total vs 33 ms budget | one sample: total 30.9 ms (`queue 3.4 + eval 0 + comp 2.6 + readback 12.7 + loop 4.4`) | RUNTIME `live overrun` log |
| Decoder warm-up timeout, cold multi-window case | layer left empty after 515 ms bounded wait | RUNTIME |
| First-frame times observed | 893 ms (cold first window), 32 ms and 83 ms (subsequent windows) | RUNTIME |

## Runtime stress findings

1. **Multi-clip same-source playback hits the decoder window cap (P2).**
   With two clips of one source live, the third cursor request was deferred:
   `decoder-cursor-capacity-exhausted: 2 live source windows are open`. Buffer
   capacity scaled to 16 (8 per window) as designed, and playback continued with
   bounded degradation. Deferrals were 6 in the observed interval.
2. **Readback is the largest render cost (12.7 ms of 30.9 ms)** in the sampled
   frame, followed by composite (2.6 ms). This is consistent with the CPU-readback
   design and the WebGPU presentation path.
3. Underruns/overruns indicate the software-decoded, memory-pressured session is
   at the edge of the 30 fps budget, not comfortably inside it.

## Accepted prior measurements (not re-run; quoted from existing records)

- PRA-09 34-clip counterbalanced A/B: average FPS control 26.1/26.7 vs candidate
  30.6/30.4 (~15% improvement), window rebuilds 3–4 vs 0, underruns 110/74 vs 39/37
  (`PRA09_34CLIP_PREVIEW_SCALABILITY_INVESTIGATION.md`). Memory inconclusive.
- Timeline insertion editability 0.2–2.2 ms; native mirror 46–543 ms
  (`TIMELINE_READINESS_AND_PROJECT_MEDIA_INVESTIGATION.md` §6.2).
- Global media slot contention: 1.08–1.40 s wait for a concurrent import behind a
  long audio extraction (same document §6.1).
- Full-clip audio extraction: 5.4 s / 242 MiB PCM (media lifecycle register F1).
- 30 MB blob import end-to-end: 4.1–7.0 s (three trials, same document).

## Heavy-project / stress scenarios NOT executed

- Large media batch imports under contention (prior evidence exists; not re-run
  tonight because the VCS/media environment and memory pressure make it unreliable
  and it was already measured).
- Heavy multitrack timeline interaction latency (hundreds of clips) in the live
  shell. The 34-clip A/B is the accepted evidence; a new heavy-timeline pass was not
  run in this session.
- Long playback sessions, repeated seek storms, effects/masks/captions playback at
  scale: NOT VERIFIED at runtime in this pass.

## Verdict

Preview performance: WORKING WITH LIMITATIONS (real-time playback is achieved on
small timelines; multi-clip playback under software decode is at the frame-budget
edge with bounded degradation). Project Media import: measured fast for small files,
with the known global-slot serialization for concurrent heavy work. Heavy-project
stress: NOT VERIFIED in this pass beyond the accepted PRA-09 evidence.
