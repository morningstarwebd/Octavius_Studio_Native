# Rendering Correction Programme v3 - Final Plan and Amendment

| | |
|---|---|
| **Date** | 2026-12-20 |
| **Repository** | `D:\Octavius_Studio_Native` |
| **Branch / HEAD** | `production-readiness` / `e0e39ab8d` |
| **Companion audit** | `docs/quality-audit/RENDERING_SYSTEM_PRODUCTION_READINESS_AUDIT_2026-12-20.md` |
| **Status** | Architecture and execution plan **APPROVED** as the implementation baseline. Implementation **NOT STARTED / NOT VERIFIED**. Eight production gates **NOT YET PASSED**. |
| **Freeze** | Frozen for implementation after Amendment AM-1..AM-3. Further planning iterations are not expected to add value; execute against acceptance criteria and revise only on evidence. |
| **Evidence tags** | `[actual]` current code · `[static]` investigator finding with file:line · `[doc]` repository document · `[session]` measured this session · `[unverified]` no evidence |
| **Code snippets** | `[actual]` are quoted from the tree; `[sketch]` are designs, not compiled code. |

**Mode of this document:** plan only. No source code was changed by the plan. This document itself is the only artifact added.

---

# Part A - Final amendment (AM-1..AM-3)

These three clarifications complete V3 without rewriting it. They are binding additions to the plan.

## AM-1 - Source-frame reuse is not rendered-frame reuse

V3's `ContentIdentity` (sequence, frame index, revision, profile, timebase) is correct for a **rendered sequence frame**. It must not be the identity of a **reusable decoded source frame**: a source frame can be reused across sequence revisions when its asset and sample have not changed.

Define two key families and make every cache entry declare which one it uses:

```rust
// [sketch]
pub enum CacheScope {
    SourceCanonical,   // decoded source sample, reusable across sequences/revisions
    RenderedWorking,   // evaluated+rendered frame in the working representation
    RenderedDelivery,  // final delivery conversion
}

pub struct SourceFrameKey {
    pub content_ref: AssetContentHash,   // content identity, survives relink
    pub source_pts: TimeBase,
    pub source_duration: TimeBase,
    pub decode_pipeline_version: u32,     // decoder + canonical conversion version
    pub canonical_color_policy: u32,      // matrix/range/transfer handling version
}

pub struct RenderedFrameKey {
    pub content: ContentIdentity,        // sequence, frame_index, revision, profile, timebase
    pub dependency_hash: Hash,           // full timeline projection
}
```

Rules:

1. Every cache entry declares `CacheScope`.
2. `SourceCanonical` entries **must not** include `sequence_id`, `snapshot_revision` or `rendering_profile`. They are reusable across sequence revisions and projects when `content_ref`, sample timing and pipeline versions match.
3. `RenderedWorking` / `RenderedDelivery` entries **must** include the full `ContentIdentity` plus dependency hash. They are never reused across revisions, profiles or timebases.
4. A source frame becomes a rendered frame only through evaluation. There is no key aliasing or promotion between scopes.
5. Asset identity is the **content hash**, not the path. Relinking keeps identity. An in-place file change must be detected by an asset fingerprint; where that is unavailable the entry is marked `UNVERIFIED` rather than assumed fresh (audit E-07).
6. The existing preview-render artifact cache bakes timeline content, so it is a `Rendered` cache and uses `RenderedFrameKey`. Any decoded-source cache uses `SourceFrameKey`.
7. Decoder caches that hold pre-working canonical bytes must not be invalidated by a rendering-profile change. Caches holding working FP16 bytes must be invalidated.

**Acceptance:** an A/B test proves a source-frame cache hit survives a sequence revision change, while a rendered-frame cache hit does not; and a rendering-profile change clears working entries but not source-canonical entries.

## AM-2 - Presentation ordering uses one clock domain, never raw source PTS

V3 requires wrap-aware timestamp monotonicity. Source PTS, sequence timestamps and presentation timestamps are different domains and are not interchangeable.

```rust
// [sketch]
pub struct PresentationDomain {
    pub context_id: u64,
    pub generation: u64,
    pub revision: u64,
    pub clock: PresentationClock, // monotonic only inside this domain
}
```

Rules:

1. Each active presentation context owns **one** monotonic presentation clock. Ordering is by sequence-frame order (wrap-aware) or by this clock.
2. **Source PTS is never used to accept or reject a frame from another source, or after a seek.** It is valid only inside one `SourceSampleIdentity` / stream instance (AM-1).
3. On seek, generation bump, profile change or re-attach, the domain resets. Monotonicity is not enforced across domains.
4. Timestamps are diagnostic metadata. Acceptance requires content identity + delivery identity + same-domain ordering.
5. The presentation clock advances only on accepted presentation events, never on send.
6. Wrap-aware comparison uses the sequence duration/epoch, not raw `>` on milliseconds.

**Acceptance:** a frame from an older generation is rejected by domain identity, not by PTS comparison; a legitimate backward seek inside a new generation is not rejected as "out of order"; a backwards publication inside one domain is detected.

## AM-3 - One integration coordinator for Release 1 and Release 2

O1-O6 own interfaces. Add one coordination role, **IC**, which owns no code:

| Duty | Detail |
|---|---|
| Contract compatibility | Verify each workstream consumes the frozen version of its dependency contracts; block a release on mismatch. |
| Conflict resolution | Route every shared-type change to its owner as a change request. IC never edits another owner's contract. |
| Cross-boundary validation | Own and run the boundary matrix validators (decoder→canonical→graph→executor→ring→monitor, renderer→cache→playback/export, timeline→indicators). |
| Programme status | Maintain **one** authoritative status: `docs/engineering-control/RENDERING_PROGRAMME_STATUS.md` (created at Release 0), with workstream state, contract hashes, blockers and gate results. |
| Blocker record | Every blocker has an id, owner, evidence, and unblock condition. |
| Arbitration | IC arbitrates scope conflicts between owners; product decisions escalate to the user. IC cannot change a contract itself. |

IC reports at each Release gate. It is coordination ownership, not another implementation workstream.

---

# Part B - The complete V3 plan (with AM-1..AM-3 integrated)

## 0. Operating rules

- **Mode:** planning only until a work package is authorised.
- **Binding policy:** AD-10...AD-16. `R-*`, `TQ-*`, `D-*` remain PROPOSED, not policy.
- **Non-goals:** no renderer rewrite, no second precision architecture, no dependency upgrades, no removal of adopted third-party components (FilmCraft-derived code, RNNoise, cpal), no EO11-EO18 reordering, no audio-extraction/companion-waveform work, no broad re-audit.
- **Completion rule:** evidence after the last change, not compilation.
- **Evidence tags:** `[actual]` code, `[static]` investigator finding, `[doc]` repository document, `[session]` measured this session, `[unverified]` no evidence.

---

## 1. The authoritative frame contract

### 1.1 One representation authority

`ner-color::frame::FrameDescriptor` stays the single pixel-representation authority. Transport and delivery wrap it with identity; no competing descriptor is introduced.

```rust
// [sketch] envelope over the existing descriptor
pub struct FrameEnvelope {
    pub descriptor: ner_color::frame::FrameDescriptor, // format, w, h, stride, alpha,
                                                       // colour, timestamp, source metadata
    pub identity: FrameIdentity,
    pub payload: FramePayload,
}
pub enum FramePayload { Cpu(Vec<u8>), Gpu(GpuTextureHandle) }
impl FrameEnvelope {
    pub fn validate(&self) -> Result<(), PayloadProblem> { /* release-mode checks */ }
}
```

Ad-hoc descriptor fields in the preview ring, tap, cache and export become **views** of this contract, not parallel truths. Every boundary validates in release builds: decoder→canonical, canonical→graph, graph→executor, executor→ring, ring→monitor, renderer→cache, cache→playback/export.

### 1.2 Frame identity - what is authoritative where (AM-1 applied)

```rust
// [sketch]
pub struct FrameIdentity {
    pub content: ContentIdentity,           // globally authoritative for rendered frames
    pub delivery: Option<DeliveryIdentity>, // boundary-specific
    pub source: Option<SourceSampleIdentity>, // boundary-specific
}
pub struct ContentIdentity {
    pub sequence_id: String,
    pub frame_index: i64,
    pub snapshot_revision: u64,
    pub rendering_profile: RenderingProfile,
    pub timebase: TimeBase,                 // exact rational
}
pub struct DeliveryIdentity {
    pub context_id: u64,
    pub attachment_id: u64,
    pub generation: u64,
    pub transport_seq: u64,
}
pub struct SourceSampleIdentity {
    pub stream_instance_id: u64,
    pub source_pts: TimeBase,
    pub source_duration: TimeBase,
    pub content_ref: String,               // asset id or content hash
}
```

| Identity | Authoritative for | Valid only inside | Reuse |
|---|---|---|---|
| **Content** | "Which rendered frame should this be?" across render, cache, export | `(sequence, revision, profile, timebase)` | Never across revision/profile/timebase |
| **Source sample** | "Which decoded sample is this?" and source-frame reuse (AM-1) | One provider stream instance / asset content | Reusable across sequence revisions per `SourceFrameKey` |
| **Delivery** | Which wire instance; acceptance fences | One attachment (`context_id`) | `transport_seq` resets on re-attach; not a delivered-frame count (gaps are legal) |
| **Presentation** | What the monitor may show (AM-2) | Monitor context + generation/revision | Accepted only when content and delivery match and same-domain order holds |

Rules:
- Only **content identity** is globally authoritative for rendered frames. Frame index alone is not identity; source PTS alone is not identity; transport sequence is never a cache key.
- `generation`/`revision` fence delivery; `transport_seq` never enters cache or export identity.
- Source timestamps and durations are preserved through the pipeline for media samples.
- Cache entries declare their scope (AM-1); the two key families never alias.

### 1.3 Four precision concepts

| Concept | Meaning | Owner |
|---|---|---|
| Source precision | Bit depth, transfer, primaries, range of the media | Probe / `source_color` |
| Delivered format | Bytes actually handed over: `Rgba8`, `Rgba16Le`, `Rgba16Float` | `FrameDescriptor.format` |
| Working precision | Renderer working representation from `RenderingProfile` | `WorkingFormat::from_profile` |
| Output format | Encoder/container delivery: RGBA8→YUV, codec profile, bit depth | Export config / muxer |

A 10-bit source may be delivered RGBA8 (explicit), worked in FP16, and output as 8-bit H.264. Each step is named and logged; none is inferred from another.

### 1.4 Precision matrix - measured guarantees only

| Source | Fast profile | Quality profile | Measured guarantee | Residual risk |
|---|---|---|---|---|
| 8-bit | RGBA8 unchanged | RGBA8 canonical → FP16 working | Fast path byte-identical; FP16 round trip ≤1 LSB on tested frames `[session/doc]` | Not all effect kernels measured |
| 10-bit | Explicit 16-bit canonical → RGBA8 boundary | 16-bit canonical → FP16 working | One adjacent 10-bit luma pair survives at mid-grey (E2E) `[doc/session]`; 10-bit GStreamer delivery 9/9 `[session]` | Not universal across tones/transfers; 16-bit GStreamer range unmeasured (B20) |
| 12-bit | Explicit conversion, loss | 16-bit canonical → FP16 | f16 spacing exceeds 12-bit steps near mid-grey (analysis) | Partial loss |
| 16-bit | Explicit conversion, loss | 16-bit canonical → FP16 | Not preserved (analysis) | Documented limit |
| HDR PQ/HLG | Clipped at delivery | Relative FP16 precision, clipped at delivery | No tone mapping implemented | EO12 scope |

FP16 is a working precision, not a source-preservation promise; decoder, colour conversion and source representation all affect the result.

### 1.5 Timebase

- Authoritative time is a rational `TimeBase { num, den }` plus a frame index.
- `pts_ms` is transport convenience only, never frame identity.
- Source PTS is preserved where available; synthetic PTS is flagged with a reason.
- VFR keeps per-sample durations; nominal FPS is never used for memo/cache identity.
- Memo and cache keys use the sequence frame index at the sequence timebase.

### 1.6 Presentation clock domain (AM-2)

- One monotonic presentation clock per active presentation context.
- Ordering by sequence-frame order (wrap-aware) or that clock - never raw source PTS across sources or after a seek.
- Domain resets on seek/generation/revision/profile change/re-attach.
- The clock advances only on accepted presentations.
- Acceptance = content identity + delivery identity + same-domain order.

### 1.7 Acceptance (Section 1)

Format matrix across every boundary; release-mode length enforcement; 8-bit regression hash unchanged; no format ambiguity; source/rendered cache scopes proven distinct (AM-1); presentation domain test (AM-2).

---

## 2. Wave 1 - contracts and correctness foundation (blocking)

Wave 1 **defines contracts and fixes correctness**. It does not qualify runtime behaviour that Wave 2 owns.

### 2.1 W1.1 Reconciliation first, then completion

Current state at HEAD `e0e39ab8d` - these must not be rebuilt or duplicated:

| Requirement | State | Evidence |
|---|---|---|
| Persistent FFmpeg 16-bit canonical stream | **Implemented** | `streaming/canonical.rs`, `spawn_canonical_stream`, byte budget `[session]`; decoder lib 137 pass |
| Spawn once per provider | **Implemented** | `[session]` |
| GStreamer `RGBA64_LE` for >8-bit | **Implemented** | caps + negotiated-string validation `[session]` |
| Byte-bounded 16-bit window queue | **Implemented** | `window_queue_capacity`, 64 MiB `[session]` |
| Canonical still-window routing | **Implemented** | `get_canonical_frame` >8-bit `[session]` |
| Canonical bridge `Rgba16`, Straight | **Implemented** | `video_frame_into_canonical_rgba16_with_color` |
| Format in transport identity | **Missing** | `VideoFrame` has no format (A F-01/B B3) |
| Consumer-driven precision | **Missing** | `preview_format()` is source-global |
| Release validation | **Missing** | `debug_assert` only (`frame_stream.rs:487-491`) |
| Still alpha | **Missing** | Declared Opaque (B2) |
| FP16 cache insert | **Missing** | RGBA8 payload under FP16 key (B4/C F-12) |
| 16-bit range/transfer measured | **Missing** | B20 |

Work: add representation identity, explicit RGBA8 boundary conversion, release validation, cancellation/deadline bounds for stills, and a 16-bit colour measurement. Keep the existing streams.

### 2.2 W1.2 Adjustment layers - complete contract

- **Ordering:** `(z_index, order_rank, clip_id)`. No `HashMap` order.
- **Accumulator meaning:** before an adjustment, `__composite_accumulator` = composite of all layers below, including earlier adjustment results.
- **Lifetime:** frame-scoped; re-materialized per adjustment; never stale; removed after use.
- **Mask:** adjustment mask applies to its result before layering.
- **Effect masks:** stay in the effect's input space.
- **Both executors share the pre/post hooks.**

```rust
// [sketch] shared by core.rs and fp16.rs
fn prepare_adjustment(node: &RenderNode, outputs: &mut OutputMap) -> Result<()> {
    if let RenderNode::Adjustment { input, .. } = node {
        if input.node_id == COMPOSITE_ACCUMULATOR {
            outputs.insert(COMPOSITE_ACCUMULATOR.into(), composite_below_current()?);
        }
    }
    Ok(())
}
fn finish_adjustment(outputs: &mut OutputMap) { outputs.remove(COMPOSITE_ACCUMULATOR); }
```

**Validator:** one and two adjustments, mask case, FP16 vs CPU parity, repeated-render determinism.

### 2.3 W1.3 Complete CPU/GPU semantics contract

Written and approved before either backend changes. Initial specification (source-space effects first), to be verified - CPU behaviour is a reference only where verified.

Per clip, in working space:
1. Resolve source time (trim, speed, keyframes).
2. Decode → canonical → working (once).
3. Clip effects in source space, authored order, each with its effect mask.
4. Transform (anchor, position, scale, rotation, flip, opacity).
5. Clip mask in layer space.
6. Composite by `(z_index, order_rank)` with blend mode.

Then:
- **Text:** source node - rasterize → effects (source space) → transform → mask → composite. CPU and GPU both run its effects.
- **Transition:** both sides evaluated to layer textures → transition kernel → transition layer blend/opacity → composite.
- **Adjustment:** Section 2.2; reads the composite below, applies effects and mask, layers back.
- **Global grading** after all layers; **Output** last.

**Validator:** named conformance suite (one case per rule) on CPU, RGBA8 GPU and FP16 GPU within documented tolerance.

### 2.4 W1.4 Merged / compound clips - recursive GPU evaluation

- Expand children recursively into a sub-graph texture; merged clip effects/transform/mask apply to it.
- Cycle and depth limits produce typed errors.
- Unsupported child nodes produce typed errors - never a transparent solid.
- Capability registry matches reality.

**Validator:** nested compound with effects GPU vs CPU parity; cycle; depth limit.

### 2.5 W1.5 Alpha, FP16 accounting and the pooling decision

- Stills declare real alpha; opaque only when true.
- Held-media and ring accounting use real bytes/pixel.
- FP16 readback reuses the bounded ring.
- **Pooling rule:** measure transient FP16 allocations/frame, peak VRAM and allocation time at 1080p multilayer. Pool only if a budget is exceeded; otherwise record KEEP with the measurement.

### 2.6 W1.6 Presentation lifecycle - contract definition only

Wave 1 defines the contract and unit tests; Wave 2 implements it.

```rust
// [sketch] observable states per backend
pub enum PresentationState {
    Delivered { seq: u64 },          // native: present call accepted; web: ORPV send accepted
    Uploaded  { seq: u64 },          // web only: canvas upload acked
    Presented { seq: u64 },          // strongest observable evidence; NOT scanout
    Failed    { seq: u64, reason: String },
}
```

- One presentation authority is chosen after verifying the current native/WebView lifecycle in code. Two authorities are not maintained.
- Physical scanout is explicitly not claimed.
- Readback exposes `pixels: Option<Vec<u8>>` and its format; never fabricated zeros.
- Ordering uses the presentation domain (AM-2).

### 2.7 W1.7 Worker failure - contract definition only

Define failure states, UI signal, and restart-or-fail-cleanly policy. Wave 2 implements supervision and the forced-panic qualification.

### 2.8 W1.8 Track visibility and mute

Evaluation filters visual clips on hidden tracks; audio mute is owned by the audio path. Validator: hide V1 → black monitor; mute A1 → silence in preview and export.

### 2.9 W1.9 Audio boundary - strict limitation

**Allowed only where playback correctness is blocked:**
- Live mute consistency with track state.
- A/V clock latency measurement and correction.
- Seek/preroll audio-session overlap.
- A decode safety cap only if a playback hang is demonstrated.

**Deferred to EO14:** sample-format coverage, whole-file decode/export changes, audio bit depth, extraction, companion waveforms, loop-click polish, long-export audio validation.

If a playback defect is blocked by a deferred item, record it and set the gate UNVERIFIED - never expand silently.

### 2.10 Wave 1 exit gate

Frame and semantics contracts approved; all W1 validators pass on CPU, RGBA8 GPU and FP16 GPU; 8-bit regression hash unchanged; presentation and worker contracts frozen with unit tests; no runtime qualification claimed yet.

---

## 3. Wave 2 - runtime reliability implementation and qualification (blocking)

Wave 2 **implements and qualifies** what Wave 1 defined.

### 3.1 W2.1 Media acquisition

| Item | Evidence | Change | Validator |
|---|---|---|---|
| Rotation | A F-02 | Orientation in the GStreamer pipeline; FFmpeg autorotate retained | 90° MP4 preview vs export |
| VFR | A F-07, §1.5 | Real PTS; no nominal-fps identity | VFR drift test |
| Unknown duration | A F-06 | No frame-0 clamp | 1/5/30 s requests on a N/A-duration fixture |
| nativePath parity | A F-27 | Export refuses a dead path | Dead-path export fails |
| Stills | A F-21, F-22 | EXIF orientation; animated policy | Rotated JPEG; GIF policy |
| Resolver ladder | A F-05 | Make env/PATH real or correct docs | Resolver unit tests |

Audio decode changes are limited by Section 2.9.

### 3.2 W2.2 GPU resources

Format/profile-aware pools; real byte accounting; validated uploads/readbacks (no silent zeros); release on cancel/error/device loss; profile-aware warm-up. **Validator:** sustained FP16 run with peak-VRAM and no-leak assertions; forced upload failure errors.

### 3.3 W2.3 Presentation runtime

Implement Section 2.6: choose one authority after lifecycle verification; keep or remove the fallback accordingly; reconcile activation on failure; record display only on verified acknowledgement; enforce same-domain ordering (AM-2); fix preroll readiness; update readback on stills or rename it. **Validator:** forced native skip/error still paints; backward-publication; readback vs screenshot in native/paused/playback modes; preroll interleaving.

### 3.4 W2.4 Worker supervision and playback

Implement supervision and restart (Section 2.7); cooperative shutdown; measure drop %, deadline misses and audible A/V drift by click/flash; correct device-latency bias; measure loop discontinuity.

### 3.5 W2.5 Wave 2 exit gate

Media matrix passes; one presentation authority implemented and qualified; worker restart qualified; playback measurements recorded; no format mismatch; audio scope stayed inside Section 2.9.

---

## 4. Wave 3 - cache correctness and indicators (blocking)

### 4.1 W3.1 Key identity with timebase - three-part proof per field

```rust
// [sketch] preview-cache profile identity
pub struct PreviewProfile {
    pub width: u32, pub height: u32,
    pub timebase: TimeBase,                 // replaces fps_bits
    pub tier: PreviewQualityTier,
    pub pixel_format: String,
    pub color_space: String,
    pub codec_id: String,
    pub codec_profile_version: u32,
    pub encoder_args_hash: String,
    pub renderer_build_id: String,
    pub bake_raster_scale_milli: u32,
    pub rendering_profile: RenderingProfile, // added by W3.1
}
```

For every added field (rendering profile, clip name when burned in, merged interiors, transition reverse, timing model):
1. Changing only it changes decoded pixels.
2. It changes the key.
3. The old artifact is not served.

Timing model: sequence timebase, frame→time mapping version, source-time remap model. Per-sample source PTS/duration stay in media metadata and the frame descriptor. Cache scope follows AM-1.

### 4.2 W3.2 Indicator contract

```rust
// [sketch] identity-scoped, not append-only
struct CacheIdentity { sequence_id: String, revision: u64, profile_hash: String, timebase: TimeBase }
struct Inner { identity: CacheIdentity, segments: BTreeMap<(i64,i64), SegmentStatusDto> }
fn apply_identity(&mut self, next: CacheIdentity) {
    if self.identity != next { self.segments.clear(); self.identity = next; }
}
```

Display states: NotRendered, Queued, Rendering, Rendered, Stale, Failed(reason), Evicted. Playback readiness is separate. The bar shows the In/Out range, coverage separately from current progress, clipped progress, failure reasons, and never green where the resolver refuses. **Validator:** state-machine tests (stale/disable-enable/clear/overlap/dimension mismatch); mark arithmetic at 30 and 59.94 fps.

### 4.3 W3.3 Storage lifecycle

First establish whether multiple instances are supported. If not: enforce and document. If yes: make shared index access safe with locking. Also: content-key dedupe; in-app corrupt-index recovery; persisted LRU; evicted quarantines; runtime corruption quarantined; commit-failure path cannot delete a valid artifact; terminal jobs reaped. **Validator:** concurrent clear+bake, corrupt-index boot, eviction restart, decode-failure quarantine.

---

## 5. Wave 4 - export correctness (blocking)

- **Validation:** structural (frame count == window, video/audio duration within one frame, expected streams) + expected-content fixture comparison on sampled frames. No blanket black rejection - black is legitimate when the fixture expects it. No placeholder success.
- **Codec/colour policy:** internal precision independent; 8-bit output conversion disclosed; requested high-bit-depth output without a verified path refused; colour tags match the actual conversion or are measured; pixel format validated against codec before spawn.
- **Sequence export:** preserve as a product capability and implement correctly (`%06d` paths, per-file validation, directory promotion). The UI may temporarily hide unsupported options until ready.
- **Settings/determinism/parity:** implement or remove exposed settings; remove dead native-H.264 UI; gate determinism or record variance; extension from container; one FP16→RGBA8 delivery conversion with a parity test.

---

## 6. Wave 5 - controlled qualification and performance

- **Continuous rule:** every performance-sensitive change (pooling, readback ring, stream spawn, queue sizing, warm-up) ships with a focused before/after measurement in its own evidence.
- **Environment:** fixed power plan, no background load, recorded host free RAM, FFmpeg hash, GPU adapter, binary hash, run order. Cold, warm and contended are separate. Results are host-scoped, never universal.

| Benchmark | Workload | Metrics | n |
|---|---|---|---|
| EPG-1 | 1080p30 multilayer | p50/p95 wall, ms/frame, stage timers, peak WS | 5 |
| EPG-2 | Same, both profiles | FP16 vs RGBA8 ratio, peak memory | 5 each |
| EPG-3 | Cold vs warm | run 0 separate | 5 |
| EPG-4 | 60 s real export | wall, correctness fixture | 3 |
| EPG-5 | 4K | peak WS/VRAM, OOM count | 3 |
| EPG-6 | 10 exports in one process | WS plateau | 10 |
| EPG-7 | Preview presentation | presented/s, deadline miss %, dropped % | 3 |
| EPG-8 | 1 h audio, mark-in 55 min | mix time, memory | 3 |

Budget rule: use existing product targets (the 28 fps preview gate exists). Export targets come from the controlled baseline and a product decision - no invented real-time guarantee.

Bottleneck rule: media_fetch dominant → acquisition; render_eval dominant → evaluation/renderer; presentation drops → delivery; encode/mux dominant → encoder. Optimize only the measured stage, then repeat the identical run.

---

## 7. Wave 6 - engineering simplification

Only after correctness and with call-site/runtime evidence: remove dead graph/transition caches, duplicate parallel compositor, reference dumps, `ExpectedKeyMemo`, `resolve_cached`, unused `durationMs`, native-H.264 remnants. Consolidate duplicate status contracts and FP16 delivery conversions. Resolve `export_chain` vs runtime export by evidence. Repair the CI parity gate and its path filters. Update stale documentation. Adopted third-party components are preserved with attribution.

---

## 8. Ownership - one owner per interface

| Interface | Owner | Implementers | Consumers |
|---|---|---|---|
| Frame representation (`FrameEnvelope`, `VideoFrame` format, descriptor validation) | **O1** | O6 implements providers against it; O1 owns the type | O2, O3, O4, O5 |
| Rendering semantics (ordering contract, graph meaning) | **O2** | O2 (GPU and CPU) | O3, O4 |
| `RenderedFrame` type | **O2** | O2 | O3 |
| Presentation lifecycle and delivery acknowledgement (sidecar, states) | **O3** | O3 | O2 produces the frame; frontend consumes |
| Readback/tap content contract | **O3** (payload presence/format uses O1's type) | O3 | scopes, AI vision, eyedropper |
| Cache/status identity and indicator DTO | **O4** | O4 | UI, O5 |
| Export policy (codec, colour, validation) | **O5** | O5 | - |
| Decoder/provider integration | **O6** | O6 | O1 contract consumed |
| Integration coordination (no code) | **IC** (AM-3) | - | All |

Rules:
- Only the owner edits a shared type or contract. Others file a change request.
- O1/O6: O6 never changes `VideoFrame`/`FrameEnvelope`; it implements providers against the frozen contract.
- O2/O3: O2 owns the render output type; O3 owns the handoff protocol and lifecycle. Neither changes the other's interface.
- Frozen interfaces record a contract hash; any change re-opens review and re-runs dependent validators.
- IC never changes a contract; it verifies compatibility, arbitrates scope, and records blockers.

---

## 9. Release protocol - contracts before parallel agents

```
Release 0 (SEQUENTIAL - contracts only)
  O1  frame/transport contract
  O2  rendering semantics contract
  O3  presentation lifecycle + worker failure contracts (definition)
  IC  records contract hashes and the status file
  Exit: contracts frozen, contract tests green, hashes recorded.
  No implementation workstream is released yet.

Release 1 (PARALLEL - disjoint files)
  O6  decoder/provider integration against the frozen frame contract
  O2  renderer semantics implementation + conformance suite
  O3  presentation/worker runtime implementation (Wave 2 items)
  O4  cache identity/status implementation (depends on O1/O2 timing fields)
  IC  checks compatibility, runs cross-boundary validators, records blockers
  Constraint: no shared-type edits; owners are the only writers.

Release 2
  O5  export correctness (depends on O1 descriptor + O4 identity)
  IC  cross-boundary qualification and status update

Release 3
  Wave 5 controlled performance (IC records results)

Release 4
  Wave 6 simplification (IC verifies call-site evidence)
```

No workstream is handed to an agent before its contract is frozen. Parallelism is allowed only across disjoint interfaces.

---

## 10. Wave exit gates

| Wave | Exit condition |
|---|---|
| 1 | Frame and semantics contracts approved; presentation/worker contracts frozen with unit tests; W1 validators pass on CPU, RGBA8 GPU, FP16 GPU; 8-bit hash unchanged |
| 2 | Media matrix passes; one presentation authority implemented and qualified; worker restart qualified; playback drop/drift measured; audio scope respected |
| 3 | Three-part key proofs pass; indicator state-machine tests pass; storage corruption/eviction/concurrency tests pass |
| 4 | Export gates pass on the default path; sequence export implemented or UI hidden; colour/duration/frame count validated |
| 5 | EPG-1...8 recorded; bottleneck named; targeted optimisation re-measured; eight production gates re-run |
| 6 | Every removal has call-site evidence; documentation updated |

IC signs each exit with the contract hashes and the validator evidence recorded in `docs/engineering-control/RENDERING_PROGRAMME_STATUS.md`.

---

## 11. Master checklist

**Wave 1 - contracts and correctness**
- [ ] Frame envelope + release validation (A F-01, B B3, F P1)
- [ ] Four precision concepts separated
- [ ] W1.1 reconciliation recorded; no duplication of existing 16-bit streams
- [ ] RGBA8 boundary explicit; FP16 consumes 16-bit
- [ ] Source/rendered cache scopes defined and proven (AM-1)
- [ ] Adjustment contract complete and tested (C F-02, F-03, F-07, F-08)
- [ ] Merged recursive GPU evaluation (C F-04)
- [ ] Semantics contract + conformance suite (C F-05, F-06)
- [ ] Still alpha (A F-20, B B2)
- [ ] FP16 byte accounting (B B1, C F-11)
- [ ] FP16 readback ring (B B6)
- [ ] FP16 pooling decided by measurement (C F-10)
- [ ] Timebase contract and VFR-safe identity (A F-07)
- [ ] Presentation lifecycle contract defined (D-03, D-04)
- [ ] Presentation clock domain defined (AM-2)
- [ ] Worker failure contract defined (D-12)
- [ ] Track hidden/mute in evaluation (C F-01)
- [ ] Wave 1 exit gate recorded

**Wave 2 - runtime**
- [ ] Rotation (A F-02)
- [ ] Unknown duration (A F-06)
- [ ] nativePath parity (A F-27)
- [ ] EXIF / animated policy (A F-21, F-22)
- [ ] Resolver ladder (A F-05)
- [ ] Presentation authority implemented after lifecycle verification (D-01, D-10)
- [ ] Activation reconciled (D-02)
- [ ] Meaningful identity (D-03)
- [ ] Displayed only on verified acknowledgement (D-04)
- [ ] Same-domain temporal ordering (D-07, AM-2)
- [ ] Preroll race (D-08)
- [ ] Readback absence/format (D-05, D-06, A F-33)
- [ ] GPU validation and release (B B7, C F-18)
- [ ] Profile-aware warm-up (C F-31)
- [ ] Worker supervision + forced-panic test
- [ ] A/V latency measured and corrected
- [ ] Loop continuity measured
- [ ] Cooperative shutdown
- [ ] Wave 2 exit gate recorded

**Wave 3 - cache and indicators**
- [ ] Rendering profile in key (E-01)
- [ ] Clip name (E-02)
- [ ] Merged interiors (E-03)
- [ ] Transition reverse (E-04)
- [ ] Timebase in identity, not fps bits
- [ ] Three-part proof per key field
- [ ] Identity-scoped status map (E-34)
- [ ] Stale green pruned (E-32, E-33)
- [ ] Bar clipped to marks; coverage separate (E-13)
- [ ] Progress and failure visible (E-36, E-37)
- [ ] Playback readiness separate
- [ ] Queue dedupe content key (E-16)
- [ ] Index locking + instance policy (E-23, E-25)
- [ ] Corrupt index recovery (E-24)
- [ ] LRU persisted, quarantine evicted (E-26, E-27)
- [ ] Runtime corruption quarantined (E-28)
- [ ] Commit-failure deletion fixed (E-29)
- [ ] Terminal jobs reaped (E-17)
- [ ] Wave 3 exit gate recorded

**Wave 4 - export**
- [ ] Structural + expected-content validation (F E4, E10, E14)
- [ ] No placeholder success (F E11)
- [ ] Colour metadata honest (F E5)
- [ ] 8-bit disclosure / high-bit-depth refusal (F E2)
- [ ] Pixel format vs codec (F E8)
- [ ] Sequence export implemented (product decision) (F E1)
- [ ] Settings implemented or removed (F E6, E7)
- [ ] Determinism gated (F E12)
- [ ] Extension from container (F E13)
- [ ] One FP16 delivery conversion + parity (F E15)
- [ ] Wave 4 exit gate recorded

**Wave 5 - qualification**
- [ ] Focused measurement per perf-sensitive change
- [ ] EPG-1...8 in a controlled environment
- [ ] Bottleneck named from data
- [ ] Targeted optimisation re-measured
- [ ] Eight production gates re-run

**Wave 6 - simplification**
- [ ] Removals with call-site evidence
- [ ] Duplicate contracts consolidated
- [ ] CI parity gate repaired
- [ ] Documentation corrected

---

## 12. Decisions and their gates

| Decision | Recommendation | Must be resolved before | Owner |
|---|---|---|---|
| Effect-order specification | Source-space effects before transform as the starting spec; final only after conformance passes | W1.3 implementation | O2 + user |
| Sequence export | Keep as a product capability; implement correctly; UI may hide options temporarily | Wave 4 | O5 + user |
| Multiple application instances | Establish the product requirement first, then enforce or share-lock the cache | W3.3 | O4 + user |
| Performance budgets | Use existing product targets; derive export budgets from the controlled baseline; no invented real-time guarantee | Wave 5 | User + lead |
| Merged clips | Recursive GPU evaluation | Decided | O2 |
| Audio scope | Playback-blocking only; EO14 owns the rest | Every audio change | O3 + user |

---

## 13. Completion definition

A work package is complete only with: defects addressed and root cause; files changed; focused unit/integration results; real-editor reproduction where applicable; before/after measurement where performance is claimed; RGBA8 **and** FP16 regression; dependent interfaces still valid; remaining limitations listed.

The programme is complete when the eight production gates are re-run and all pass - not when the checklist is ticked or the code compiles.

## 14. Final statement

This plan keeps the existing renderer, GPU executor, canonical frame foundation, GStreamer integration and content-addressed cache. It repairs shared contracts, completes missing functionality, removes conflicting implementations and qualifies every important boundary. It does not commission another audit, restart the renderer, reorder the EO roadmap, or duplicate the completed 16-bit media work.

**Execution order remains:** Release 0 contracts (sequential) → Release 1 parallel O6/O2/O3/O4 → Release 2 O5 + cross-boundary → Release 3 performance → Release 4 simplification.

VERDICT: PASS for the plan's internal consistency, ownership, sequencing and evidence mapping; UNVERIFIED for every correction until implemented and validated. No source code was changed.
