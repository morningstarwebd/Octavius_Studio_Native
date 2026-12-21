# Rendering correction programme: Release 0 interface contract

Version: **R0.1**. Scope: contracts only. This document freezes the interfaces
for the approved Rendering Correction Programme v3, including AM-1..AM-3.
It does not assert that current runtime code conforms. The existing production
`Rgba8Fast` output is a regression baseline; `Rgba16FloatQuality` must never
silently become RGBA8 working data. The sketches below define required fields
and invariants, not a second frame representation or a completed Rust API.

Authority: `docs/quality-audit/RENDERING_CORRECTION_PROGRAMME_V3_2026-12-20.md`
Part A and §§1–2, 8–10; accepted decisions AD-10..AD-16. Current code evidence:
`rust/export/crates/color/src/frame.rs`, `rust/export/crates/decoder/src/types.rs`,
`rust/export/crates/renderer/src/{types,frame}.rs`,
`rust/engine/crates/octavius-playback/src/frame_cache.rs`,
`apps/desktop/src-tauri/src/monitor_presentation/{sidecar,state}.rs`.
Only the owning workstream may revise an interface. A revision changes this
version and hash, reopens dependent validators, and is reconciled by IC.

## O1 — Frame and identity (owner O1)

`ner_color::frame::FrameDescriptor` is the sole authority for stored pixel
format, width, height, byte stride, alpha mode, stored-value colour metadata,
HDR metadata, rational timestamp, stream-local frame ID and source-colour
provenance. `FrameEnvelope` is a thin transport wrapper:
`{ descriptor: FrameDescriptor, identity: FrameIdentity, payload: Cpu(bytes) |
Gpu(handle) }`. It cannot invent defaults from byte length or profile. CPU
payload length is exactly `stride * height`; dimensions and rational timebase
terms are nonzero; `stride >= width * format.bytes_per_pixel()`; all arithmetic
is checked in release builds. GPU payload validation checks texture format,
extent, usage, device generation and representation against the descriptor.
An absent CPU readback is represented as absent pixels, never zero-filled.
Invalid or unsupported format, layout, colour/alpha declaration, identity or
conversion returns a typed error before consumption; it never guesses RGBA8.
Conversion creates a new descriptor naming the resulting stored values.

`FrameIdentity` has three distinct components. **Rendered content identity**
is `(sequence_id, sequence_frame_index, snapshot_revision,
rendering_profile, exact_sequence_timebase)` plus a timeline dependency hash
for cache reuse. **Source sample identity** is `(asset_content_hash,
stream_instance_id, rational_source_pts, rational_source_duration)`; the
source PTS/duration are sample-local and VFR duration is retained. Synthetic
timestamps require an explicit reason. **Delivery identity** is
`(context_id, attachment_id, generation, transport_seq)` and fences one
transport attachment; gaps in `transport_seq` are legal. `pts_ms` and
`transport_seq` are diagnostics, never content or cache identity. Rational
times compare by value with checked arithmetic (or normalized form), never
by floating milliseconds or nominal FPS. Source PTS is never compared across
different source streams or presentation domains.

Every cache entry declares exactly one `CacheScope`:
`SourceCanonical`, `RenderedWorking` or `RenderedDelivery`.
`SourceFrameKey = (asset_content_hash, rational_source_pts,
rational_source_duration, decode_pipeline_version, canonical_colour_policy_version)`;
it excludes sequence, revision and render profile. A source hit is allowed
across timeline revisions only after the current asset's **content fingerprint
is verified** against the key. Relinked paths may hit when content matches;
an in-place changed file must miss. If fingerprint verification is unavailable,
mark `UNVERIFIED` and do not reuse. A stream-instance ID fences live provider
state but cannot substitute for the content hash in persistent reuse.
`RenderedFrameKey = (rendered_content_identity, full_timeline_dependency_hash,
representation/output geometry as applicable)`. Both rendered scopes use it;
delivery additionally records its explicit conversion format/policy. Rendered
entries never hit across revision, profile, timebase or dependency changes.
No alias or promotion occurs between source and rendered scopes. A profile
change invalidates working/delivery entries, not verified source-canonical
entries. Existing timeline-baked preview artifacts are rendered entries.

Four independent precision facts travel with a frame: **source precision**
(source bit depth and tags), **delivered pixel format** (`FrameDescriptor.format`),
**working precision** (`RenderingProfile` → `WorkingFormat`), and **output
format** (encoder/container configuration). An 8-bit delivered image worked
in FP16 does not recover source precision. The fast profile remains RGBA8,
sRGB encoded, full-range, straight alpha; quality working pixels are RGBA16F,
linear Rec.709, full-range, premultiplied alpha. Explicit RGBA8 output
conversion is allowed at a named delivery boundary. HDR tone mapping and
high-bit-depth final delivery are outside this contract.

Current implementation gaps, not accepted behaviour: `VideoFrame` in
`decoder/src/types.rs` has no format/stride field and its validator assumes
four bytes per pixel; playback `FrameKey` lacks the full rendered identity.
O1 owns the transport type/validator; O6 adapts providers without changing
it. O4 owns cache implementation against these key families.

## O2 — Render meaning and output (owner O2)

The target semantic order for one frame is: resolve source time (trim, speed,
keyframes) → decode/canonicalize/enter working representation once → clip
effects in authored order in source space with each effect mask in its input
space → transform (anchor, position, scale, rotation, flip, opacity) → clip
mask in layer space → composite in deterministic
`(z_index, order_rank, clip_id)` order with blend mode. Text follows
rasterize → effects → transform → mask → composite. A transition evaluates
both sides into layer textures, runs its kernel, then applies transition
blend/opacity and composites. Adjustment layers read the composite of all
lower layers including prior adjustments, run effects and mask, and layer the
result back. Global grade follows all layers; output is last. Hidden visual
tracks do not contribute. Source-space effects before transform are the
approved plan's **starting specification**; final approval is gated by the
named CPU/GPU conformance evidence below, per plan §12. No backend may
silently choose another order.

The `__composite_accumulator` is frame-scoped, built from layers below the
current adjustment immediately before that adjustment, rebuilt for each
subsequent adjustment and removed after use, including on error. It never
survives a frame or refers to a prior adjustment's input. Compound clips
expand children recursively to a subgraph texture, then apply compound
effects/transform/mask. Cycle, depth exhaustion and unsupported child yield
typed failures, never a transparent fallback.

CPU, RGBA8 GPU and FP16 GPU must run the same named semantic cases with an
explicit per-case tolerance. Existing RGBA8 production hashes remain a
separate byte-preservation gate. No universal byte equality between CPU and
GPU is implied; tolerance must be justified by quantisation and representation.
`RenderedFrame` is owned by O2. It represents one evaluated content identity,
profile, dimensions, descriptor-equivalent format/alpha/colour and either
validated CPU bytes or a same-device GPU texture; empty CPU bytes on a
GPU-only frame mean no readback. The current `RenderedFrame` only derives
descriptor fields from `profile` and lacks full content identity; implementation
must attach the frozen identity at the handoff without redefining O1's
descriptor. The existing RGBA8 and FP16 profile encodings stay as declared in
`renderer/src/types.rs`; incompatible operations fail explicitly. O3 owns
delivery/presentation state, not this render output type.

Before dependent implementation is accepted, O2 supplies named tests for:
effect/mask order, transform/clip mask, deterministic equal-z ordering,
text effects, both transition inputs and blend, one/two masked adjustments
with repeated-render stability, nested compound/cycle/depth/unsupported
child, global grade/output order, CPU/RGBA8 GPU/FP16 GPU parity with recorded
tolerances, and unchanged representative RGBA8 output hashes. A test name,
fixture and measured result are required for each gate; no pass is asserted
by this document.

## O3 — Presentation and playback (owner O3)

One frame's lifecycle is `Evaluated → Rendered → Published → Delivered →
Uploaded/Presented`, or `Failed(reason, last_successful_state)` from any
stage. Evaluated means a timeline decision exists; Rendered means O2 has
produced the frame; Published means a frame plus identity is committed to the
handoff queue; Delivered means the selected backend accepted the transport
handoff (native present call or web send); Uploaded is a web canvas upload
acknowledgement; Presented is the strongest backend-observable presentation
acknowledgement. Neither state claims physical scanout. A send, queue insert,
or readback request cannot advance the presentation clock.

Each monitor attachment has one `PresentationDomain = (context_id,
attachment_id, generation, snapshot_revision, rendering_profile, clock_epoch)`
and one monotonic presentation clock. Acceptance requires the requested
rendered content identity, the current delivery identity, and same-domain
sequence order (with wrap/epoch-aware comparison). Source PTS is never the
ordering clock. The clock advances only when a current-domain presentation
event is accepted. A seek, generation bump, revision change, profile change
or reattachment starts a new domain: increment/fence its token, invalidate
and drain queued old-domain frames and sidecar acknowledgements, and reject
any late old-domain delivery or ack before it changes display state. Retained
old pixels may remain visibly marked obsolete, never valid for the new request.
A backward seek in a new domain is legal; backward publication within one
domain is rejected.

Acknowledgements identify the exact `(context_id, attachment_id, generation,
transport_seq, content_identity)` they confirm. Duplicate, missing and
expired acknowledgements are counted but cannot advance state. Native and
web backends may expose different strongest events; the application must
choose one presentation authority after lifecycle verification, as required
by plan §2.6/§3.3. That selection is a runtime decision, not a change to the
shared event vocabulary. Readback/tap returns a descriptor plus
`pixels: Option<bytes>` and the lifecycle stage at capture. Pixels are real
captured pixels or absent, never fabricated zeros or silently relabelled as
displayed. A render-stage tap cannot claim presented output.

Preroll readiness requires a current-domain frame accepted by the selected
backend and the corresponding current audio/session readiness decision;
an old-domain or merely published frame cannot satisfy it. Worker exit,
panic, device loss and failed handoff produce a typed `Failed` event with
context/generation/reason, clear or obsolete pending frames, notify the UI,
and either start a fenced new generation under an explicit bounded restart
policy or fail cleanly. No silent infinite retry or stale-frame success.
O3 defines this policy; Release 1 qualifies forced panic, seek/preroll
interleaving, late ack, backward publication, native/web skip/error and
readback content. Current `PresentationSidecar` keys by context/sequence,
and `MonitorState` has a separate validity model; these require adaptation
and cannot be counted as conformance now.

## Boundary validators and gate

| Boundary | Owner | Required validation |
|---|---|---|
| Decoder → canonical and canonical → graph | O1; O6 provider tests | Descriptor, payload, source timing/colour, explicit conversion |
| Graph → executor → `RenderedFrame` | O2 | Profile/format/alpha/colour, texture usage and device, semantic cases |
| Rendered frame → cache | O4 consuming O1/O2 | Scope, full rendered key, fingerprint for source reuse, no cross-profile hit |
| Rendered frame → handoff → monitor | O3 | Exact content/delivery/domain, queued invalidation, ack, readback |
| Renderer/cache → export | O5 consuming O1/O4 | Explicit output conversion, frame count/timing/colour validation |
| Cross-boundary matrix and release gate | IC | Same contract version/hash, producer/consumer tests and blocker evidence |

Status on publication of this contract is **defined, not implemented or
contract-tested**. Release 1 starts only after IC verifies that workstreams
have disjoint write scopes and consume this exact version. Product choices
that would change this shared contract return to the user; no agent silently
redefines an interface.
