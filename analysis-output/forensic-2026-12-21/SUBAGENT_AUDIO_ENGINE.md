# Audio Engine Investigation (delegated deep review, spot-checked by lead)

**Scope:** `rust/engine/crates/octavius-playback/src/audio_session.rs`, `rust/export/crates/audio`, `soundcraft-dsp`, `craft-audio`, `rnnoise`, TS audio driver.
**Method:** read-only source trace. Lead independently re-checked the two most severe new claims (N1 mechanism, N6) and the Hann math (N3).

## Registered defects revalidated

| ID | Verdict | Notes |
|---|---|---|
| D-18 prep latency / rebuild / no reuse | **CONFIRMED, corrected** | Instrumentation `audio_session.rs:2251-2263`; 2.37–3.50 s prep from `docs/PLAYBACK_LAG_EVIDENCE_2026-12-19.md:179-192` (2 clips, 7.68 MB PCM). Session recreated on any content revision (`native-audio-driver.ts:97-128`). Windowed clips pass `None` as reuse key (`audio_session.rs:1996-2002`); cache key includes display range/effects/keyframes. **The "34 s worst" figure has no evidence in the repository** - not reproducible from any recorded source. Hot-spot attribution is mechanism-based, not profiled. |
| D-19 stateful effects restart at window boundaries | **CONFIRMED** | Windowing at `audio_session.rs:4184-4203` applies regardless of effect kind; each window rebuilds the rack (`4252-4262`, `4300-4310`); window PCM adopted without crossfade (`5289-5315`). Export keeps one persistent rack (`audio/src/lib.rs:807-826`). The A2 reconstruction test uses a gain-only effect, so it cannot detect state discontinuity. |
| D-20 one-shot rubato | **CONFIRMED** | `audio/src/lib.rs:2560-2626`: one `process()` over the whole clip, no flush, no delay compensation; internal buffer is clip-sized; delay ≈ sinc_len·ratio/2 (≈139 frames for 44.1→48k). Tail loss acknowledged in a test comment (`:3004-3005`). |
| D-21 device-rate fallback pitch shift | **CONFIRMED** | `audio_session.rs:4544-4553` opens the stream at the device rate when 48 kHz is unsupported; callback drains 48 kHz frames without resampling (`4616-4642`). |

## New discoveries (source-confirmed; severity is engineering judgement)

| ID | Finding | Location | Severity |
|---|---|---|---|
| A-N1 | Mono device discards the right channel; >2-channel device uses the wrong frame stride (writes overlap, remaining channels stale). Device channels are capped at 2 but the stream is opened with the real channel count. **Lead re-checked the mechanism.** | `audio_session.rs:4544`, `4616-4642` | P2 (device-dependent) |
| A-N2 | Prep overlay replaces host-injected `__measured*` params with raw effect params, so normalize/loudness falls back to placeholders (-6 dB / -18 LUFS); differs between sync and background prep and is stored in the reuse cache. | `audio_session.rs:1053-1058`, `4256-4261`; `rack/builder.rs:334-348` | P2 |
| A-N3 | Noise-reduction WOLA uses Hann analysis + Hann synthesis at 50% hop with `k_corr=1.0`: reconstruction gain is 0.5–1.0 (mean 0.75, ~-2.5 dB) with ripple, not unity; the prior audit's "+3.5 dB" is wrong. **Lead re-derived the math.** | `rack/restoration.rs:109-110,129-132,155,236-243` | P2 |
| A-N4 | Per-block heap allocations on the render worker (slice `to_vec`, channel clones, per-stage String telemetry, non-finite scan after every stage). Callback itself is allocation-free. | `audio_session.rs:5516-5517,5547-5583,6106-6127`; `rack/builder.rs:134-145` | P3 (performance) |
| A-N5 | Keyframed slow motion truncates the tail: keyframed path loops `while f < frames` while the static path emits `frames/rate`; export's RateStage does not truncate. | `automation_helpers.rs:122,132-147,260-278`; `audio/src/lib.rs:650-656` | P2 |
| A-N6 | Volume percent/linear heuristic: `>1.0` treated as percent, `<=1.0` as linear. A fade through 1.0 jumps from unity to 0.01 (100× discontinuity). **Lead verified the exact code.** | `rack/automation_helpers.rs:164-169,183,191` | P1 (audible) |
| A-N7 | Session drop joins Lane B/render threads; an in-flight rack render can block the async caller for seconds. | `audio_session.rs:1183-1185,1240,3897-3922` | P3 |
| A-N8 | Every seek flushes the ring then mixes a 2 s preroll through all racks/limiter before resuming (≈750 blocks of silence). | `audio_session.rs:4969-5180` | P2 |
| A-N9 | Seek into an evicted window plays silence until that window is prepared. | `audio_session.rs:763-826,6040-6102` | P2 |
| A-N10 | Rate change can replay up to 256 stale pending frames (no generation bump on `set_playback_rate`). | `audio_session.rs:518-526,5385-5402` | P3 |
| A-N11 | Documentation/semantic drift: ring comment 16 blocks vs actual 32; `set_volume` doc 0..1 vs clamp 4; "5.1/adaptive" formats uninterpreted; mux temp WAV name collides across concurrent muxes; temp raw audio not swept after a crash. | multiple | P4 |

## Measured costs recorded in the repository (debug profile)
`docs/30_PREVIEW_PERFORMANCE/bench/streaming_benchmark.json`: per 128-frame block, reverb mean 11.9 ms (p95 13.5 ms) vs a 2.67 ms real-time budget; graphic-eq 39 µs; delay 473 µs; limiter 6.7 µs. This supports (but does not prove) rack render as the dominant prep cost for effect-heavy clips.

## Verdict
Structurally the strongest large subsystem: lock-free ring, allocation-free callback, persistent-rack streaming worker, well-compensated master limiter, correct streaming export. Defects concentrate at whole-buffer seams (prep, 5 s windows, volume units, device config).
