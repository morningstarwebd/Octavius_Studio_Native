# 10 - Professional Editor Gap Matrix

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
**Classes:** D = Implemented and demonstrated · U = Implemented but unverified · P = Partially implemented · M = Missing · X = Intentionally deferred · N = Not required for the initial professional release.
No claim of parity with Premiere Pro or DaVinci Resolve is made - feature names are not parity, and neither product was measured on this hardware.

## Editing

| Capability | Class | Evidence / gap |
|---|---|---|
| Multitrack timeline | D | `octavius-core` reducer tests 341/341 (this session) |
| Frame-accurate trimming | P | Trim exists; multiple display→source mappings remain (D-07) |
| Ripple / roll / slip / slide | P | Ripple works; roll/slip/slide reducers exist but no UI producer `[package]` |
| Track operations | D | Reducer tests |
| Snapping | U | Implementation exists `[package]`; not exercised here |
| Grouping / linked selection | P | Linked clips supported; full grouping not established |
| Transitions | P | Implemented; registry allowlists disagree |
| Keyframes and interpolation | P | Three samplers with confirmed drift |
| Markers | U | Model exists; marker seek was reported defective `[package]` |
| Compound / nested editing | U | Implemented; GPU path fixed in source; no pixel proof |
| Multicam workflow | M / N | Not established as a product capability |
| Proxy workflow | M | `ProxyBinding` only in tests `[package]` |
| Text-based editing | M / N | Not established |

## Media

| Capability | Class | Gap |
|---|---|---|
| Import and ingest | D | `media_ops` + tests |
| Relinking | P | Adoption/relink path exists; duplicates reported |
| Proxy/original switching | M | Not end-to-end |
| Metadata | P | Probe data stored; units convention (seconds) needs a typed refactor |
| Bin and search | P | UI folders + filter helpers |
| Media lifecycle safety | P | No remove-media command / GC caller verified |
| Large-project performance | U | Not measured |

## Image and compositing

| Capability | Class | Gap |
|---|---|---|
| GPU/CPU parity | P | Oracle exists; parity unproven; cross-dissolve candidate |
| Masks | U | Implemented; coordinate parity not proven |
| Alpha compositing | U | Implemented; premultiplication conventions need the oracle |
| Blend modes | U | Implemented; at least one blend residual open |
| Effect stack | D | Evaluation tests reported 436/436 |
| Transform and motion | U | Implemented |
| Text and graphics | U | Text-shadow fixture changed; needs independent check |
| Colour management | P | SDR pipeline specified; HDR deferred |
| HDR pathway | X | Explicitly out of the current contract |

## Audio

| Capability | Class | Gap |
|---|---|---|
| Multitrack mixing | P | `ner-audio` 125/125 reported; live device unverified |
| Automation | P | Ramps fixed? Unit conventions still under test |
| Effects | U | Rack exists |
| Loudness and true-peak | P | Limiter exists; -1.0 dBTP headroom justification open |
| Channel layouts | P | Device stride defect reported |
| Preview/export parity | P | Different execution styles |
| Audio restoration | U | RNNoise adopted; not qualified |

## Export

| Capability | Class | Gap |
|---|---|---|
| Codec/container support | P | H.264/AAC MP4 proven; sequence paths newly derived |
| Frame accuracy | P | Validation now can compare one oracle frame |
| Audio | P | Duration checked when probe provides it; non-silence not checked |
| Colour metadata | P | SDR signalling only |
| Hardware acceleration | P | Registry incomplete |
| Render queue | D | `ExportQueue` with cancel tokens |
| Partial/cancel handling | P | In-job cancel works; exit-time cancel unwired |
| Validation | P | Content comparison optional, not mandatory |

## Workflow

| Capability | Class | Gap |
|---|---|---|
| Undo/redo | P | Core defects fixed; per-command strategy not unified |
| Autosave/recovery | U | Session lifecycle partially wired |
| Project portability | P | Versioned envelope; legacy readers preserved |
| VCS/versioning | X (product decision) | Implemented but disabled |
| Keyboard shortcuts | P | Fragmented shortcut system `[package]` |
| Workspace management | P | Workspace save/load handlers were reported unreachable |
| Accessibility | P | Modal focus handling reported incomplete |
| Agent-assisted editing | U | Agent tools exist; parity with UI commands unproven |

## Summary

| Class | Count |
|---|---|
| Demonstrated | 4 |
| Unverified | 13 |
| Partial | 24 |
| Missing | 4 |
| Deferred (product) | 3 |
| Not required initially | 2 |

The gap to a professional editor is therefore mostly **verification and integration**, not missing architecture: the largest clusters are partial rendering parity, partial media lifecycle, partial audio qualification and unverified live workflows.
