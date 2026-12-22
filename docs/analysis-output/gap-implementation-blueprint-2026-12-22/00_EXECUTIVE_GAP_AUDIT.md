# 00 · EXECUTIVE GAP AUDIT

Octavius Studio Native · implementation-ready gap blueprint · 2026-12-22 · HEAD `0402ce46d`

## 1. Overall architecture state

Octavius is a ~780k-line hybrid NLE: a Next.js/React editor UI, a Tauri 2 shell (274 registered
commands), an Octavius-owned Rust editing engine (15 crates), a reused Rust export/render
runtime (19 members), plus connector and Python caption tooling. The authoritative edit state
is one Rust `Store` inside one `AppState`; the UI keeps an optimistic TypeScript mirror; a
fenced dispatch API provides receipts, revision fences and batch rollback. Persistence is
atomic and schema-gated; media is content-addressed; a snapshot-based VCS with semantic merge
exists but is product-disabled.

## 2. Main findings

1. **The gap to a professional NLE is mostly verification and integration, not missing
   architecture** - this agrees with `10_PROFESSIONAL_EDITOR_GAP_MATRIX.md` (4 demonstrated,
   13 unverified, 24 partial, 4 missing, 3 deferred, 2 not required initially) and with the
   source evidence gathered in this programme.
2. **The correctness foundation is real but not yet trusted**: CPU/GPU render divergence
   (merged clips, mask space, additive blend, family shaders), FP16 narrowness, SDR-only
   output, export path defects, boot-hydrate/recovery gaps, snapshot-heavy undo.
3. **Capability gaps split into four engineering classes**: absent verticals (multicam,
   smart bins, DCP, collaboration, control surfaces), model-without-consumer (proxy, VCS,
   interchange), format/library-only (HDR, ambisonic WAV, MIDI params), and internal-analogue
   (render DAG vs compositor, internal audio plugins vs SDK, transcript vs text-based editing).
4. **Two reducer implementations** (TS mirror and Rust authority) are a permanent
   divergence risk; the TS mirror implements 95 arms against 118 Rust registry strings
   (recorded in `03_DETAILED_IMPLEMENTATION_PLAN.md` CMD-01).
5. **No runtime qualification exists on this host**: no build, no live run, no benchmark.
   Every runtime claim is NOT TESTED or BLOCKED, never promoted.

## 3. What can be reused

| Existing asset | Reuse for |
|---|---|
| `octavius-vcs` snapshot/commit/merge engine | collaboration groundwork (not enabled), project history |
| `ner-mask-intel` ONNX Runtime integration | the model-management pattern for AI audio |
| `soundcraft-dsp` + `ner-audio` racks | neural enhancement insertion points |
| `render-graph` internal DAG | user compositing graph compilation target |
| `ner-color` colour science | HDR delivery plumbing |
| `octavius-media` proxy registry fields | proxy workflow wiring |
| `octavius-captions` word provenance | text-based editing mapping |
| preview cache + delivery ring | proxy/preview integration |
| dispatch receipts/id mapping | plugin/agent command contracts |

## 4. Highest-risk gaps

| Gap | Risk | Why |
|---|---|---|
| GAP-01 Multicam | High | Absent at model, command, UI and render levels; new identity model |
| GAP-04 HDR | High | Cross-crate contract (colour → renderer → encoder → muxer → preflight); existing metadata is discarded by design |
| GAP-05 Node compositing | High | Must not duplicate the render engine; persistence + evaluation + UI |
| GAP-06 AI audio | High | New inference runtime in the engine; quality must be measured |
| GAP-08 Collaboration | High | Product decision blocked; VCS disabled; network authority model |
| GAP-13 Cross-platform | High | Host layer is Win32-coupled (browser embedding, preview surface, PDH) |
| GAP-02 Text-based editing | Medium | Depends on transcript provenance and transactional edit compiler |
| GAP-03 Proxy | Medium | Model exists; integration is the work |
| GAP-10 Delivery | Medium | Export manager is single-job; DCP is a standards project |

## 5. Readiness verdict

| Verdict | Gaps |
|---|---|
| **Closest to implementation-ready** (existing model/contracts; integration work) | GAP-03 Proxy, GAP-11 Smart bins, GAP-02 Text-based editing (compiler), GAP-10 Delivery queue |
| **Blueprint-ready, needs one contract decision** | GAP-04 HDR (PQ convention + output contract), GAP-05 Node compositing (persistent graph vs reconstructed), GAP-07 Immersive (bus model after parity), GAP-12 Control surfaces (device protocol) |
| **Needs a new subsystem and measurement** | GAP-01 Multicam, GAP-06 AI audio, GAP-09 Plugin SDK |
| **Blocked by product decision** | GAP-08 Collaboration (VCS kill switch), GAP-13 Cross-platform (platform scope) |

**Overall:** the foundation workstreams (CMD/TIME/HIST/MEDIA/LIFE/RENDER/COLOR/EXPORT/AUDIO/
UI/AGENT/PERF/QUAL) remain the prerequisite programme. The 13 capability blueprints in this
set are designed to start only where they do not compete with that foundation, and each
records its dependency on it. This is consistent with the strategic conclusion that render
parity, export trust and persistence trust come before capability parity.
