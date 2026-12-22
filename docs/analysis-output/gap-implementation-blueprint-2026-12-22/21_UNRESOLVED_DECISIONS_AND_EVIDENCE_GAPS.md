# 21 · UNRESOLVED DECISIONS AND EVIDENCE GAPS

What cannot be settled from the repository today, why, and what would settle it.
Nothing in this list may be silently assumed during implementation.

## 1. Product decisions (require explicit approval)

| ID | Decision | Current evidence | Options | Impact |
|---|---|---|---|---|
| PD-01 | Enable the built-in VCS in the product? | `VCS_ENABLED=false` (`state/core.rs:44`), consumed at `:573`; comments contradict ("D-27: enabled across release and test builds" above the `false`) | Keep disabled (current) · enable for all builds · enable behind a preference | GAP-08, History UI, recovery dialog |
| PD-02 | Is the plain-browser build a supported product mode? | Code says "degraded fallback, not a product mode" (`native-authority.ts:12-15`); media import throws off-shell | Support degraded web editor · desktop-only | Frontend workstream |
| PD-03 | Collaboration scope | No network sync; VCS local only | None now · async shared projects via VCS · real-time multiuser | GAP-08 |
| PD-04 | Cross-platform scope | Windows-only host (Win32 browser embedding, preview surface, PDH telemetry, MSI) | Windows-only · macOS port · macOS+Linux | GAP-13 |
| PD-05 | Multicam priority | Absent; class M/N | Defer · build after foundation | GAP-01 |
| PD-06 | Immersive audio / DCP scope | Absent; deferred | Defer · research licensed delivery | GAP-07, GAP-10 |
| PD-07 | Plugin/SDK strategy | No ABI; internal only | No plugins · scripting API · binary plugin ABI | GAP-09 |
| PD-08 | Proxy export policy default | No consumer today | Always export original (proposed) · allow explicit proxy export | GAP-03 |
| PD-09 | AI model sourcing/licensing | Local models only (whisper, SAM2, RNNoise) | Bundle · user-supplied · both | GAP-06 |
| PD-10 | Authoritative dispatch path | Ordinary (`is_undoable`) and fenced (`OperationClass`) disagree | One descriptor across both (recommended by CMD-01) | CMD-01 |

## 2. Technical unknowns resolvable from source or a targeted test

| ID | Unknown | Evidence today | Resolution |
|---|---|---|---|
| TU-01 | Which map is the single display→source authority? | Three models (draft 02 #2) | TIME-01 design + golden matrix |
| TU-02 | Mask reference backend (CPU source-space vs GPU box-space) | Divergence (draft 05 P2) | RENDER-03 oracle |
| TU-03 | Authoritative PQ normalisation | 100-nit vs 203-nit (`color/lib.rs:276` vs `transform.rs:25,43`) | COLOR-01 decision + test |
| TU-04 | Is FP16 quality mode meant to be dissolve-only? | 6 transition kinds qualified (`fp16.rs:37-45`) | Product/engineering decision |
| TU-05 | `SPLIT_CLIP.temporaryIds` intent | Validated then ignored (`clips.rs:402-411` vs `:438-441`) | CMD-02 |
| TU-06 | `Project.version=2` vs `CURRENT_SCHEMA_VERSION=1` | `model.rs:1301`; `format/lib.rs:31` | Clarify semantics |
| TU-07 | Audio menu 10 vs 15 kinds | Doc `audio.rs:95-104` vs test `:275-294` | Fix doc or data |
| TU-08 | `CORE_WIPE_KINDS` reachable? | Bare vs canonical names (draft 05 D3) | Runtime trace or unit test |
| TU-09 | Zstd codec intent | Silently aliases gzip (draft 08) | VCS owner |
| TU-10 | Which export pipeline is product code? | Streaming desktop vs legacy WS buffered | EXPORT-01 |
| TU-11 | Purpose of 59 Rust-only commands | No frontend literal callers | Wire or remove |
| TU-12 | Are unused ops modules planned API or leftovers? | No callers (draft 03 D16) | ARCHIVE or document |
| TU-13 | Test-only duplicate browser host | ~120 KB `windows_imp` test tree | Remove or justify |
| TU-14 | Transition count authority | 70 defs, 15 disabled, 52 enabled (`transitions.rs:560`) vs 55 arithmetic | Reconcile registry |
| TU-15 | Effect/transition "verified" list duplicates | 155 entries / 133 unique (draft 05 D1) | Deduplicate |

## 3. Environmental limitations (BLOCKED, not guessed)

| ID | Limitation | Effect | Needed |
|---|---|---|---|
| EN-01 | No build or runtime executed on this host | All runtime claims NOT TESTED | Release build on a Windows host with resources |
| EN-02 | Live WebView2/Tauri qualification unreliable on this host | QUAL-01 blocked | Suitable Windows environment + harness |
| EN-03 | No VM hypervisor / clean machine | QUAL-02 installation qualification blocked | VM or clean machine |
| EN-04 | Shell build historically blocked at whisper-rs-sys bindgen (libclang) | Cannot verify shell compilation here | `LIBCLANG_PATH` environment |
| EN-05 | 8 GB RAM host | Full playback suite cannot run single-process (documented) | Partitioned runs / larger host |
| EN-06 | No Premiere Pro or Resolve installed | Direct benchmark impossible | Separate benchmark station |
| EN-07 | Web search unavailable (HTTP 402), Firecrawl search `CLOUD_ONLY` | Competitor discovery limited | Search credits |
| EN-08 | `helpx.adobe.com` blocked | Deep Premiere specifications unknown | Accessible Adobe docs |
| EN-09 | Resolve Reference Manual PDF not parsed | Deep Resolve internals unknown | Targeted chapter parsing |

## 4. Evidence gaps that must be closed before professional claims

| ID | Missing evidence | Would be provided by |
|---|---|---|
| EG-01 | Measured performance (startup, playback FPS, scrub, export throughput, RAM/GPU) | PERF-01 benchmark protocol on release build |
| EG-02 | Pixel-level preview/export parity | Golden corpus (RENDER-03) |
| EG-03 | CPU/GPU parity per effect/transition | Adapter-required parity suite |
| EG-04 | Real ASR word error rate | Caption corpus evaluation |
| EG-05 | Hardware codec matrix on target GPU | Encode matrix on GTX 1650-class hardware |
| EG-06 | Browser child process teardown behaviour | Runtime observation on exit |
| EG-07 | Multi-instance behaviour with shared Chromium profile | Runtime observation |
| EG-08 | True-peak ceiling from limiter design + measured output | AUDIO-02 |
| EG-09 | Large-project memory/latency profile | Scaling benchmark |
| EG-10 | Cross-dissolve reference equation | RENDER-04 captured frames |

## 5. Rules for implementers

1. If a gap blueprint uses one of the unknowns above, it must mark it `PROPOSED` and cite this register.
2. No product decision (PD-xx) may be changed silently; the current value in source stands.
3. No absent capability may be asserted from a single zero-result search; the blueprint records the
   inspected boundary.
4. No benchmark, FPS, memory or quality number may be invented; only measured values are admissible.
5. When an environmental limitation (EN-xx) prevents verification, report `BLOCKED`, never `PASS`.
