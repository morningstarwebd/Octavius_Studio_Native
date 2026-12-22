# PERFORMANCE AND QUALITY COMPARISON

Octavius Studio vs Premiere Pro vs DaVinci Resolve · 2026-12-22

## 1. Rule

No unsupported performance claim is made in this programme. Every statement is tagged:
**[Measured]**, **[Published]**, **[User-reported]**, **[Architecture estimate]** or
**[Unknown]**.

## 2. Benchmark environment (recorded)

| Field | Value |
|---|---|
| Hardware | Windows host; CPU/GPU not enumerated in this session; RAM class documented as 8 GB in project context |
| GPU | Not established; project context references GTX 1650-class testing historically |
| Competitor applications | **Not installed** — Premiere Pro and DaVinci Resolve cannot be executed here |
| Octavius build | **Not built or run** in this investigation |
| Test media | No common media/sequence was prepared |
| Measurement method | None executed |

Because the three applications cannot run under identical conditions on this host, a direct
benchmark is impossible. Per methodology, such a comparison is **[Unknown]**.

## 3. Directly measured comparisons

**None.** No startup time, playback FPS, seek latency, effect processing, export throughput,
memory or GPU utilisation was measured for any of the three applications in this
investigation. The only executed tests in the programme were two static frontend contract
tests for Octavius (12/12 assertions), which measure nothing about performance.

## 4. Published benchmarks

**[Unknown / not collected]** for all three. Retrieval of third-party benchmarks requires web
search, which was unavailable (HTTP 402 / `CLOUD_ONLY`). No external benchmark is quoted from
memory or assumed.

## 5. User-reported comparisons

**[Unknown / not collected]** for the same reason. No community claims are used as
specifications.

## 6. Architecture-based estimates

These describe structural ceilings, not measured speed.

### 6.1 Octavius (source-derived)
| Factor | Direction | Evidence |
|---|---|---|
| One render worker charging a 4-slot ring, newest-wins | Favours latency stability, limits multi-core frame throughput | draft 04 |
| Decode is the dominant, governor-uncontrollable stage | Playback ceiling follows source decode | draft 04 |
| Resolution-sensitive pixel work is governor-controlled | Quality degrades under load by design | draft 04 |
| IPC copies with byte gates (ORPV) | Fixed per-frame overhead | draft 04 |
| Snapshot-based undo (O(project) for most edits) | Edit latency grows with project size | draft 02 §5 |
| Synchronous project load on IPC thread | Long loads block the command thread | draft 03 D20 |
| Streaming export (constant memory) vs buffered WS path | Memory profile 0(1) vs O(frames) | draft 07 |
| FP16 quality profile narrow transition support | Quality mode may fail rather than slow down | draft 05 P4 |
| FFmpeg subprocess encoding | Throughput bounded by FFmpeg + process overhead; no in-house encoder | draft 07 |

### 6.2 Premiere Pro
**[Unknown]** at any technical depth: the user guide and system requirements were
unreachable; marketing pages state GPU-accelerated effects but no architecture is public.
Platform maturity is a fact of the product's commercial presence, not a measured speed.

### 6.3 DaVinci Resolve
**[Architecture estimate]** only from official claims: GPU-accelerated pipeline with
Metal/OpenCL/CUDA, multi-GPU support in Studio, hardware H.264/H.265 decode/encode
(R9). Its internal scheduling, caching and threading are not public.

## 7. Quality comparison by dimension

For each capability the mission asks for nine dimensions; where no evidence exists the cell
says so.

### 7.1 Video playback / preview
| Dimension | Octavius | Premiere | Resolve |
|---|---|---|---|
| Functional completeness | Comparable (clock, ring, cache, governor) | Unknown | Unknown |
| Output quality | Unknown (no capture) | Unknown | Unknown |
| Performance | Unknown | Unknown | Unknown |
| Reliability | Unknown (no runtime) | Unknown | Unknown |
| Usability | Comparable (single surface, hidden native experiment) | Unknown | Unknown |
| Workflow integration | Partial (WebGPU canvas; native surface experimental) | Unknown | Unknown |
| Extensibility | Unknown | Unknown | Unknown |
| Resource efficiency | Architecture estimate: bounded (64/256 MiB retention, 4-slot ring) | Unknown | Unknown |
| Professional suitability | Behind (no multicam, no HDR monitoring established, no measured perf) | Unknown | Unknown |

### 7.2 Rendering / compositing
| Dimension | Octavius | Premiere | Resolve |
|---|---|---|---|
| Functional completeness | Comparable (graph based, CPU+GPU, 14 node kinds) | Unknown | Comparable (Fusion) |
| Output quality | Unknown; source-identified CPU/GPU divergences (KI-01, KI-06) | Unknown | Unknown |
| Performance | Unknown | Unknown | Unknown |
| Reliability | Partial (parity gates can silently pass) | Unknown | Unknown |
| Professional suitability | Behind (no node compositor, no HDR output) | Unknown | Lead (Fusion) |

### 7.3 Colour
- Octavius: real grading kernels and a full colour-management library, but SDR Rec.709
  output, two inconsistent grading systems, no node graph, no HDR delivery.
- Resolve: official claims of node-based 32-bit HDR colour (Studio for HDR delivery) →
  Octavius **Behind** on workflow completeness, **[Unknown]** on measured quality.
- Premiere: **[Unknown]** (thin page, guide blocked).

### 7.4 Audio
- Octavius: real DSP (31 plugins, ~50 rack kinds, true-peak limiter), no AI dialogue
  enhancement/voice separation, no immersive audio, no sample-level editing.
- Premiere: AI audio restoration/separation stated (P4) → Octavius **Behind** on AI audio.
- Resolve: Fairlight claims 1,000+ tracks, automation, Atmos (R7/R9) → Octavius **Behind** on
  post-production depth; **[Unknown]** on measured fidelity.

### 7.5 Export
- Octavius: broad FFmpeg-backed codec surface, post-mux validation, atomic promotion; but
  extension collapse, buffered legacy path, no hardware encode control, no queue/upload.
- Resolve: Quick Export with direct upload, render queue, DCP (R8) → Octavius **Behind** on
  delivery workflow.
- Premiere: **[Unknown]**.

### 7.6 Stability and maturity
- **[Unknown]** for Octavius (no runtime evidence in this pass; known source-level defects).
- Premiere and Resolve are mature commercial products with large user bases; that is a
  market fact, not a measurement. For a fair statement: Octavius's stability cannot be
  shown comparable without runtime qualification.

## 8. What would establish real benchmarks (protocol for future work)

For each application, on identical hardware: the same 4K/1080p H.264 and ProRes clips, a
10-track timeline with 3 effects and 2 transitions, and an export to H.264 1080p. Record:
startup to interactive, project load, import of 20 clips, playback FPS and dropped frames,
scrub latency, 60 s export wall time, peak RAM, CPU and GPU usage, each repeated 5 times with
cache cold and warm. Octavius side must be a release build; competitor versions, editions and
project files must be recorded. Until that runs, all cross-product performance statements
remain **[Unknown]**.

## 9. Conclusion

No measured performance comparison exists. The only defensible statements are architectural:
Octavius has a bounded-memory, latency-oriented preview design and a snapshot-heavy undo model;
Resolve claims a multi-GPU, hardware-accelerated pipeline; Premiere's technical depth is
unreachable in this environment. Quality-wise, the strongest source-level evidence is that
Octavius's render paths are not yet semantically unified (CPU/GPU divergences, SDR-only output),
which is a quality risk that no competitor comparison can outweigh or excuse.
