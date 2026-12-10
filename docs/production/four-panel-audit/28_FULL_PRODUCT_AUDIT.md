# 28 — Full-Product Engineering Audit (2026-12-10)

Evidence basis: source inspection + docs 24/25/26/27 + runtime qualification
record. Sign-off remains NOT APPROVED. Build 9.4 candidate:
SHA256 `5277887059157EC058C6B5D5B583474E98B6954A6BC545BF7D4A5880D0A5B37E`.

## P1 — Presentation/IPC starvation (priority blocker)

### Frame path (traced statically)

```
tick render thread (preview_loop/render.rs)
  → cache-insert copy (3.7 MB @720p, fallible)
  → ring publish (4 slots, move)
delivery thread (preview_loop/delivery.rs:125)
  → tap copy (3.7 MB, fallible) → ORPV message copy (3.7 MB, fallible)
  → Tauri IPC Channel::send (guard lock held across copy+send)
WebView2 renderer main thread
  → JS ORPV parse → WebGPU texture upload → canvas present
```

### Measured stage budget @1280×720 (this box, loaded 8 GB)

- Tick iteration: live-window median 47 ms, render stage 17 ms →
  ~30 ms fixed costs (snapshot, cache-insert copy, publish, lock waits).
- Cached-window skip iterations still cost heavily (render=0 samples,
  interval median 139 ms, n=11, noisy) → fixed costs dominate.
- Presented: 8–11/s @720p vs ~31/s @640×360. Copies scale ×4 with pixels.
- Control latency during play (run18 probes): 4 ms before play →
  1,874 ms at play+3 s → indefinite timeouts (24 probes, spacebar too).
  Renderer main thread processes ORPV channel messages, CDP evaluates,
  and invoke commands on the same thread: frame traffic starves control.
- Native threads (tick/reader/clock) stay healthy while control is dead
  (run18 stdout ticks continue to death at frame ~1071).
- Memory: WS 355 MB → 1.9 GB in ~35 s of 720p play; threads 105 → 211.
  FrameCache is bounded (60f/256 MB @8 GB, `state/core.rs:420-434`) —
  growth is NOT the frame cache. Prime suspect: Tauri channel queue
  retention in-process (send rate > WebView consume rate, ~45 MB/s
  observed ≈ 12 frames/s × 3.7 MB). Channel queue bound: UNVERIFIED.
- Death: allocation abort `3686400 bytes failed` after WS exhaustion
  (run18, live territory). Same size class as prior P0 sites; remaining
  infallible site unlocated (reader/tap/insert/readback copies are fallible).
- Perf stage percentiles @720p remain uncapturable: snapshot IPC itself
  starves (runs 16/17). Tick-log budgets are the available evidence.

### Mechanism (established vs open)

ESTABLISHED: control traffic shares the WebView renderer main thread with
frame consumption; 3.7 MB messages at ~10/s saturate it on this box.
OPEN: exact queue/backpressure semantics of Tauri Channel::send (blocking?
bounded? in-process retention?) — determines whether delivery thread
stalls (ring coalescing caps loss) or memory grows unbounded (run18
growth says retention somewhere in-process).

### Minimal change candidates (NOT implemented; measure first)

1. Bound/drop frame traffic under consumer lag: delivery thread checks
   channel queue depth (or ack age) and coalesces to newest before send;
   never queue more than N frames in flight.
2. Reduce copies: cache-insert copy only on skip-miss re-render value;
   tap copy only when scopes consume; ORPV send from ring slot without
   intermediate Vec (send slices from slot-held frame).
3. Control priority: nothing in-app can preempt renderer main thread;
   mitigation is frame-rate/size adaptation (governor already degrades
   raster; delivery size follows config).
4. Telemetry: capture perf snapshot via file-export triggered outside
   play (post-pause) routinely; add delivery-thread send_us logging at
   debug with queue-depth proxy (sent minus JS-presented acks if exposed).

## P0 — Tick wedge (open, intermittent)

- Occurrences: run12 only (tick silent after ~frame 950, IPC dead,
  reader healthy, close hang). Not reproduced: run15 (62 s, frame 1822,
  clean close), run11/13/16/17 clean closes.
- Hypotheses (separate, unproven): (a) tick blocked in media fetch
  (GStreamer capacity deferral loops observed in stderr); (b) main-thread
  deadlock via lock ordering (publish_gate narrowed previously);
  (c) consumer starvation in delivery thread (channel send block).
  Run12 evidence (IPC dead + tick silent + reader alive) fits (a) or (b);
  (c) alone would not silence tick renders (GRAPH_EXEC also stopped).
- No tick/reader logic changes until boundary established.
- New datum (run18): separate failure — memory exhaustion abort during
  720p live-territory play (tick alive at death). Thread/WS explosion
  precedes it. Treat as P1-linked (queue retention), tracked here.

## P2 — Clock (closed as not reproduced)

Direct polls @640: rate 1.000×, 44 samples, smooth. Single clock thread,
stateless anchor math (`engine.rs:330`). UI sync_from_store fires only on
undo/load boundaries. Run13 ~2× appearance attributed to invoke-execution
lag under 720p IPC queueing (unproven mechanism, no defect confirmed).
No clock changes.

## Subsystems 1–12 inventory

### 1. Media ingestion/decoding — PARTIAL
Implemented: registry/probe/hash/thumbnail (`octavius-media`), format
registry magic-sniff (`decoder/src/formats.rs`), providers (ffmpeg CLI,
streaming, GStreamer, symphonia audio, image/still), shell import lane.
Defects: Intel DXVA/D3D11 teardown crash (0xC0000005) only mitigated by
SW fallback (`decoder_policy.rs`); GStreamer runtime must be staged
adjacent (fail-closed 0xC0000135 otherwise); 2-window decoder capacity
causes deferrals (279 s bake anomaly); per-frame ffmpeg spawn dominates
export wall time. Missing: .braw (no demuxer/SDK), nested still timelines,
relink/offline module, mixed-format matrix NOT RUN. Tests: media 36,
decoder ~210 grep (112 doc-reported pass). Blockers: HW crash mitigation
only, runtime staging verification, format matrix.

### 2. Playback/preview — PARTIAL
Implemented: engine+clock (`octavius-playback`), shell preview pipeline
(ring/tap/snapshot/scheduler), tick loop, lead-ahead reader (this cycle),
ORPV frame_stream, native surface branch. Defects: @720p presented
8–11/s vs 28/s gate (P1 above); tap/insert/ORPV copies; long-session
decay 12.8→3.7 fps observed historically; perf snapshot playhead wart.
Missing: by-frame consume selection (ring take_latest newest-wins only).
Tests: playback 283 grep, preview-cache 69, shell preview_pipeline 91.
Blockers: P1 gate, wedge, A/V drift e2e.

### 3. Timeline/editing — IMPLEMENTED (core), D5 open
Implemented: full op set both TS mirror + Rust authority (move/trim/select/
split/ripple/overwrite/snap/keyframes/clipboard/transitions/history).
Register: 31/36 fixed; D5 CONFIRMED open (`useEngineSelector` skipPlayhead
default, impact unquantified); D32/D36 NOT REPRODUCED. No DOM harness —
gesture coverage is contract tests + CDP spot checks (D10/D24 PASS).
Tests: TS suite 4,227+ doc-reported, octavius-core 290. Blockers: D5,
DOM harness absence.

### 4. Rendering/compositing — PARTIAL
Implemented: CPU+GPU pipeline shared preview/export, graph builder,
GPU executor with readback ring + resource budget. Defects: residual
infallible allocs under total exhaustion still possible (secondary effect
buffers enumerated, not all fixed); ~20 ms/frame unaccounted debug cost;
upload copies per frame. Tests: renderer 458, gpu 51 serial, graph 45.
Blockers: exhaustion residuals, unaccounted cost.

### 5. Effects/transitions/colour — PARTIAL (fail-closed)
Implemented: 25 core effect kinds CPU, 52 GPU legacy + 54 family/16 alias
kinds, ~150 transitions enumerated, Lumetri/grading/curves, inbox LUTs.
Fail-closed: unsupported transitions/effects reject export by name
(observed `crossfade`). Missing: HDR output (ConfigError::HdrUnsupported),
6 GPU-unsupported kinds (temporal/text, CPU-forced), 4 dead input LUTs
(sony-slog2/red-log/red-log3g/fuji-flog → identity), cross-dissolve
midpoint not pixel-proven on distinct-content pair. Tests: effects 17,
color 35, preflight 70 + parity suites. Blockers: HDR decision, dead LUT
offerings, blend proof.

### 6. Audio engine — IMPLEMENTED (export+live), drift unmeasured
Implemented: export mixer/rack/automation (`rust/export/crates/audio`),
live cpal AudioSession + SPSC ring (`octavius-playback`), session crate,
~30 shell audio commands. Limits: whole-buffer DSP forced to Fallback
(reverb/delay/limiter/etc. post-seek), transit adapter drops clip/track FX
+ stereo-truncates >2ch, no tests in transit adapter. Export tail:
11.483 s vs 12.000 s video on no-audio ranges. A/V drift: internal trim
exists; end-to-end measurement only ≤10 ms on UI-play path historically;
direct-play invokes vacuous. Tests: audio 230 grep, playback 283.
Blockers: drift gate evidence, tail contract decision.

### 7. Captions/text — IMPLEMENTED (burn-in), native-only pending
Implemented: native Whisper engine (word-timed, power flags), model
manager (download/import, SHA-verified), SRT/WebVTT import → clips,
text rendering. Limits: NO subtitle stream export (burn-in only);
pause-splitting is a stub (test codifies noop); LLM refiner identity-only;
legacy Python caption-backend route still present (stack-rule conflict).
Tests: captions 189, TS caption suites. Blockers: Python-vs-native
decision, SRT/VTT export absence if promised.

### 8. Masks/rotoscoping — PARTIAL (dual stack)
Implemented: native SAM2+VOS matte engine (mask-intel 74 tests), browser
MediaPipe engine with IMAGE fallback. Risks: VIDEO mode often unsupported
→ IMAGE+temporal fallback; native grey-frame/centre-prompt fabrication
when media missing (silent wrong-subject risk); MockSegmentationBackend
in prod crate; authority split browser-vs-native. No packaged e2e
qualification. Blockers: authority decision, fallback honesty.

### 9. Export/encoding — IMPLEMENTED (MP4 qualified), breadth unqualified
Implemented: 22 crates, canonical pipeline (preflight→audio→render→
encode→mux), sibling-temp promotion preserving prior good output,
watchdog, capability-gated UI. Qualified: H.264/AAC MP4 only (697 s
timeline exact, byte-identical repeats, captions PASS, cancel clean).
Limits: ~18.8 fps encode (per-frame ffmpeg spawn; streaming decode not
implemented); ProRes bake lavfi placeholder fallback (wrong content,
log-only warning); legacy duplicate stacks (WS server, export_chain bail).
Missing breadth: HEVC/VP9/AV1/WebM/GIF/image-seq unqualified. Tests:
export crates ~1,899 grep. Blockers: matrix, placeholder fallback, tail.

### 10. Persistence/recovery — PARTIAL (VCS dead in prod)
Implemented: octavius-format (atomic write, RecoverySession), VCS crate
(619 tests), shell project/VCS commands (~40), TS localStorage autosave
(B7.1 authority: localStorage cross-launch, native in-process).
CRITICAL: VCS kill-switch OFF in both prod builds (`state/core.rs:43`,
TS `native-vcs-client.ts:29`) → no .octavius-vcs, no recovery snapshots,
recovery dialog always empty. Crash safety rests on localStorage
(force-kill restore PASS). Format MIGRATIONS empty; schema v1 crate vs
TS v2 dual schemes. Tests: vcs 619 (feature-gated), format 19, shell
vcs/ipc suites. Blocker: enable-vs-descope decision for VCS+recovery.

### 11. Desktop infra/IPC — IMPLEMENTED shell, API layer missing packaged
Implemented: Tauri shell ~280 commands, capabilities minimal, CSP,
bundled ffmpeg 9.0.2 + GStreamer runtime resources. Packaged build has
NO Next server: 21 probed /api routes return SPA index.html. 15 route
files exist; /api/voice-over ×2 and /api/generate-voice have callers but
NO route (fail even in web dev); /api/audio/music upstream placeholder
(api.example.com); /api/render obsolete; /api/caption-backend spawns
Python. Native equivalents exist for some (media search video-only,
native export/import). Decision pending; no routes removed. Blockers:
P2-1 API product decision.

### 12. UI/UX workflows — IMPLEMENTED (verification partial)
Implemented: React editor (timeline/panels/dialogs), bindable shortcuts,
single notice surface. Limits: autosave failures console-only (native
Save failures surface); playhead/marks not restored across restart;
menus/dialogs/drag NOT exhaustively runtime-verified; TS-armed UI-Play
close untestable via CDP; dead menu items (voice-over) target missing
routes. Tests: TS ~3,269 test()/it grep (doc-reported 4,238 suite pass
historically; no single full E2E re-run). Blockers: autosave visibility,
perf gate, wedge, TS-armed close.

## Format compatibility matrix (static ceilings; runtime qualification pending)

| Layer | Constraint | Evidence |
|---|---|---|
| Preview config | 16..3840 per axis (clamp destroys aspect >4K) | `models.rs:331-380` |
| Preview cache codec | ProxyH264 crf18 yuv420p even dims; FFV1 lossless yuv444p any dims | `codec.rs:38-247` |
| Export containers/codecs | 26 video named; containers MP4/MOV/MXF/MKV/AVI/WebM/FLV/TS/OGG/PS + 5 image seq; pairing rules validated | `muxer/profiles.rs` |
| Export audio | AAC/MP3/PCM/FLAC/Opus/Vorbis/AC-3/E-AC-3/ALAC/None, container-restricted | `muxer/profiles.rs` |
| Qualified runtime | H.264+AAC MP4 @1920×1080 only; captions burn-in | doc 25/26 |

Resolution profiles (@3840/axis cap): 640×360 ✓, 1280×720 ✓,
1920×1080 ✓, 2560×1440 ✓ (≤3840), 3840×2160 ✓, 4096×2160 ✗ (width>cap,
clamped), 1080×1080 ✓, 3840×3840 ✓, 1080×1920 ✓, 2160×3840 ✓,
4096×1716 ✗, 4096×2864 ✗, 7680×4320 ✗. Per-profile presented-FPS
qualification NOT RUN (only 640/720 measured). 8K-class profiles exceed
current preview clamp — product decision required before qualification.

## Dependency graph / parallel plan

- P1 (presentation/IPC) independent of P0/P2/audit. Blocks presented-FPS
  gate and run18-class memory deaths.
- P0 (wedge) independent; needs wedge-capture instrumentation (thread
  states) — no logic changes until boundary established.
- P2 closed (not reproduced).
- Audit items feed product decisions (API layer, VCS disposition, HDR,
  caption backend, queue cap tuning) — decisions gate their fixes.
- Mixed-format matrix depends on P1 (720p responsiveness) for meaningful
  4K profile results; settings checks independent.

## Test / qualification plan (next)

1. P1: channel-queue bound + copy reduction candidates measured A/B;
   control-latency probes <100 ms p95 during 720p play; presented ≥28/s.
2. P0: wedge capture runs (thread-state sampler in drive harness);
   repeated play/close matrix ×10.
3. Matrix: per-profile presented/render/copy/IPC/mem table (cap-feasible
   profiles first), mixed-format media lifecycle (4K/VFR/rotated/rates).
4. Settings-change corruption + persistence checks.
5. A/V drift end-to-end with audio-clock evidence path added.
6. TS-armed UI close (manual or reliable activation path).
