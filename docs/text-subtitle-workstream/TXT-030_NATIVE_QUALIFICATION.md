# TXT-030 — Native qualification (report)

Qualification-only slice: no migration, browser-renderer, native-renderer,
export or golden changes. TXT-029 discrepancies B1–B5 are carried forward
unadjusted; nothing browser-side is reinterpreted as PASS.

## Identity and method

- Frozen baseline: TXT-029 close identity `eec0998eea9d` (132 files,
  BUILD_ID `pV_xUTIB_ZIUWzPg3GrrM`, ledger 210, golden spec SHA-256
  `75EC58B5…CD7C2`). Slice freeze `6274d3648659` (133 files; diff = our
  `contracts.json` + external `NAVBAR_MENU_FLOW.md`). Snapshot:
  `evidence/TXT-030-baseline-identity-eec0998eea9d.json`.
- Two native legs attempted:
  - **Leg A (library native render):** probe crate under allowed path
    `tools/text-subtitle-qc/txt030-native-probe/` builds TXT-029-identical
    fixtures (F1 migrated canonical caption; F1+softFocus preset shape;
    typography/effects grid) as engine `Project`s and renders via
    `octavius_playback::scene::render_monitor` at defined timestamps,
    480×270 and 1920×1080. No renderer code changed.
  - **Leg B (Tauri app session):** `cargo build` of `apps/desktop/src-tauri`
    (debug) to launch the real app with WebView2 CDP attach. **Blocked**
    (see N3/N4); no binary produced, no GUI session ran.
- Existing certification frames (TXT-025-produced, Rust export-path render)
  re-measured as supporting evidence, labelled export-path, not preview.

Recorded condition differences vs the TXT-029 browser leg: engine default
font face (browser: Inter/Inter-Bold CSS); native timed evaluation applies
wordBehavior/animation at timestamp (browser dock is a static/base-state
preview); raster scale differs (CSS px in dock vs canvas px). Effect values,
fixture text and timestamps are identical.

## Leg A results (native library render)

### F1 migrated canonical caption (`I`, 0–5000 ms)

| Timestamp | Ink px (480×270) | Ink px (1920×1080) | Verdict |
|---|---|---|---|
| 0 / 1000 / 2500 / 4900 | 27 (identical checksum) | 399 (identical checksum) | Static in-window PASS |
| 5500 (after window) | 0 | 0 | Window correct PASS |

- Core colour: brightest pixels `(156,211,61)` ≈ `#A0D83E` — the single
  word is the *active* word under `currentWord`, so the timed native render
  shows `activeColor`, not the white fill (browser dock showed white base
  state). Semantics differ by surface; documented as N2, not a defect verdict.
- Glow: halo extends 934–981 (g>10) around core 953–963 at HD — ≈19 px
  beyond core sides (faint extent 932–984). Glow is rendered; exact CSS-px
  parity is not comparable across raster scales.
- Black stroke on black background: not measurable (both surfaces).

### F1 + softFocus (`animations.in.name`, `animDurationMs:400`) — B5 native side

Ink ramp HD: t=0 `0` → t=100 `104` → t=200 `199` → t=400 `399` → t=1000 `399`;
t=400 checksum **equals** the static canonical checksum; t=0 equals the
empty-control checksum. Native animation motion is **proven at pixel level**
(955 px differ from settled at t=0/100/200). Browser-side motion remains
NOT TESTED (TXT-029 B5 browser half unchanged).

### Typography/effects grid (`I`, 80px, red; shadow; glow blur10/spread2; stroke blue3+yellow6)

- Red core exact `(255,0,0)` (567 px HD; bbox x934–954, y14–40). PASS.
- Glow: dim green falloff present (halo bbox x921–967 ≈13 px beyond core;
  loose-green 152 px HD) but below strict TXT-029 thresholds. Present.
- Stroke: **yellow (last layer) visible** (70 px, extends y12–42); **blue
  (first layer) zero pixels at any threshold**. Native paints wider later
  stroke over narrower earlier one; browser TS shows first layer (D2
  single-slot). Browser≠native for multi-layer stroke — discrepancy N1.
- Shadow black-on-black: not measurable on either surface.

### Controls

Empty project renders 0 ink at both sizes (control PASS).

## Leg B results (Tauri app session) — NOT TESTED, proven blocked

- `cargo build` (apps/desktop/src-tauri, debug, jobs=1) failed at
  `whisper-rs-sys` build script: bindgen `Unable to find libclang`
  (log preserved: `evidence/TXT-030-tauri-build.log`).
- System search: no `libclang.dll`/`clang.dll` under Program Files (incl.
  any VS install — none present), user dirs, or rustup toolchains.
- The whisper feature is hardcoded in the shell manifest
  (`octavius-captions features=["backend-whisper",…]`); removing it would
  require a source edit — forbidden for this qualification slice.
- Even with a binary, the embedded frontend `apps/editor-ui/out/` (2026-12-13)
  contains **no** TXT-028 migration code (marker search: 0 chunks) — a
  same-day shell build would embed pre-migration UI (N4). Regenerating it
  replaces the frozen `.next` build and needs RAM headroom another session
  was actively using; not attempted.
- Therefore: native app loading, native controls, native persistence, and
  the native monitor surface presentation are **NOT TESTED**. A CDP native
  probe script was prepared (`cdp_txt030_native.mjs`, Temp) but never ran;
  its absence is not evidence either way. B1 (fontSize/fill) remains
  NOT DRIVEN in every runtime.

## Certification frames (TXT-025 evidence, re-measured, unchanged)

Hashes identical to slice start (manifest `C4D1D9E9…`, frame-000 `00344D4E…`,
frame-008 `E61521AB…`, frame-019 `90BED695…`, final.mp4 `FB9FA844…`).
Native export-path frames show text growth 1099→4770→5785 non-black px;
warm glow pixels ≈(163,140,25) ≈ `#FFD700` at ~0.64 scale (638 px). This is
export-path evidence reused from TXT-025 — **not** a TXT-031 export
qualification.

## Gates

- Focused TS 40/40 PASS; `tsc --noEmit` exit 0.
- Golden: `caption_template_suite_resolves` ok; spec hash unchanged.
- QC gate TXT-030: PASS (regressions=0). `check` scope FAIL structural
  (whole uncommitted tree vs HEAD; B4 stands, kept separate from gate PASS).
- Probe builds: tauri-build FAIL (N3, log preserved); probe crate build+run
  exit 0 at both canvas sizes (log `evidence/TXT-030-probe-build.log`).

## Discrepancy disposition

| ID | Disposition |
|---|---|
| B1 fontSize/fill NOT DRIVEN | **Open, unchanged.** No runtime (browser/native) has driven these controls. |
| B2 monitor | **Open, narrowed.** Browser monitor: no text (stands). Native *library* renders text at timestamps (Leg A), but native *app monitor surface* NOT TESTED (Leg B blocked). Not resolved. |
| B3 freeze exception | **Recurred.** 17 external files changed since freeze (TS menu/navbar/preview-surface/settings/tests + gpui; plus `NAVBAR_MENU_FLOW.md` already in freeze diff, and our 4 TXT-030 files). **No rust/engine or rust/export sources** changed — Leg A renders remain against frozen Rust. Close identity `ee76aa89b293` (148 files, BUILD_ID `pV_xUTIB_ZIUWzPg3GrrM` preserved) rebuilt with attribution, verify PASS. |
| B4 QC scope vs gate | **Stands separate.** Gate PASS; scope check FAIL (structural). |
| B5 animation | **Native side resolved** (pixel ramp + settle identity). Browser side still NOT TESTED. |
| N1 multi-layer stroke | Browser first-layer vs native last-layer-visible (blue 0 px). Open (D2 family). |
| N2 currentWord colour | Native timed shows activeColor; browser dock shows base fill. Different surface semantics — documented, no defect verdict. |
| N3 libclang | Tauri shell cannot build in this environment (whisper bindgen). GUI leg NOT TESTED. |
| N4 stale embedded frontend | `out/` predates TXT-028; future native session needs frontend regen (new BUILD_ID) + libclang. |
| N5 glyph scale/anchor | At HD, 32px glyph core is 11×10 px top-anchored (default layout, no box fixture). Observation; placement parity needs positioned fixtures. |

## Dimension verdicts (kept separate)

| Dimension | Verdict | Basis |
|---|---|---|
| Source | PASS | No slice source changes (probe harness in allowed `tools/` only); external movement attributed (B3) |
| Unit | PASS | 40/40 focused TS; tsc clean |
| Contract | PASS | Golden untouched (hash); QC gate PASS; certification hashes unchanged |
| Integration | PARTIAL | Bridge→evaluation→renderer pipeline proven by Leg A renders; app-level load/persist integration NOT TESTED (Leg B blocked) |
| Browser | PARTIAL | Carried TXT-029 verdict unchanged; no new browser run; B1/B2 not reinterpreted |
| Native | PARTIAL | Library preview-render proven at timestamps (static/animation/glow/stroke pixels); Tauri app session, controls, persistence, monitor surface NOT TESTED |
| Visual | PARTIAL | Agent-inspected crops + measurements; independent inspection pending |
| Export fidelity | NOT TESTED | Cert frames reused as labelled prior evidence only |
| Performance | NOT TESTED | — |

## Evidence hashes (SHA-256[:16])

| Artifact | Bytes | Hash |
|---|---|---|
| txt030-native-out/manifest.json | 2337 | 0F14223324AE7DF2 |
| txt030-native-out-hd/manifest.json | 2355 | 4AD5D78F131B2859 |
| txt030-native-out-hd/f1-migrated-t1000.rgba.png | 7109 | 99B9ECF82782035A |
| txt030-native-out-hd/typo-grid-t1000.rgba.png | 7259 | 35DD639030BCF8F4 |
| txt030-native-out-hd/f1-softfocus-t200.rgba.png | 6672 | B0880B2568867F1D |
| TXT-030-tauri-build.log | 18348 | F7862F610CA681E8 |

Full frame sets (480×270 + 1920×1080, all timestamps) preserved under
`evidence/txt030-native-out/` and `evidence/txt030-native-out-hd/`.

## Open items (unchanged, separate authorisation)

TXT-031 export fidelity; TXT-032 lifecycle. Native GUI session needs
libclang + frontend regen in an environment/session authorised for it.
B1, B2 (app surface), N1 stroke layering remain open.
