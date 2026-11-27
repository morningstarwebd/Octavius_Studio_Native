# 06 — Interchange, templates and MOGRT: compatibility analysis and plan

This document answers the questions asked after the first adoption phases:
what either system can actually exchange, what is missing, what is compatible
with what, what the inlets/outlets and use cases are, and what it would take to
make Octavius a production-grade interchange editor.

All findings are read-only and evidence-backed. No code was changed for this
document.

---

## 1. Executive answer

| Question | Answer |
|---|---|
| Does Octavius import Premiere/DaVinci XML? | **No.** It only *writes* FCP7 XMEML (`connector/src/writers/xmeml-writer.ts`) as an export package. There is no XML parser/import command anywhere in the product. |
| Does FilmCraft import/export Premiere-style XML? | **Yes, bidirectionally and well tested.** `crates/interchange/src/fcp7.rs` (1,327 lines) + 485-line test suite with golden Premiere-style documents, proptests and nested-sequence coverage. This is the format both Premiere and Resolve exchange. |
| Does either support DaVinci `.drp`? | **No.** Resolve is reached through XMEML/FCPXML, not a native `.drp` parser. |
| Does either support MOGRT / `.aep`? | **No.** FilmCraft explicitly refuses `.mogrt` without opening it (`graphic_templates.rs:95-105`, `gtemplate.rs:246-249`) and ships its own `.fcgt` template format. Octavius has no MOGRT code, and its Essential Graphics menu entries are disabled stubs. |
| Is there any template system to host a MOGRT-like asset? | FilmCraft: **yes** — `.fcgt` JSON templates with editable controls, instantiation, rendering, thumbnails, library install/export (12 engine tests + 4 UI tests + golden image). Octavius: only caption/animation presets; `motion-graphic` clips are explicitly `NON_RENDERABLE`. |
| Can MOGRT be "adopted" from FilmCraft? | **No.** It does not exist in the donor. It would be new clean-room work on a proprietary Adobe container, with IP/asset-policy implications. |

**Decision taken (this session):** adopt the donor's *real* interchange and
template capabilities (XMEML round-trip first), do **not** implement MOGRT
decoding as part of the FilmCraft adoption. MOGRT remains a separate, explicitly
scoped future feature requiring its own compatibility and licensing decision.

---

## 2. Capability matrix

### 2.1 FilmCraft (donor)

| Format / feature | Support | Location | Evidence |
|---|---|---|---|
| FCP7 XMEML (Premiere dialect) | **Read + write** | `crates/interchange/src/fcp7.rs` | Golden `premiere_style_nested_and_transitions`, `rich_roundtrip`, `version_5_and_generators`, proptest |
| FCPXML 1.9–1.11 | **Read + write** | `crates/interchange/src/fcpxml.rs` | Round-trip for all 3 versions, proptest |
| CMX 3600 EDL | **Read + write** | `crates/interchange/src/edl.rs` | Drop-frame, dissolves, wipes, M2 speed, corruption test, proptest |
| OTIO JSON | **Read + write** | `crates/interchange/src/otio.rs` | Lossless round-trip via `metadata.filmcraft`, proptest |
| AAF (Edit Protocol, CFB) | **Read + write** | `crates/interchange/src/aaf/` | 17 tests incl. embedded/consolidated audio, nests, small sectors |
| OMF 2.0 (Bento) | **Read + write** | `crates/interchange/src/omf/` | Sample-exact audio round-trip, embedded audio from nests |
| ALE, WAV/AIFF helpers | Read + write | `src/ale.rs`, `src/wav.rs` | Unit tests |
| `.fcgt` graphics templates | **Full** | `project/src/gtemplate.rs`, `engine/src/graphic_templates.rs`, `render/src/graphic_clip.rs` | 8 built-ins, 12 engine + 4 UI tests, golden image |
| `.prproj`, `.drp`, `.aep`, `.mogrt` | **None** (MOGRT refused) | — | `xtask/src/main.rs:174` asset blacklist; refusal code above |

### 2.2 Octavius (product, excluding the donor folder)

| Capability | Support | Location | Evidence |
|---|---|---|---|
| FCP7 XMEML **export** | **Real** | `connector/src/writers/xmeml-writer.ts`, `buildXmeml` L24–205 | Fixture gate `connector/tests/m1-gate.test.ts`, `fixtures/{premiere,resolve}-reference.xml` |
| XML / EDL / AAF / OTIO / FCPXML **import** | **None** | — | No XML parser; `connector/src/utils/xml.ts` only escapes/writes tags |
| EDL / OMF / AAF / FCPXML menu export | **Disabled stub** | `apps/editor-ui/src/features/editor/menu-bar.tsx:352-355` | `disabled: true, tooltip: na` |
| ZIP package for Premiere/Resolve | **Real** | `runtime/src/package_job.rs`, `connector/src/package/package-builder.ts` | SHA-256 staged assets, `project.xml` + `manifest.json` + SRT |
| Baked alpha MOV for graphics | **Real with synthetic fallback** | `runtime/src/bake_job.rs:21-145` | Falls back to transparent color when renderer unavailable |
| MOGRT / Essential Graphics | **None** | `menu-bar.tsx:593-600` disabled | No `mogrt` string in shipped source |
| `motion-graphic` clip | **Recognised but non-renderable** | `snapshot/src/validate.rs:58,282-289`, `preview_pipeline/render.rs:495` | `NON_RENDERABLE_CLIP_TYPES` |

---

## 3. Inlets and outlets (where data enters and leaves)

### Inlets today
1. `apps/desktop/src-tauri/src/commands/project.rs:46-58` — `octavius_pick_project_file`, filter `["octavius","json"]` only.
2. Media drop/import — `bridge/native-drop-client.ts`, `commands/media.rs:388-448`; asset bytes go to content-addressed storage.
3. HTTP `/import` — asset upload only (`runtime/src/http_server.rs:209+`), not project import.

### Outlets today
1. `export.submit` → encoded media (mp4/mov/mxf/mkv/webm …) via the Rust encoder pipeline.
2. `connector.package.submit` → ZIP with `project.xml` (FCP7 XMEML), `manifest.json`, optional SRT, staged media and baked graphics; served via `GET /exports/:filename`.
3. `connector.bake.submit` → single ProRes 4444 alpha MOV.

### Where a real importer must plug in
- Parse/normalise into the canonical `ExportSnapshot` shape (`rust/export/crates/protocol/src/snapshot.rs`, `SNAPSHOT_VERSION = 2`) — **not** into UI state.
- Hand off through the existing native boundary `octavius_project_hydrate` (`commands/project.rs:139-169`), preserving authoritative JSON save/load.
- UI entry: existing Import menu item (`menu-bar.tsx:343`, `onImport`) plus file filters that already classify `xmeml/fcpxml/edl/otio` as text (`media/detect/extension-tables.ts:51-97`).
- Do **not** put domain parsing in the UI; keep it in a Rust crate (native engine owns parsing and calculations per repo rules).

---

## 4. Compatibility and use cases

| User goal | Today | With adopted XMEML round-trip | With `.fcgt` templates |
|---|---|---|---|
| Send a cut to Premiere Pro | Works (export package) | Works both ways: import Premiere XML back | — |
| Send a cut to DaVinci Resolve | Works (export package) | Works both ways via xmeml | — |
| Receive a Premiere/Resolve XML and continue editing | **Impossible** | Works with an explicit unsupported-feature report | — |
| Round-trip EDL/OTIO/AAF/OMF with audio | Impossible | Later phases (donor has mature implementations) | — |
| Editable lower thirds / titles with controls | Disabled stubs | — | Works: install, apply, edit controls, render, thumbnails |
| Open an Adobe MOGRT and edit its Essential Graphics properties | Impossible | Still impossible | Still impossible — needs new clean-room work |

**Interchange rule that must be preserved:** no format carries graphic/adjustment
clips (`filmcraft-main/crates/interchange/README.md:66-78`). They must be
reported in an export report and become media-less clips/gaps, never silently
dropped. Tests: `crates/interchange/tests/uncarried_clips.rs`.

---

## 5. What must be built, in order

| Phase | Scope | Why first | Acceptance |
|---|---|---|---|
| **4 — Renderer parity** | GPU monotone-curve parity; creative look/intensity; scopes HLS + summary | Closes the already-documented colour limitations; contained and testable | CPU↔GPU byte parity; look intensity 0 identity; native HLS scope test |
| **5 — Audio gaps** | ducking, full PEQ wiring, GCC-PHAT sync, loudness oracle parity | Donor mature, Octavius gaps narrow | Per-effect native signal tests; no new stubs |
| **6 — Interchange core** | Port donor `crates/interchange` FCP7 XMEML reader/writer into a new `ner-interchange` crate adapted to `ExportSnapshot`; then EDL, OTIO; then AAF/OMF | This is the actual Premiere/Resolve exchange path | Golden Premiere document import/export, proptest round-trip, explicit unsupported report, fail-closed on malformed input |
| **7 — Templates** | Port donor `.fcgt` (`gtemplate.rs` + controls + engine commands) into Octavius native clip/graphic pipeline | Gives editable motion-graphics without proprietary formats | install → apply → edit controls → render golden → export/install round-trip |
| **8 — MOGRT (separate decision)** | Clean-room `.mogrt` ZIP/property reader mapped onto `.fcgt`-like controls | Only if explicitly approved; IP-sensitive | Legal/IP sign-off first, then parser tests with self-generated fixtures |

---

## 6. Risks and non-goals

- **Do not** claim production readiness from a green unit suite: E2E with Premiere and Resolve, fresh-process project reopen, and an independent audit are still required.
- **Do not** silently drop unsupported interchange elements — fail closed with a typed report.
- **Do not** copy the donor's known wiring defects (see `01_CAPABILITY_GAP_AUDIT.md` §2.4).
- **Do not** add Adobe artwork, fonts or proprietary assets; the donor's asset policy is strict and should be respected.
- `.prproj` and `.drp` native project formats are out of scope; interop is via XML.
