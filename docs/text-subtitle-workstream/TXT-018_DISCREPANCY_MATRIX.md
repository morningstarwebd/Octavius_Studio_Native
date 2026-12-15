# TXT-018 — Master discrepancy matrix (re-verified at identity bd94dec79da9)

Protocol: `TXT-018_PROTOCOL.md`. Dimensions kept separate; source-level
findings never promoted. Evidence files in `evidence/TXT-018-*` (index:
`TXT-018_EVIDENCE_INDEX.md`). Prior-identity evidence is labelled as such and
never merged into campaign-identity verdicts.

## D1–D15 re-verdicts

| # | Defect | Source | Unit | Contract/Golden | Integration | Browser | Native | Visual/Pixel | Export | Perf |
|---|---|---|---|---|---|---|---|---|---|---|
| D1 per-layer enabled | PARTIAL (legacy boxShadow unchecked `builder.rs:741-752`) | PASS (txt013×10) | PASS | PASS (IR) | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED | n/a |
| D2 TS stroke single-slot | FAIL (proven `part_01.ts:288-310` break-first + single slot; also dock/tiles/clip-compat) | PASS pin behaviour (`preview-style-parity` outline-only test) | n/a | FAIL divergence vs Rust all-layers (source-proven both sides) | FAIL (resolver computed) | NOT TESTED | NOT TESTED | NOT TESTED | n/a |
| D3 glow split | FIXED source (TXT-017; spot-confirmed) | PASS 7/7 TS + txt017×3 | PASS 62/62 | PASS IR | PASS dock+cards pixels at TXT-017 identity (prior-identity evidence `850e3a72939a`, source-identical app); campaign identity: NOT re-captured | NOT TESTED | NOT TESTED (campaign) | NOT TESTED | n/a |
| D4 padding | FIXED source TXT-016 | PASS | PASS (52-sample diff proven TXT-016) | PASS | PARTIAL (dock computed fs only in campaign probe) | NOT TESTED | NOT TESTED | NOT TESTED | n/a |
| D5 align/wrap | FAIL (Rust justify→center builder.rs:184-191; caption no width-wrap; dock wrap-by-panel; per-word align unplaced Rust) | PARTIAL | PASS goldens (settled corpus aligns implicitly) | n/a | PARTIAL (dock justify/space-between source; not browser-exercised) | NOT TESTED | NOT TESTED | NOT TESTED | n/a |
| D6 wordSpacing | FAIL (dock binary 0/2px `caption-preview.tsx:62-63,500`; per-word unconsumed both sides) | FAIL pinned absence | PASS (corpus doesn't assert effect) | n/a | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED | n/a |
| D7 wordBehavior modes | FAIL (breakMode/isolatePower/balance/breakRowScale: no reader TS or Rust; layoutMode:"break" implemented Rust builder.rs:132-151 only) | FAIL | PASS (goldens don't exercise) | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED | n/a |
| D8 dock double padding | FAIL source (spread retains resolver padding `caption-preview.tsx:454-456`) | NOT TESTED (no unit pin) | n/a | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED | n/a |
| D9 fonts | FAIL (see TXT-018_FONT_PARITY.md) | FAIL (string-only tests) | PARTIAL (name parity only) | FAIL transport (fontUrl dead in IR) | PARTIAL (Inter regular browser case only) | NOT TESTED | NOT TESTED | PARTIAL (export rasterizes fallback/Inter-capable faces; identity unproven) | n/a |
| D10 animation | FAIL (see TXT-018_ANIMATION_PARITY.md; routing qualifier + double-apply new-proven) | PARTIAL (gallery names) / FAIL corpus TS | PASS settled goldens (blind spot D14) | FAIL routing (source) | PARTIAL (8/12 cards move in browser; corpus static TS; dock static) | NOT TESTED | NOT TESTED (tiles PARTIAL) | PARTIAL (frames differ in export fixture 1372px; fidelity NOT TESTED) | n/a |
| D11 frame params | PARTIAL (daemon rational PASS; WS adapter rounds `part_02.ts:347`; evaluate_scene measurer None; engine fps:u32) | PASS snapshot rational tests | PASS | PARTIAL | NOT TESTED | NOT TESTED | PARTIAL (daemon path exercised; WS path not) | n/a |
| D12 thumbnails | FAIL source (canvas hardcoded words/boxOpacity/stroke×100/glow-overwrite/shorthand-only `preset-gallery-panel.tsx:129-270`; R5/R6 constants) | FAIL | n/a | NOT TESTED | NOT TESTED campaign-identity (no preset-gallery capture taken) | NOT TESTED | NOT TESTED | NOT TESTED | n/a |
| D13 legacy stroke append | FAIL Rust (`builder.rs:676-695` unconditional, spot-verified); TS PARTLY (else-if + neutralising writers; header/factory live exceptions spot-verified header.tsx:312-316) | PARTIAL | PASS | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED | n/a |
| D14 golden blind spot | FAIL evidence gap (1000/1900ms settled; animOutput identity) | n/a | FAIL (by construction) | PARTIAL (mid-anim unit tests Rust exist) | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED | n/a |
| D15 gradients | FAIL source (CSS angle vs Rust (sin,−cos)/(cos,sin); opacity ignored TS+IR; glyph-centre sampling degraded) | PARTIAL | PARTIAL (goldens settled colours only) | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED | n/a |

## New findings at campaign identity (not in TXT-011)

| ID | Finding | Class | Evidence |
|---|---|---|---|
| N1 (A1) | clip-compat destructive collapse: horizontal-bar stroke/shadow edit rewrites kind as single layer from layers[0], deleting other layers | Source FAIL (data-loss class) | Audit A `clip-compat.ts:92,113,182-184` |
| N2 (A2) | LayoutSection overwrites wordBehavior.mode from layoutMode, destroying template modes | Source FAIL | `layout-section.tsx:48-50` |
| N3 (A4) | Batch effects routing: multi-key patch applies effects globally (no perWordKeys entry) | Source FAIL | `subtitle-edit-panel.tsx:157-229` |
| N4 (A7+D13) | Header auto-caption shorthand effects TS-invisible (glow/stroke lost in TS, EffectsSection empty) | Source FAIL (spot-verified) | `header.tsx:312-316` |
| N5 (C) | Rust applier-routing bypass: corpus animations in gallery shape → STATIC; template evaluator unreachable for preset-applied clips | Source FAIL; pixel impact NOT TESTED | Audit C §4.1; `builder.rs:713-716` |
| N6 (B/C) | Gallery double-application structural (anim_* × dynamic, no dedup; per-word twice for listed words) | Source FAIL (spot-verified `pipeline.rs:157,190-192`); pixel impact NOT TESTED | Audit B §5 D10, C §4.1 |
| N7 (D) | Font lookup "normal"≠"regular" step-1 miss; oblique dead-end; closest-weight style-blind; ExtraBold inference order bug | Source FAIL ×4 | Audit D §4.2 |
| N8 (D) | Snapshot fonts[] rebuild: regular-bytes-as-Bold possible; stale fontUrl retention; derived-URL guessing; top-level-only scan | Source FAIL | Audit D §2.2 |
| N9 (cert) | Certification fixture/manifest hash drift COMMITTED (project.snapshot.json 1e6077… vs manifest 0f01c8…); clean tree | Contract FAIL | `TXT-018-certification.log`, git log 82784e148 |
| N10 (TS suite) | 4 deterministic unit FAILs: color-matte×2 (color undefined), K1 mirror count 6≠5, drag literal expectation stale (wiring intact via DI `timeline-drag-session.ts:124,151`) | Unit FAIL ×4 (1 stale-test proven; 3 characterisation pending) | `TXT-018-ts-full.log` 4012/4016, `TXT-018-ts-rerun3-failures.txt` |
| N11 (A3/A5/A9/A10/A12/A13) | Dock first-word overlay-as-global; duplicate opacity owners; caption-review legacy-only; NaN paths; BackgroundSection word-mode reset inconsistency; shallow snapshot copy (impact hypothesis) | Source FAIL (A13 impact NOT TESTED) | Audit A |
| N12 (C) | TS variableMotion endpoint overshoot (vt(1)>1) vs Rust guards; SoftFocus canonical collapse to fade-in | Source FAIL | Audit C §2.1/§4.3 |
| N13 (B) | `caption_group_box_for` no container fallback (usage H2 unverified); validate_text_render_ir gating untraced (H3); GPU SSAA dims inconsistency (H4) | Source PARTIAL/HYPOTHESIS | Audit B §5/H1-H4 |

## Dimension summary (campaign identity only)
- Source: FAIL items D2,D5,D6,D7,D8,D9,D10,D12,D15 + N1–N8,N11,N12. D1/D11/D13 PARTIAL. D3/D4 fixed.
- Unit: TS core FAIL (4/4016, none text-specific); Rust evaluation PASS 381+110.
- Contract/Golden: PASS 62/62 unchanged fixtures; certification FAIL (N9).
- Integration (full pipeline): PARTIAL — daemon export path PASS run; preview branch NOT TESTED.
- Browser runtime: PARTIAL — selection/multi/persistence PASS; preset-apply/edit-write NOT TESTED; animation 8/12 demonstrated.
- Native runtime: NOT TESTED (display-blocked, proven Audit E).
- Visual/pixel: PARTIAL (dock/cards/font-corpus settled only; preset gallery + player NOT TESTED campaign identity).
- Export: PARTIAL — real MP4 production PASS (incl. text raster + motion frames); fidelity-vs-preview NOT TESTED; certification FAIL.
- Performance: PARTIAL (lab numbers + 120-clip load; no systematic export benchmark).

**System verdict: NOT COMPLETE / NOT QUALIFIED.** No dimension beyond unit/contract is fully PASS, and source-level FAILs remain open by design of this audit-only campaign. Corrections require separate authorisation per `TXT-018_BACKLOG.md`.

## Addenda (post-campaign corrections)

### TXT-019 (N1) — implemented
Horizontal-bar stroke/shadow patches preserve all layers
(`clip-compat.ts` copy-edit of layers[0]); red-first 7 fail → 11/11 pass;
browser stroke-edit + persistence proven; shadow unit-only.
See `TXT-019_N1_CORRECTION.md`. Runtime PARTIAL, visual not_verified.

### TXT-020 (N4) — implemented
Header auto-caption writer now emits canonical layered glow/stroke +
`details.blur` scalar + legacy neutralisers via
`captions/auto-caption-effects.ts` (authored numbers verbatim; stroke
0.06 now consistent preview/export — intent question recorded, not
guessed). Readers untouched; saved shorthand clips unchanged (no
migration). Generation path NOT TESTED (needs native ASR); dock
preview evaluation of canonical shape proven in browser.
See `TXT-020_N4_CORRECTION.md`. N5/N9/D13/factory untouched; certification
FAIL (N9) still open; native/export fidelity still NOT TESTED.

### TXT-021 (N5) — investigation complete, correction NOT implemented
Routing bypass proven + RED-reproduced: applier-shaped corpus animations
(8 of 10 used names) evaluate STATIC in Rust because gallery precedence
(`builder.rs:713-716`) + alias absence (`styles.rs:33-71`) bypass the
template evaluator; legacy-shaped control animates, gallery fadeIn
applier control animates. Full suite 385 pass / 1 intentional RED.
Proposed correction (Option A: resolvability precedence) documented,
awaiting separate authorisation. See `TXT-021_N5_INVESTIGATION.md`.

### TXT-022 (N5 implementation) — implemented; golden decision amended-stop
Option A routing correction implemented (builder.rs resolvability
fallback); unit matrix green (391+110), txt021 repro PASS. Golden gate
39/62: 69 boundary opacity values (23× sample0×3) spec-encoded the bug.
Controlled regen attempted under Option A authorisation: strict proof
found 60× `1→0` + 9× `1→0.3` (karaoke floor templates 13/24/25) —
literal boundary exceeded → STOPPED, spec restored byte-identical,
gate red preserved. Amended boundary then approved (60×1→0 + 9×1.0→0.3
karaoke floor templates 13/24/25): Rust-only regen executed, strict
proof PASS (69 values, float repr preserved, no other fields/files),
golden 62/62 restored. TXT-022 CLOSED under amended Option A.
See `TXT-022_N5_CORRECTION.md`.

### TXT-023 (N6) — investigation complete, correction NOT implemented
Both producers traced into renderer fold; runtime-characterized per
shape (7/7 pins). Double-fold proven for gallery-resolvable whole-text,
per-word-targeted (listed words), both-shape resolvable, and flip opacity;
corpus-fallback post-TXT-022 is single-effective (template × identity
dynamic — TXT-022 changed no double-fold exposure); legacy single;
typewriter dynamic-only cuts. Pixel impact NOT TESTED. Proposed
single-producer gate at clip_eval seat (shared resolvability helper;
typewriter/flip channel-gap exceptions) documented, awaiting separate
authorisation. See `TXT-023_N6_INVESTIGATION.md`.

### TXT-024 (N6) — implemented
Single-producer gate: shared `gallery_route` helper (animation_eval);
builder consumes route (TXT-022 behaviour preserved); clip_eval skips
`evaluate_dynamic` only on GallerySkipDynamic; typewriter/flip
exceptions keep Producer B. Red-first gate+pixel tests green
(10/10), full suite 408+110, golden 62/62 unchanged, typography_e2e
L2 expectation updated to single-producer semantics. Pixel impact
measured at harness level (gated == single-producer render).
See `TXT-024_N6_CORRECTION.md`.

### TXT-025 (N9) — certification recovered
Provenance: manifest internally consistent with committed files; drift
was produced-vs-committed (snapshot schema fields since Sep 2026 +
engine/TXT-024 semantics in animated frames) plus stale L2 dynamic
assertions vs TXT-024 gate. Corrected test logic + regenerated fixture
set under full backup with attributed diff (frame-000 byte-identical;
changes confined to title bbox; mp4 streams/duration identical).
Certification verify PASS (9 artifacts). Contract-level closure only.
See `TXT-025_N9_RECOVERY.md`.

### TXT-026 (saved-shorthand migration) — investigation complete, NOT implemented
Formats F1–F7 inventoried; consumer map shows F1 shorthand glow lost on
all surfaces + clip-compat bar divergence (width 0 vs resolver legacy 2px).
Mappings established for glow radius→blur (template-apply + Rust legacy
slot), blur amount→details.blur, legacy singles, borderWidth px. STOP
items: stroke width<1 fraction base for saved clips (template convention
exists, base after fontSize edits ambiguous; TXT-020 writer emits raw
0.06px — entanglement flagged), plain-domain legacy-glow intensity/spread
normalisation, D13 both-present neutralisation behaviour change.
Recommended strategy: load-time merge migration + writer fixes (separate).
See `TXT-026_MIGRATION_INVESTIGATION.md`.

### TXT-027 (migration semantics) — decision specification complete, rulings PENDING
Four decisions formalised (`TXT-027_DECISIONS.md`): D1 fractional stroke
(recommend current-fontSize rule; PENDING), D2 per-word glow radius
(recommend preserve; user-stated default, awaiting confirmation),
D3 D13 both-present (investigator recommends neutralise — conflicts with
user-stated preserve default; explicit ruling required), D4 TXT-020 writer
(recommend generation-time px conversion 1.92px; PENDING). No source
changes. TXT-028 test plan written, sized to recommendations.

### TXT-028 (migration implementation) — implemented under D1–D4 rulings
Load-time merge migration in editor-storage (new pure module; marker
idempotence; unknown-field/order/enabled preservation; F4/per-word/animation
untouched per D2), writer fixes (header fraction conversion 1.92px;
factory+transcribe canonical stroke). Panel-min check scoped D1 fraction
rule to shorthand + TXT-020 signature. Red-first 15-test suite green;
browser load→autosave migration proven. Golden/certification untouched.
See `TXT-028_MIGRATION_IMPLEMENTATION.md`.

### TXT-029 (browser rendering qualification) — qualification complete, PARTIAL
CDP probes at frozen build `pV_xUTIB_ZIUWzPg3GrrM` vs independently computed
expected values: migrated dock computed EXACT (glow 14/5.6 `rgb(160,216,62)`,
stroke 1.92px); bar stroke edit 1.92→6 persisted; reopen ×2 semantically
stable (marker idempotent); typography grid computed EXACT (shadow
2/3/4 rgba(0,0,0,0.5), glow 12/4.8 rgba(0,255,0,0.8), stroke first-layer 3px
per known D2); preset read-back `softFocus`/`animDurationMs:400`. NOT
DRIVEN: fontSize `+` and fill-hex edits (harness control-discovery/selection
failures across 3 probes; retries byte-identical unselected captures).
Browser monitor renders no caption text at mid-clip playhead (106 non-black
px) — monitor NOT TESTED, dock preview is the browser surface. Mid-slice
external edits to 5 menu files (non-TXT-029) broke freeze verification;
subtitle sources untouched, served build predates them, attributed at close.
Dimensions: source/unit/contract/integration PASS; browser runtime PARTIAL;
visual PARTIAL (agent-inspected only); native/export/performance NOT TESTED.
See `TXT-029_BROWSER_QUALIFICATION.md`.

### TXT-030 (native qualification) — PARTIAL, GUI leg blocked
Rust library preview-render (`render_monitor`, probe crate in tools/) at
480×270 + 1920×1080 vs TXT-029 browser evidence at identical effect values:
F1 static identical in-window, empty after window; softFocus ink ramp
0→104→199→399 (HD) settling to static checksum at t=400 (B5 native side
resolved; browser motion still NOT TESTED). Active-word core renders
`#A0D83E` timed vs browser dock white base (N2 semantics). Grid: red core
exact, dim green glow present, yellow last-layer stroke visible, blue
first-layer stroke 0 px at any threshold (N1 browser≠native, D2 family).
Tauri app session NOT TESTED: shell build fails on missing libclang
(whisper-rs-sys bindgen; feature hardcoded); embedded `out/` frontend also
predates TXT-028. B1/B2-app-surface remain open; B3 freeze exception
recurred (20 external files, no Rust engine/export sources). Dimensions:
source/unit/contract PASS; integration/native PARTIAL; browser carried
PARTIAL; visual PARTIAL; export/performance NOT TESTED.
See `TXT-030_NATIVE_QUALIFICATION.md`.

### TXT-031 (export fidelity) — PARTIAL (N1)
Actual `run_export_job` exports (probe harness, no pipeline edits) at
640×360@30/150f: containers exact (h264, 5.000 s; audio variant +AAC stereo
48 kHz 4.967 s, volumedetect mean −21.1/max −17.8 dB, integral). Decoded
frames: F1 static encode-stable (0px diffs in-window), active-colour core
95px + glow halo; softFocus ink ramp 0→137→287→572 settling at t=400 to a
frame **0px-different** from the static export (B5 export side resolved).
Grid: red core exact, green glow present, yellow stroke 57px, **blue
first-layer stroke 0px** — deviates from `CONTRACT.md:46` first-layer
contract (N1 confirmed on export surface; export dimension PARTIAL).
Export matches native library structure, not browser dock (N2). Dimensions:
source/unit/contract/integration PASS; browser/native/visual PARTIAL
(carried/agent-inspected); export PARTIAL (N1); performance NOT TESTED.
See `TXT-031_EXPORT_FIDELITY.md`.

### TXT-032A (N1 investigation) — root cause proven, no implementation
Sequential authored-order paint in `word_run.rs:399-415` occludes any stroke
layer followed by a wider/equal one. Discriminator: desc fixture
`[yellow6, blue3]` shows BOTH rings (blue 31px + yellow 39px) vs asc blue
0px — refutes first-only and last-only selection; IR preserves authored
order (dumped). Browser = first-eligible single CSS slot (TS test 3/3
pins it); canonical slot = `layers.first()` (`word_resolve.rs:519`,
disabled-first nuance noted). Correction options: A width-descending paint
(recommended if all-layer semantics intended; preserves TXT-013 retention),
B reverse-authored (rejected), C first-only IR (needs product ruling;
breaks TXT-013 design). Decision + implementation need separate
authorisation. **Product ruling recorded: Option A (width-descending paint,
all distinct-width layers visible) approved; implementation not yet
authorised.** See `TXT-032A_N1_INVESTIGATION.md`.

### TXT-032B (Option A implementation) — N1 corrected on native+export
Stable descending-width sort at painter selection (`sort_strokes_for_paint`
in `word_run.rs`, called from `pipeline.rs` + `layout.rs` selections; ties
keep authored order, documented). Red-first 3/6 failing pre-fix → 6/6
green; full ner-evaluation 414 lib PASS incl. TXT-013/022/024 groups;
golden + certification byte-for-byte PASS, hashes unchanged. Pixels:
native HD asc==desc byte-identical (blue 31, yellow 39); export asc==desc
identical MP4s (blue 16, yellow 13 decoded). Browser single-slot unchanged
(carried PARTIAL). See `TXT-032B_IMPLEMENTATION.md`.

### TXT-032C (browser parity investigation) — cause proven, no implementation
CSS `-webkit-text-stroke` single slot forces first-eligible selection in
both browser resolvers (`caption-preview.tsx:350`, `part_01.ts:288`;
acknowledged degradation in-source). Variant matrix proven by unit tests
(12/12) + CDP dock computed styles (asc blue3 / desc yellow6 / equal
first-authored / disabled-skip / border-only / both-present-canonical-wins
vs Rust border-appended-paints divergence; equal-width tie winner opposite
to Option A). Recommended correction (future TXT-032D, separate
authorisation): layered spans generalising the existing outline wrapper,
render-only, shared desc-width resolver; text-shadow/SVG variants rejected.
See `TXT-032C_BROWSER_PARITY_INVESTIGATION.md`.

### TXT-032D (browser correction, D1–D3) — implemented, browser N1 corrected
Shared resolver `resolveStrokePaintLayers` (all eligible, width-descending
stable, border included D2) + layered-span copies in dock and both
animation cards; D3 first-eligible `readStroke`/`textStrokePatch` (Rust
slot untouched). Red-first 12 fail → TS 64/64, tsc clean; golden +
certification PASS unchanged. CDP rebuilt build: asc≡desc identical dock
screenshots (blue+yellow rings), equal/border variants correct, selection
intact all variants, +4 DOM nodes multi-layer. Browser dim PASS
(dock/cards; monitor B2 carried). See `TXT-032D_IMPLEMENTATION.md`.

### TXT-032E (final lifecycle qualification) — closed with qualifications
Independent re-inspection of raw artifacts: asc≡desc identical on native
(post-fix SHA = pre-fix desc), export (identical MP4 SHA), dock
(identical screenshot SHA); pre-fix asc blue=0 preserved on all surfaces.
Performance (component-level, same build): DOM +49 nodes N1→N5 over
8 words, heap/reflow/anim-frame indistinguishable (6.9ms median N2=N5);
app-level temporal before/after NOT REPRODUCIBLE (pre-032D build
artifact overwritten). Requirement reconciliation: implementation PASS
(native/export/dock), cards/equal-tie/visual/performance PARTIAL,
B1 NOT TESTED, B2 carried, N2 unclassified, Tauri GUI NOT TESTED; no
workstream certification claimed. Mid-slice user-directed bottom-bar
panel removal attributed. See `TXT-032E_FINAL_LIFECYCLE_QUALIFICATION.md`.
