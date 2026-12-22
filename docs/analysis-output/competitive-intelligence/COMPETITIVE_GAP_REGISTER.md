# COMPETITIVE GAP REGISTER

Every meaningful gap between Octavius and the professional standard set by Premiere Pro /
DaVinci Resolve, with evidence, root cause and impact. 2026-12-22.
Competitor references: P# = Premiere source, R# = Resolve source (see the research documents).

Priority: **Critical** (blocks professional correctness) · **High** (blocks professional workflow)
· **Medium** (workflow/quality improvement) · **Low** (polish).

| Gap ID | Subsystem | Competitor benchmark | Current Octavius state | Required outcome | Root cause | Proposed solution | Dependencies | Performance impact | Complexity | Priority | Verification |
|---|---|---|---|---|---|---|---|---|---|---|---|
| G-01 | Render | Both render effects in real time (P3, R9) | CPU=113 kernels, GPU=106 with 54 family approximations; merged-clip and mask divergences (KI-01/06) | One frame semantics across CPU/GPU | Two independently written render paths, no parity contract | Reference backend + per-kind golden parity; fail without adapter; dedicated kernels or explicit approximation | Render graph, test infra | Neutral to positive | High | **Critical** | Golden-frame parity for every kind on both backends |
| G-02 | Colour | Resolve: 32-bit node-based HDR colour (R5, R9) | SDR Rec.709 output; two PQ conventions; grading/Lumetri unit mismatch; no user LUT stage | One documented colour pipeline incl. HDR output | Colour library not plumbed to frame contract; two grading engines | Unify PQ + parameter contract; LUT node; HDR frame metadata + Rec.2100 output | G-01, frame contract | Neutral | High | **Critical** | Round-trip test through decode→grade→encode with HDR metadata |
| G-03 | Export | Resolve: reliable delivery to many formats (R8) | Extension collapse, sequence export blocked, bake placeholder, dead AccelMode | Every chosen codec/container produces a valid file or an explicit error | Path/extension mapping and legacy pipeline duplication | Fix mapping; fail loudly on placeholder; one pipeline | - | Positive (less rework) | Medium | **Critical** | Export matrix test: format × container → ffprobe validation |
| G-04 | Persistence | N/A (data loss is table stakes) | Boot hydrate boots dirty; recovery gaps (KI-11/27/28/29) | No false dirty, no silent recovery gaps | Hydrate path not aligned with load path | Advance saved_revision; Rust autosave; persist clean_exit | - | Neutral | Low | **Critical** | Boot clean-project test; crash-recovery tests |
| G-05 | Editing | Both: precise trim family (R3) | Roll/slip/slide TestOnly; no-op undo entries; 3 speed models | All edit tools production-wired and consistent | Registry/UI wiring gaps; duplicated semantics | Wire producers; single undo classification; one speed function | G-06 | Positive | Medium | **High** | Reducer property tests over all 118 commands |
| G-06 | Editing | Professional undo depth | Snapshot-heavy undo, 120/64 MiB cap | O(touched) undo for all common edits | Exact inverses for 7 variants only | Extend delta history kinds | History API | Positive on large projects | High | **High** | Undo depth/latency benchmark on 10k-clip project |
| G-07 | Editing | Multcam (R11) | Not established | Multicam editing | Not implemented | Multicam group model + viewer switching | Timeline, playback | Unknown | High | **High** | Multicam workflow test |
| G-08 | Editing | Text-based editing (P1) | Transcript pipeline exists, no text-based timeline editing | Edit timeline from transcript | Not implemented | Bind transcript segments to clips; text edit commands | Captions, dispatch | Neutral | Medium | **High** | Reorder/trim via transcript contract test |
| G-09 | Colour | Grade management: versions, groups, trim passes (R2) | Single grading state per clip | Versioned grades, groups, trim passes | Not implemented | Grade version model in project + UI | G-02 | Neutral | Medium | **Medium** | Grade version CRUD + persistence test |
| G-10 | Compositing | Fusion node compositor (R6) | Clip/effect/transform/mask pipeline only | Node-based compositing environment | Architectural scope | Separate compositor module reusing render graph | G-01 | Unknown | Very high | **Low** | - |
| G-11 | Audio | AI dialogue enhancement / voice separation (P4, R9) | Real DSP racks; RNNoise only in Audio Lab | AI cleanup + voice separation | No AI audio models integrated | Integrate local models behind effect kinds | AI runtime | Heavy (model cost) | High | **High** | A/B quality + latency measurement |
| G-12 | Audio | Immersive/Atmos (R7, R9) | Stereo-oriented session | Multichannel/immersive bus | Not implemented | Extend bus format + panner | Audio session | Unknown | Very high | **Low** | - |
| G-13 | Audio | Sample-level waveform editing (R7) | Waveform display only | Sample editing | Not implemented | Zoom-to-sample pencil editor | Timeline UI | Neutral | Medium | **Low** | - |
| G-14 | Audio | Audio path parity | Two resamplers across paths | Identical mix in both paths | Different implementations | One resampler + parity test | - | Neutral | Medium | **Medium** | Bit-parity test at 44.1/48/96 kHz |
| G-15 | Collaboration | Blackmagic Cloud multiuser (R10) | Embedded VCS disabled; no cloud | Shared project editing | Product decision; kill switch | Enable VCS, then sync layer | G-21 | Unknown | Very high | **Medium** | Two-client merge test |
| G-16 | Extensibility | Scripting API (R9), plugin ecosystem | None established | Scripting/plugin surface | Not implemented | Define stable API over dispatch | Architecture | Neutral | High | **Medium** | API contract tests |
| G-17 | Delivery | Render queue, direct upload, DCP (R8) | Single export with watchdog | Queue + presets + upload targets | Not implemented | Job queue in export manager | G-03 | Positive | Medium | **Medium** | Queue/serialisation tests |
| G-18 | Media | Smart bins, metadata workflows, clone/backup (R8) | Folders; 200-function metadata partial | Metadata-driven organisation + verified backups | Not implemented | Smart-bin queries; checksummed clone | Media ops | Neutral | Medium | **Medium** | Bin query + clone checksum tests |
| G-19 | Media | Proxy workflow | Registry with no Rust callers | Generate/use proxies | Not wired | Wire proxy generation to preview cache | Playback | Positive for 4K | Medium | **Medium** | Proxy playback test |
| G-20 | AI | Generative video/sound (P1, R2) | None | Optional generative providers | No backend | Gateway tool for generation providers | AI gateway | Heavy (cloud) | Medium | **Low** | - |
| G-21 | VCS | Version control of projects | Library strong, product disabled | Usable version history | `VCS_ENABLED=false` decision | Enable per product decision; fix UI messaging | G-15 | Neutral | Low-Medium | **High** | History/save/restore E2E |
| G-22 | Platform | macOS/Linux (R12) | Windows-only | Cross-platform | Platform-specific code (win32 surfaces, PDH telemetry) | Abstract platform layer | Multiple | Unknown | Very high | **Low** | - |
| G-23 | Hardware | Control surfaces (R12) | None | Panel support | Not implemented | MIDI/HID mapping layer | Transport | Neutral | High | **Low** | - |
| G-24 | Test integrity | Professional QA | GPU/parity silently pass; UI tests not in CI | Green means evidence | Test harness design | Require adapter; add UI tests to CI | - | Neutral | Low-Medium | **High** | CI failing when adapter absent |
| G-25 | Performance | Measured performance | No benchmarks | Reproducible benchmark suite | No harness | Build protocol in `PERFORMANCE_AND_QUALITY_COMPARISON.md` §8 | - | Enables all perf work | Medium | **High** | Published measurements |
| G-26 | Stability | Mature commercial products | No runtime evidence in this pass; known defects | Qualified stability | Unverified runtime | Runtime qualification suite on target hardware | G-01, G-03, G-04 | - | Medium | **High** | Crash-free session metrics |

## Closure notes for the Critical/High set

- **G-01/G-02/G-03/G-04** are correctness gaps: each has a concrete failing behaviour identified in source, and each is closable with existing architecture (no new product concept required).
- **G-05/G-06/G-21/G-24** are workflow/trust gaps: production wiring, undo scalability, enabling the VCS already built, and making tests meaningful.
- **G-07/G-08/G-11/G-25/G-26** require new subsystems or runtime qualification and therefore carry the highest uncertainty.

## What is deliberately NOT registered as a gap

Feature accumulation for its own sake is excluded: e.g., matching every Resolve Resolve FX, Fusion tool count, or Fairlight console. The register keeps only gaps with a professional-workflow impact that Octavius could plausibly close with its architecture.
