# F-12 Progress Report — AV1 Hardware-Decode Capability Verification

| Field | Value |
|---|---|
| Implementation | F-12 (bounded capability investigation; narrow fix authorized only for a specific reproducible detection defect) |
| Date | 2026-12-11 |
| Report created | 2026-12-11 16:23:37 +05:30 (IST) |
| Status | **Source-fixed (one defect) · Unit-tested compiled-only · Runtime probes executed · Not runtime/release-qualified** |
| Next step | Awaiting review. No further finding started. |

## 1. Questions and answers (executed evidence first)

**Q: Can this machine hardware-decode AV1 through any advertised backend? No.**

Executed with the resolved FFmpeg 8.1.2 essentials build against a
freshly generated 320×240/10 fps/1 s libaom AV1 fixture
(`%TEMP%\opencode\f12-av1-probe.mkv`, generated this session; no AV1
fixture existed in the checkout — `glob **/*av1*` empty):

| Probe | Result |
|---|---|
| Software decode (`-i fixture -f null -`) | **exit 0** — software AV1 works |
| `-hwaccel cuda` | exit 69 — `[av1] Hardware is lacking required capabilities` / `Your platform doesn't support hardware accelerated AV1 decoding` |
| `-hwaccel d3d11va` | failure — `Failed setup for format d3d11: hwaccel initialisation returned error` / platform doesn't support HW AV1 |
| `-hwaccel qsv` | failure — `Error initializing the MFX video decoder: unsupported (-3)` |

Target hardware (this machine): **NVIDIA GeForce GTX 1650** (Turing —
prior to Ampere AV1 NVDEC), driver 32.0.16.1091; **Intel(R) UHD Graphics**,
driver 30.0.100.9805. FFmpeg build advertises `cuda vaapi dxva2 qsv
d3d11va d3d12va amf` and lists `av1_cuvid`, `av1_qsv`, `av1_amf` decoders —
**advertisement is build-level, not device-level**, exactly the trap this
investigation was told not to fall into.

**Q: Does the existing capability-detection path distinguish HW from SW AV1?**
Partially — that gap is the defect (§3).

**Q: Does unsupported HW safely fall back?** Default path: yes (software is
the unconditional default). Explicit-opt-in HW path: single-frame falls
back per-request; **streaming never demotes** (§3).

## 2. Existing capability-detection path (traced)

```text
explicit_hardware_override()          ffmpeg.rs:700  OCTAVIUS_PREVIEW_HWACCEL > OCTAVIUS_HWACCEL,
                                                     none/cpu/0/false/unset → software
capabilities().hwaccels               ffmpeg.rs:722, capabilities.rs:102  `ffmpeg -hwaccels` (build-level)
choose_source_decode_policy()         types.rs:499
  gates: 8-bit; long edge ≥720; backend ∈ {cuda,nvdec,d3d11va,qsv,videotoolbox};
         backend advertised by build; hw_backend_supports_codec(backend, codec)
  → policy.hwaccel = Some(backend), reason "explicit-override-capability-and-codec-confirmed"
consumers (policy fixed once per provider):
  single-frame VideoProvider        video_provider.rs:517-528  attempt-0 HW; failure → hw_failed → software next rung
  streaming spawn_stream            streaming/process.rs:117-135  same policy every respawn, no demotion
legacy optimal_hwaccel()            types.rs:290  device-init probe (lavfi nullsrc, no codec test);
                                                  NO live callers (streaming.rs:21-26 documents deliberate non-use)
GStreamer path                      decoder_policy.rs crash-marker demotes only H.264 HW elements
                                                  (d3d11h264dec…:38-43); decodebin autoplug otherwise
```

Software is the default for a measured transport reason, documented in
code (`types.rs:486-498`): HW surfaces must download to CPU for the RGBA8
stdout contract, measured at 0.21× end-to-end. HW requires explicit
operator opt-in. There is **no per-device, per-codec probe** anywhere in
this path.

## 3. Confirmed defect (specific, reproducible)

`hw_backend_supports_codec` claimed `cuda|nvdec|d3d11va|qsv` support `av1`
(`types.rs:476`, pre-fix). Combined with build-level `-hwaccels`
advertisement, `choose_source_decode_policy` returned
`hwaccel=Some("cuda")` with reason `...capability-and-codec-confirmed` for
an AV1 source on this machine — a confirmation no available signal
supports, contradicted by executed probes above. Consequences by path:

- **Streaming (preview live path):** policy is immutable per provider
  (`streaming/types.rs:272-276` "chosen ONCE… every respawn reuses it");
  a refusing HW child stalls, respawns with backoff to
  `MAX_CONSECUTIVE_STALL_RESPAWNS` (`streaming/windows.rs:185`), and the
  source stays unavailable — **never demoting to the software decode that
  works**. No `decode_policy` reassignment exists in the streaming crate.
- **Single-frame:** HW failure sets `hw_failed` and the next ladder rung
  is software (`video_provider.rs:568-585`) — safe except the tail-zone
  single-rung case (`rung_total=1`, `:480`), where the error propagates
  and the next request retries the failing HW attempt.

Deterministic policy-level reproduction (pre-fix): AV1 8-bit 1920p +
caps `{cuda}` + override `cuda` → `Some("cuda")` (the new regression test
asserted the opposite and now guards it).

## 4. Fix (smallest supported correction, one file)

`rust/export/crates/decoder/src/types.rs` (+27/−1):

- Removed `"av1"` from the `cuda|nvdec|d3d11va|qsv` codec set in
  `hw_backend_supports_codec`, with the executed evidence recorded in the
  doc comment. AV1 policy is now the bounded software fallback on every
  backend, in both single-frame and streaming paths.
- Rationale for removal over a per-device probe: no per-device AV1 signal
  exists in the current detection path; building one (codec probe decode
  at provider open) is a larger mechanism than the defect warrants,
  especially given the documented transport economics (HW-over-RGBA-stdout
  measured slower even where it works). Capable-device AV1 HW opt-in is
  the accepted loss, explicitly recorded below — it was never verified
  working anywhere in this codebase's evidence.
- New test `av1_never_selects_hardware_on_advertisement_alone` (cuda +
  d3d11va + qsv with override → `hwaccel=None`). Existing tests pinning
  H.264 HW selection unchanged (`explicit_hw_is_honoured_...` at `:564`).

Nothing else changed: no env semantics, no governor/clock/GStreamer
changes, F-03/F-10/F-11 untouched.

## 5. Tests and execution status

| # | Attempt | Result |
|---|---|---|
| 1 | Trace policy path (override → capabilities → choose → spawn consumers; legacy `optimal_hwaccel`; GStreamer demotion) | Complete (§2) |
| 2 | Machine inventory: `Win32_VideoController`, `ffmpeg -hwaccels`, `-decoders`/`-encoders` av1 entries | GTX 1650 + Intel UHD; build advertises cuda/qsv/d3d11va + av1_cuvid/av1_qsv decoders |
| 3 | Generate AV1 fixture (libaom, lavfi testsrc, %TEMP%) — no fixture existed in checkout | encode exit 0, 4,204 bytes |
| 4 | Executed decode probes: software / cuda / d3d11va / qsv | **SW exit 0; cuda exit 69 capability refusal; d3d11va/qsv init failures** (§1) |
| 5 | Implement table fix + regression test | Complete (§4) |
| 6 | `cargo test -p ner-decoder --lib source_decode_policy` | **Compiled only** — binary built, execution blocked `STATUS_DLL_NOT_FOUND (0xc0000135)` (GStreamer DLLs statically linked; known blocker, not retried, environment not repaired) |

Executed evidence therefore rests on the FFmpeg probes (#4, real decode
attempts on target hardware) plus source-level policy trace; the new unit
test is compiled-not-executed this session.

## 6. Residual risks and unverified cases

1. **Capable devices lose AV1 HW opt-in.** On RTX 30+/Intel 12th-gen+
   hardware, `-hwaccel cuda/qsv` AV1 likely works; policy now never
   selects it. Accepted: unverified anywhere, and HW-over-RGBA-stdout was
   measured slower end-to-end. Re-adding requires a per-device codec
   probe (future, separately authorized).
2. **GStreamer path unverified:** `decodebin` autoplug AV1 selection and
   the H.264-only crash-marker demotion could not be exercised — GStreamer
   runtime DLLs are absent on this machine (same blocker as #6). AV1 HW
   elements there are neither confirmed nor demoted by F-12's fix.
3. **Streaming demotion still absent** for other codecs: if an opted-in
   HW backend refuses H.264/HEVC on some device, streaming still respawns
   to cap without software demotion. F-12 fixes AV1 by non-selection; a
   general demotion mechanism remains a separate, larger change.
4. **Tail-zone single-rung** single-frame path still retries a failing HW
   attempt per request (bounded by attempt budget; no wrong pixels).
   For AV1 this is now moot (software selected); other codecs unchanged.
5. Probes used a generated 320×240 8-bit AV1 stream; 4K/10-bit AV1 HW/SW
   behaviour, HDR formats, and sustained-playback thermals unmeasured.
   Policy already forces ≥720p/8-bit gates for any HW (other codecs).

## 7. Qualification status

| Label | Status |
|---|---|
| Source-fixed | **Yes** — AV1 removed from false HW support table; software fallback guaranteed by policy |
| Unit-tested | **Compiled-only** (new + existing policy tests; execution blocked `STATUS_DLL_NOT_FOUND`). Runtime decode probes **executed** via FFmpeg on target GPUs |
| Runtime-qualified | **No** — no live Octavius preview/export AV1 playback run; GStreamer path unverified |
| Release-qualified | **No** |

**Stopping here. No further finding started, pending review.**
