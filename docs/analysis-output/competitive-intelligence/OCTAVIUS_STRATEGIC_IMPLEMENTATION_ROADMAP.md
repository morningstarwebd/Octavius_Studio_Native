# OCTAVIUS STRATEGIC IMPLEMENTATION ROADMAP

Prioritised, dependency-aware engineering roadmap derived from the gap register.
2026-12-22.

## 1. Sequencing principles

1. **Correctness before capability.** A feature built on divergent render paths inherits an
   unprovable quality claim.
2. **Evidence before optimisation.** No performance work without the measurement harness.
3. **Trust before convenience.** Export and persistence failures destroy user trust faster
   than missing features.
4. **One authority per concern.** Duplicate implementations are closed, not maintained.
5. **Differentiators last, but planned.** VCS, local AI and transactional editing are the
   long-term advantages; they are enabled only once the base is trustworthy.

## 2. Dependency graph (gaps)

```
G-25 (benchmark harness) ─┬─> G-06 undo scalability
                         ├─> G-19 proxy workflow
                         └─> G-26 stability qualification
G-01 render parity ──┬─> G-02 colour truth ──> G-09 grade versions ──> G-10 compositor
                     ├─> G-11 AI audio quality
                     └─> G-26
G-03 export ──> G-17 delivery queue
G-04 persistence ──> G-21 VCS product ──> G-15 collaboration
G-05 edit correctness ─┬─> G-08 text-based editing
                       └─> G-07 multicam
G-24 test integrity ──> all quality claims
G-14 audio parity ──> G-11
G-16 extensibility ──> G-20 generative providers
```

## 3. Waves

### Wave 0 — Measurement and safety net (no product behaviour change)
| Item | Gaps | Exit criteria | Complexity |
|---|---|---|---|
| Benchmark protocol implementation (playback, scrub, export, memory) | G-25 | Repeatable numbers on identical media, cold/warm, 5 runs | M |
| Parity harness: golden frames for every effect/transition; adapter required | G-01, G-24 | Failing test when GPU absent; per-kind coverage report | M |
| UI tests in CI | G-24 | Workflow runs 378 test files | S |
| Runtime qualification suite on target hardware | G-26 | Recorded FPS, drops, memory, crashes | M |

Rationale: every later claim depends on this. It is the cheapest multiplier.

### Wave 1 — Correctness foundations
| Item | Gaps | Exit criteria | Complexity |
|---|---|---|---|
| Render parity closure (merged clips, mask space, additive blend, family shaders) | G-01 | All parity tests green on CPU and GPU | L |
| Colour single truth (PQ convention, grading units, LUT node) | G-02 | One convention documented + cross-module tests | M |
| Export path correctness (extensions, sequence export, placeholder bake, dead options) | G-03 | Export matrix passes ffprobe validation | M |
| Persistence/recovery fixes (saved_revision, Rust autosave, clean_exit, silent failure) | G-04 | Boot-clean and crash-recovery tests | S |

Rationale: these are the defects that make a professional user distrust the product.

### Wave 2 — Editing core
| Item | Gaps | Exit criteria | Complexity |
|---|---|---|---|
| Undo classification single authority; no-op edits return no change | G-05 | Property test over all 118 commands | S |
| Delta-based history for effects/keyframes/masks/transitions | G-06 | Undo depth/latency benchmark improvement on 10k clips | L |
| One speed model for display↔source | G-05 | Single function used by split/trim/overwrite/evaluation | M |
| Production wiring for roll/slip/slide or explicit internal-only status | G-05 | Registry and producers agree | S |
| Audio path parity (one resampler) | G-14 | Bit-parity at 44.1/48/96 kHz | M |

### Wave 3 — Professional workflow
| Item | Gaps | Exit criteria | Complexity |
|---|---|---|---|
| VCS product enablement + honest UI states | G-21 | Save version → history → restore E2E | M |
| Media workflows: smart bins, proxies, relink, checksummed clone | G-18, G-19 | Media matrix tests | M |
| Delivery queue, presets, upload targets | G-17 | Queue serialisation + preset round-trip | M |
| Test-driven cleanup of dead IPC surface (59 commands) | - | Each command has a caller or is removed | S |

### Wave 4 — Capability parity
| Item | Gaps | Exit criteria | Complexity |
|---|---|---|---|
| AI dialogue enhancement / voice separation (local models) | G-11 | Measured quality/latency A/B | L |
| Text-based editing from transcript | G-08 | Transcript edits map to timeline commands | M |
| Multicam | G-07 | Sync, switch, flatten | L |
| Grade versions / groups | G-09 | CRUD + persistence | M |
| Scripting API | G-16 | Stable documented command API | L |

### Wave 5 — Long horizon / differentiators
| Item | Gaps | Exit criteria | Complexity |
|---|---|---|---|
| HDR delivery end-to-end | G-02 | HDR round-trip validated |
| Collaboration on top of VCS | G-15 | Two-client merge |
| Node compositor | G-10 | Only if product strategy demands |
| Immersive audio | G-12 | Only if product strategy demands |
| Cross-platform | G-22 | Only if product strategy demands |

## 4. Classification of recommendations (mission §16)

| Class | Items |
|---|---|
| **1. Must implement to reach professional NLE standards** | G-01, G-02, G-03, G-04, G-24, G-25 |
| **2. Must improve to match professional quality** | G-05, G-06, G-09, G-14, G-17, G-18, G-19, G-21 |
| **3. Worth implementing to surpass competitors** | G-08 (text-based editing on a local transcript), G-11 (local AI audio), G-16 (scripting), G-07 (multicam) |
| **4. Distinctive Octavius capabilities** | Transactional editing core; embedded semantic-merge VCS; fully local AI; rational timebase |
| **5. Not worth implementing** | Matching every Resolve FX/Fusion tool count; Fairlight console ecosystem; hardware control surfaces at this stage; immersive audio before stereo correctness |
| **6. Should be simplified or removed** | Legacy WS export pipeline (or the new one); Slint-era unused modules; unused ops modules; 4 context menus → 1; 3 drag mechanisms → 1; test-only duplicate browser host; `El` placeholder paths |
| **7. Requires further technical validation** | Multicam, HDR delivery, immersive audio, cross-platform, collaboration, node compositor |

## 5. Recommended first 90 days (engineering)

1. Land Wave 0 completely (measurement + parity harness + CI).
2. Close G-03 and G-04 (small, high trust impact).
3. Start G-01 parity closure with the merged-clip and mask-space fixes.
4. In parallel, unify the undo classification and remove no-op undo entries.
5. Gate every merge on the new harness, not on manual confidence.

## 6. What would change this roadmap

- Runtime qualification (Wave 0) revealing that preview decode, not render parity, is the
  dominant quality limit.
- Product direction choosing VCS/collaboration or AI-agent differentiation as the primary
  business bet (would move Wave 3/4 items earlier).
- HDR or immersive delivery becoming a customer requirement (moves G-02's HDR half earlier).
