# 20 — XP-2 / B6 Hardware-decoder lifecycle record

Status: **investigated with new evidence; root cause narrowed to the Intel DXVA driver
teardown; NOT fixed.** One lifecycle hardening was implemented and verified. No commit
was made.

## 1. Known evidence carried in (documents 05, 07, 09, 10, 12, 14)

- `0xC0000005` in `igd12dxva64.dll` (Intel Direct3D11/DXVA), reproduced by two
  independent sessions, documented pre-existing at HEAD before the audit.
- Software decode is stable; the D3D12 path also showed `0xC0000374` and
  device-removed `0x887a0006` (PRA-09 investigation).
- Decoder selection is GStreamer's default autoplug rank. On this machine
  `gst-inspect-1.0` shows `d3d11h264dec` rank **257** (primary+1) versus
  `avdec_h264` rank **256** (primary), so `decodebin` selects the Intel hardware
  decoder by default.
- No debugger tooling exists on this machine (`cdb`, `windbg`, `procdump`,
  `dotnet-dump` all absent), so a faulting stack could not be captured.

## 2. What was tested this session

Hypothesis tested: the crash is a pipeline-drop race. `GstWindow::close()` called
`set_state(Null)` (asynchronous) and returned; the pipeline could be dropped while the
streaming threads and D3D11 device resources were still unwinding.

Change: `close()` now waits (bounded, 3 s, warning on timeout) for the pipeline to
actually reach `NULL` before it can be dropped.

| Run | Environment | Result |
|---|---|---|
| Decoder integration file (real pipelines, serial) | software decode forced | **10 passed, 0 failed, 1 ignored** |
| Decoder library suite | GStreamer loaded | **105 passed, 0 failed, 2 ignored** |
| `dropping_a_provider_with_parked_and_blocked_readers_is_clean` (the hardware diagnostic, `--ignored --exact`) | **hardware decode (default ranks)** | **CRASHED, exit `0xC0000005`** |

The third run is the decisive one: the driver still crashes during teardown even when
the pipeline is deterministically at `NULL`. **The drop-race hypothesis is refuted**;
the fault is inside the driver/D3D11 decoder teardown itself, not in our ordering.

## 3. What this means

- The crash is process-fatal (`0xC0000005`): no in-process fallback, catch or retry can
  contain it.
- Reordering our teardown cannot fix it (tested, not assumed).
- The only viable mitigations are selection policy (do not use the hardware H264
  decoder on affected machines) or out-of-process crash containment. Both are product
  policy changes and are NOT implemented.

## 4. Policy options (owner decision; none shipped)

| Option | Trade-off |
|---|---|
| Do nothing; document the limitation | 4K performance stays on capable machines; affected users crash. Status quo. |
| Supported software-decode switch (document `GST_PLUGIN_FEATURE_RANK`, already honoured by GStreamer and used by our tests) | Users with a crashing driver get a working escape hatch; no default change, no code risk. |
| Crash-marker auto-demotion (browser-style): persist a marker while a hardware-decoded window is alive; if it survives to the next launch, demote hardware H264 decoders for that machine until the user resets | Contains the crash automatically without a cross-machine driver blacklist; needs marker lifecycle + startup policy + tests, and an owner decision. |
| Subprocess hardware-decode probe at startup | Detects the crash before the real preview uses it; largest implementation cost. |

Recommendation: ship the documented software-decode switch now (zero-risk), and decide
separately on crash-marker auto-demotion.

## 5. Changes in the tree

| File | Change |
|---|---|
| `rust/export/crates/decoder/src/gstreamer_provider.rs` | `GstWindow::close()` waits (bounded 3 s, warns on timeout) for the pipeline to reach `NULL` before it can be dropped. Verified: 105 lib + 10 integration tests pass; does NOT prevent the hardware crash. |

## 6. Not verified / not claimed

- No faulting stack (no debugger installed).
- No fix for the driver crash; hardware decode remains unsafe on this machine.
- The crash is intermittent by report; one crashing run proves the fault is still
  reachable with the wait, not a crash rate.
- Software-decode results do not establish that hardware-decoder shutdown is safe
  anywhere.
