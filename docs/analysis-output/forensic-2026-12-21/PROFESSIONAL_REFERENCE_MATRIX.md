# Professional Reference Matrix

**Date:** 2026-12-21
**Method:** Official vendor documentation and upstream source were retrieved directly (Firecrawl scrape) where available. Executable comparison against Premiere Pro and DaVinci Resolve was **not possible** in this environment (neither product is installed), so no performance number in this document is a comparison measurement. Octavius entries cite repository evidence.

## Sources actually retrieved

| Source | URL | Status | What it establishes |
|---|---|---|---|
| Kdenlive developer architecture | `https://raw.githubusercontent.com/KDE/kdenlive/master/dev-docs/architecture.md` | retrieved | Kdenlive is a Qt GUI over MLT; MLT owns the editing core (effects, clips, tracks, timeline). |
| MLT Framework design | `https://www.mltframework.org/docs/framework/` | retrieved | MLT is a pluggable multimedia framework: producers, filters, transitions, consumers; services loaded dynamically. |
| Shotcut feature list | `https://www.shotcut.org/features/` | retrieved | Wide format support via FFmpeg, native timeline editing, frame-accurate seeking, multi-format timeline, subtitle import SRT/VTT/ASS/SSA, image-sequence export. |
| DaVinci Resolve Edit page | `https://www.blackmagicdesign.com/products/davinciresolve/edit` | retrieved | Documented Edit-page workflow: media pool, drag-and-drop, three-point editing, automatic trim cursor, transitions/effects/titles. |
| Adobe Premiere product page | `https://www.adobe.com/products/premiere.html` | retrieved (marketing page only) | Product positioning only; no technical detail usable for architecture comparison. |
| Adobe hardware decoding/encoding help | `https://helpx.adobe.com/premiere/desktop/get-started/technical-requirements/hardware-accelerated-decoding-and-encoding.html` | **blocked (HTTP 403)** | Not examined. Recorded as unavailable rather than paraphrased from memory. |
| DaVinci Resolve Reference Manual (PDF) | `https://documents.blackmagicdesign.com/UserManuals/DaVinci_Resolve_20_Reference_Manual.pdf` | **not retrieved** (large PDF; would need a bounded parse) | Not examined in this pass. |
| Kdenlive manual | `https://docs.kdenlive.org/en/` | retrieved | Manual index confirms project bin / timeline / monitors / shortcuts structure. |

A limitation of the Premiere/Resolve columns: they express documented product capabilities and widely known behaviour, not measurements made here. Where a row says "documented", it means vendor documentation or product behaviour, not a number I measured.

## 1. Product-capability comparison (Dimension A: professional outcomes)

Legend: **Y** present/documented · **P** partial/qualified · **N** absent or not established · **U** unverified · **B** broken in the shipping path.

| Capability | Octavius (repository evidence) | Premiere Pro (documented) | DaVinci Resolve (documented) | Assessment |
|---|---|---|---|---|
| Non-destructive timeline editing | Y (Rust `Store` + reducer; 118 commands) | Y | Y (Edit page) | Architecture credible; 5 current editor contract tests fail in the fenced path. |
| Undo/redo bounded history | Y (120 depth + byte budget, Rust) | Y | Y | Octavius has known transaction defects (D-04, D-06). |
| Ripple/roll/slip/slide | P (ripple works; roll/slip/slide reducers exist but have no UI producer) | Y | Y | Capability registered but unreachable in Octavius. |
| Track lock honoured by every edit | **N** (ripple trim moves locked downstream tracks, D-03) | Y | Y | Data-integrity gap, not a style difference. |
| Compound/nested clips render | **B** (GPU path renders merged clips transparent, D-01; CPU renders them) | Y | Y | P0 correctness gap. |
| Hidden track produces no output | **N** (hidden flag ignored by evaluation/renderer, D-02) | Y | Y | P0 correctness gap. |
| Hardware decode/encode | P (GStreamer decode; FFmpeg encode; capability registry empty; software latch active) | Y (hardware decode/encode documented) | Y | Octavius HW paths exist but are not qualified; a stale software-decode marker is active on this host. |
| Proxy workflow | **N** end-to-end (`ProxyBinding` only used in tests) | Y | Y | Missing product capability. |
| Media management / bin | P (three inventories, no remove-media-asset command, no GC) | Y | Y (media pool, folders) | Lifecycle incomplete; data can diverge between file and memory. |
| Image-sequence export | **B** (advertised in UI; Tauri output path has no `%` pattern so `mux_sequence` bails, D-12) | Y | Y | Advertised-but-broken surface. |
| Export validation | P (container/dimensions/audio presence/duration; no content or audio-duration proof, D-15) | Y | Y | Weak delivery guarantee. |
| Crash recovery | P (native recovery implemented; TS kill-switch makes it unreachable, D-27) | Y | Y | Compiled but not a product feature. |
| Project version control | P (VCS library substantial; disabled in production, D-27) | P (project history/auto-save, not a DAG) | P (project backups) | Octavius's VCS library exceeds typical NLE versioning but is unreachable. |
| Captions/subtitles | P (whisper-rs generation, SRT/VTT import; accuracy unmeasured, D-43; regroup no-op) | Y | Y | Verification gap plus one broken interaction. |
| Multi-format timeline | U (mixed rates modelled; VFR probed but unused, D-26) | Y | Y | Not established. |
| GPU colour/compositing | P (RGBA8 default, FP16 quality profile; CPU/GPU divergence exists) | Y | Y (colour-managed) | FP16 work is real but not complete. |
| Audio mixing/DSP | P (strong DSP tests; 2.4–3.5 s session prep; stateful effect discontinuity, D-18/19) | Y | Y (Fairlight) | Strongest large subsystem, but latency and continuity defects. |
| Professional delivery formats | P (H.264/AAC MP4 proven; 10-bit/HDR delivery outside encoder contract) | Y | Y | Narrow verified delivery. |
| Installer/release qualification | **U** (installer config exists; no clean-machine test; release gate builds no installer) | Y | Y | Unverified. |

## 2. Engineering-implementation research (Dimension B)

These projects are used for **implementation patterns only**, never as a performance ceiling for Octavius.

| Reference | Implementation pattern observed | Relevance to Octavius |
|---|---|---|
| MLT Framework | One pluggable service model for producers, filters, transitions, consumers, loaded dynamically; applications configure rather than reimplement the multimedia core. | Octavius owns its engine and renderer but has **multiple registries and parallel implementations** (effect kinds across protocol/evaluation/renderer, transition allowlists, media inventories). MLT's single integration surface is a counter-pattern worth studying: one registry per concept, one dispatch. |
| Kdenlive | MVC: Qt GUI over MLT; the timeline model is not duplicated in the GUI. | Octavius has a TS optimistic mirror and a Rust authority; divergence is real (source-time mappings, lock coverage). Kdenlive's separation shows the value of one model with views. Octavius's mirror is deliberate, but needs one executing parity gate on every divergent semantic. |
| Shotcut | Thin application over MLT; wide codec support inherited from FFmpeg; native timeline editing without import; frame-accurate seek. | Octavius's decoder support is host-plugin dependent and its format matrix is mostly untested. Shotcut shows the value of leaning on one proven codec layer instead of qualifying decoders piecemeal. |
| DaVinci Resolve | Edit page with media pool, drag-and-drop, three-point editing, context-sensitive trim cursor; editing is one page of an integrated colour/Fusion/Fairlight pipeline. | Octavius separates preview and export paths (preview GStreamer, export FFmpeg). Resolve's integrated model is not directly comparable architecturally, but its interaction model (contextual trim tool) is a UX benchmark Octavius has not matched. |
| Premiere Pro | Documented hardware-accelerated decode/encode; mature project/media management. | The Adobe help page was blocked; only product positioning was retrievable. Octavius's HW paths cannot be compared without the technical page and cannot be measured without both applications. |
| Olive (experimental) | Graph-based processing, node/effect system. | Not used as a production benchmark (alpha project), only as an idea source for graph-based effect evaluation, which Octavius already has (`render-graph`). |

## 3. Where Octavius genuinely leads or matches

- **Rust-authoritative command model with revision fencing and receipts** (`dispatch_fenced.rs`, 118 registry commands, 275 IPC commands registered): a stronger correctness architecture than most open-source NLEs, whose timeline state usually lives in the GUI layer.
- **A real CPU+GPU renderer with measured GTX 1650/Vulkan parity evidence** (0–1 LSB on the EO08 gates) and an explicit RGBA8/FP16 working-format contract.
- **A substantial VCS library** (content-addressed DAG, merge engine, 580 tests) - more than typical NLE project history, even though the product surface is disabled.
- **Audio DSP test depth** (window reconstruction, keyframed automation parity, all ten cpal sample formats).

## 4. Where the gap is largest

1. **Correctness of the shipping render path** (merged clips, hidden tracks) - a professional editor cannot silently emit wrong pixels.
2. **Timeline transaction integrity** (lock scope, batch undo, track flags).
3. **Product surfaces that are compiled but unreachable** (VCS, recovery, roll/slip/slide, proxy).
4. **Delivery trust** (sequence export, extension naming, output validation).
5. **Release qualification** (CI runs a minority of suites; no clean-machine install evidence).

## 5. Unmeasured comparisons

No FPS, seek latency, export real-time factor, memory or startup number is compared with Premiere or Resolve here. Doing so requires both products on this same hardware, the same media with checksums, and the same project/timeline settings. What is recorded instead is Octavius's own measured baseline (`BENCHMARK_BASELINE.json`).
