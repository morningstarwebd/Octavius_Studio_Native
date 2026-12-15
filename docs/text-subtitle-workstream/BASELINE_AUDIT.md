# Text & Subtitle — Post-Cleanup Baseline Audit

Date: 2026-12-14
Scope: read-only audit after disk cleanup, before TXT-011. No application
source was modified, no builds were run, no dependencies installed, no
configuration changed, and no mutating Git operations were performed
(HEAD/branch/status read via read-only queries for §1 only).
Identity verification via `tools/text-subtitle-qc/text_qc.py verify-build-id`
(read-only) — see §2.1.

## 1. Repository and environment

| Item | Observed |
|---|---|
| Repository path | `D:\Octavius_Studio_Native` |
| HEAD | `1b45ba323787fa8beaf7aa337e97a1b06266a785` (unchanged from recorded baseline) |
| Branch | `rename/catalogue-rebrand` |
| Working tree | 57 porcelain entries (uncommitted workstream changes; information only) |
| Disk C: | 23.31 GB free / 159.19 GB |
| Disk D: (repo) | 62.99 GB free / 292.97 GB |
| Node | v24.12.0 |
| Rust / Cargo | rustc 1.97.1 (8bab26f4f 2026-07-14) / cargo 1.97.1 (c980f4866 2026-06-30) |
| Python | 3.12.10 (per build-identity.json) |
| `apps/editor-ui/node_modules` | present |
| `rust/engine/target` | present (~1.19 GB) |
| `rust/export/target` | absent |
| Root `target` | absent |
| Next.js `.next/BUILD_ID` on disk | **absent — `apps/editor-ui/.next` does not exist** (removed by cleanup; see §3) |

## 2. Previous Text & Subtitle work

### 2.1 Identity — recorded values confirmed; live verification incomplete

Recorded identity (`docs/text-subtitle-workstream/build-identity.json`,
generated 2026-12-13T20:08:53Z):

- shortId `428f35f24356`, identitySha256 `428f35f243561e08cf910922beb13096050c2fc3e90b574a831796554aef2235`
- `nextBuildId` `NWrjxs4iF4HplTc5U_sSW`, HEAD `1b45ba323787fa8beaf7aa337e97a1b06266a785`, fileCount 57

Expected values from the pre-audit report therefore **match the recorded
identity exactly**. Live re-verification (`verify-build-id`) reports:

```
BUILD IDENTITY MISMATCH — source moved since freeze:
  Next BUILD_ID moved: NWrjxs4iF4HplTc5U_sSW -> None (rebuild required; a rebuild of identical source may still change BUILD_ID)
RESULT: FAIL
```

No covered source-file diffs are reported — the 57 covered source files are
unchanged; the failure is solely the missing `.next/BUILD_ID`. Conclusion:
**source state matches identity `428f35f24356`; full identity cannot be
re-verified until a rebuild mints a BUILD_ID** (a rebuild of identical source
may still change BUILD_ID, in which case a new identity must be recorded at
TXT-011 intake — do not reuse `428f35f24356` for new captures without that
check).

### 2.2 Ledger, report, contracts

- `docs/text-subtitle-workstream/ledger.jsonl`: **91 entries** (append-only;
  per-slice counts TXT-000:1, TXT-001:16, TXT-002:10, TXT-003:7, TXT-004:8,
  TXT-005:7, TXT-006:10, TXT-007:9, TXT-008:9, TXT-009:9, TXT-010:5).
- `docs/text-subtitle-workstream/TRACK_REPORT.md`: present, regenerated at 91
  entries. Dimensions (latest per dimension): TXT-000 closed (all pass);
  TXT-001…TXT-010 `source/unit/contract=pass`, `runtime=partial`,
  `visual=not_verified`, none closed. No unresolved failures recorded.
- Contracts live at **`tools/text-subtitle-qc/contracts.json`** (11 slices:
  TXT-000 `done`, TXT-001…TXT-010 `implemented`). Note:
  `docs/text-subtitle-workstream/contracts.json` does **not** exist — the
  audit request's path for contracts was incorrect; no action needed.
- Workstream dir also contains `BUILD_IDENTITY.md`, `dead-component-audit.json/.md`,
  `DIFF_REVIEW.md`, `QUALIFICATION_CHECKLIST.md`, and `evidence/` (79 PNGs).

### 2.3 Presets and golden fixtures

- TS preset definitions: `apps/editor-ui/src/features/editor/data/caption-templates.ts`
  — 31 template IDs (`ocx-cap-*`/`ocx-txt-*`), including
  `ocx-cap-bodoni-radiance` (line 12).
- Canonical spec fixture: `specs/canonical-text-schema/caption-template-suite.json`
  — `templateCount: 31`; template IDs are **order-equal** to the TS list
  (spec-only: none; TS-only: none); Bodoni present in both.
- Golden samples: all 31 templates carry samples — 62 total (1000 ms / 1900 ms
  per template). The snapshot **is** the spec JSON (no separate snapshot file).
- Rust golden gate: `rust/export/tests/tests/caption_template_suite_resolves.rs`
  loads the spec via `CARGO_MANIFEST_DIR` ancestors (nth(3) = repo root),
  runs templates through the Rust export pipeline, compares field-by-field;
  missing snapshot hard-fails (TXT-006); regeneration via
  `CAPTION_SUITE_WRITE=1` after TS `--refresh`
  (`tools/text-subtitle-qc/generate-template-spec.ts`).

### 2.4 Renderer / export implementations

See §4 (data-flow map).

## 3. Evidence preservation

### 3.1 What survived cleanup

- **All 79 evidence PNGs present** in `docs/text-subtitle-workstream/evidence/`
  (full SHA-256 manifest in Appendix A). The 15 hashes cross-checked against
  hashes recorded in prior reports (TXT-002 da3f73f9d01f set, TXT-007 set,
  TXT-008/TXT-002 428f35f24356 set) **all match recomputation**.
- Golden fixtures intact (§2.3): spec parses, 31 templates, 62 samples,
  TS↔spec ID parity exact.
- Test files intact (existence verified; not executed under audit rules),
  including slice suites `text-canonical-writers`, `caption-text`,
  `caption-preset-plan`, `clip-selection-modifier`, `clip-selection`,
  `horizontal-bar-mount`, `layout-trackitem-selection`,
  `caption-template-layers`, `text-template-contract`.
- `node_modules` and `rust/engine/target` survived.

### 3.2 What cleanup removed

- `apps/editor-ui/.next` (entire production build output incl. BUILD_ID) —
  identity `428f35f24356` can no longer be live-verified (§2.1). Rebuild
  required before any new GUI qualification; expect possibly a new BUILD_ID.
- Temp harness under `C:\Users\jishu\AppData\Local\Temp\opencode`: CDP qual
  scripts, logs, Next server logs, and `fixture_project.json` (seeded test
  project; regenerable from the app). Two stale Edge profiles remain there.
  These were disposable tooling, not repository evidence. (Separately, during
  the TXT-008 session ~7 GB of accumulated Edge profiles were deleted by the
  operator to recover a full disk; no evidence lived in profiles.)

### 3.3 Missing evidence (never existed or unavailable — not recreated)

1. Player (Program Monitor) render captures — unavailable in web build
   (“Preview is available in the desktop app”).
2. Exported-frame / MP4 evidence — native runtime required in web build;
   Rust golden numeric evidence (62 samples) exists instead.
3. Successful physical-pointer TXT-008 captures — attempts documented;
   captures show unchanged selection (zero-event delivery, §TXT-008 records).
4. Independent visual-inspection verdicts — `visual=not_verified` for
   TXT-001…TXT-010; PNGs await evaluator inspection.
5. Tauri/native-runtime captures — never run in this workstream.
6. Current `BUILD_ID` / `.next` artifacts — removed by cleanup (§3.2).
7. TXT-007 “renders at 80%” visual and TXT-002-Q2/Q3 player+export legs —
   only persisted-state / panel-display evidence exists (web build limits).

## 4. Rendering architecture inventory

### 4.1 Data flow (preset → pixels → MP4)

```
Preset definition
  apps/editor-ui/src/features/editor/data/caption-templates.ts  (31 caption templates)
  apps/editor-ui/src/features/editor/data/caption-template-types.ts (CaptionTemplate types)
  apps/editor-ui/src/features/editor/control-item/floating-controls/text-preset-picker.tsx
      (separate TEXT_PRESETS x14 for text clips — not part of the 31)
        |
Preset application
  apps/editor-ui/src/features/editor/data/caption-template-apply.ts
      buildTemplateDetailsPatch (:28) / applyCaptionTemplate (:320, stamps appliedTemplateId)
  text-preset-picker.tsx applyPreset (:149, separate legacy-shaped applier)
        |
Canonical caption/text properties  (clip.details bag)
  typography + colors + effects.{shadow,glow,stroke,outline}.layers[]
  + boxBackgroundEnabled/boxColor/boxOpacity/boxRadius/boxPadding*
  + animations{in,out,loop} + animDurationMs + perWordStaggerMs + word* maps
  Builders/readers: control-item/clip-compat.ts
      (textBackgroundPatch :159, textStrokePatch :174, textShadowPatch :194,
       readStroke/readShadow legacy fallback, clipToText/CaptionProperties)
        |
Preview rendering (see 4.2)          Native rendering (see 4.4)
  TS DOM/CSS + Canvas2D tiles          Rust evaluation + CPU glyph raster (ab_glyph)
  Program Monitor = native surface     wgpu frame graph around it
        |                                    |
        +---------- Export rendering --------+
        rust/export/crates/runtime/src/pipeline.rs
          evaluate -> render -> ffmpeg libx264 (default) / native-h264 (opt-in)
        |
Final MP4 (H.264/AAC via muxer)
```

Cross-language contract is the canonical details bag plus
`specs/canonical-text-schema/` (`canonical.schema.json`, `CONTRACT.md`,
`caption-template-suite.json` golden fixture, 62 samples). The TS canonical
evaluator was retired to Rust (`tools/text-subtitle-qc/generate-template-spec.ts`);
goldens are regenerated by the Rust pipeline itself
(`CAPTION_SUITE_WRITE=1`, TXT-006 sequence). No TS↔Rust code is shared for
text styling: TS generates details, Rust consumes them.

### 4.2 Preview rendering implementations (all found)

| Surface | Implementation |
|---|---|
| Dock mini-preview (captions) | DOM/CSS — `panels/caption-preview.tsx` `CaptionPreview` (spans, `calculateTextStyles`, `buildCaptionBoxStyle`, `WebkitTextStroke` + paintOrder, per-word shadow maps) |
| Text-clip dock mini-preview | **NOT FOUND** (no equivalent component) |
| Program Monitor | **Native only** — `scene/native-preview-surface.tsx` WebGPU canvas presenting Rust frames; outside Tauri shell state is `no-shell` (black monitor in web build). No live TS DOM text renderer under `player/` (`caption-word-renderer.tsx` exists only in comments). Legacy TS resolver `player/styles/part_01.ts calculateTextStyles` is consumed only by dock preview + animation cards |
| Animation gallery cards | DOM/CSS + RAF — `panels/utils/animation-preview-style.ts` (`buildAnimPreviewTextStyle`, `resolveAnimPreviewWords`) shared by two duplicated card components (`panels/animation-gallery-panel/part_01.tsx AnimCard`, `panels/components/animations-section/part_01.tsx TextAnimCard`), RAF `computeFrameBasedStyle` per word |
| Preset gallery thumbnails | **Three separate renderers:** Canvas2D (`panels/preset-gallery-panel.tsx PresetCard`, hardcoded “Your Text Here”), DOM caption tiles (`floating-controls/caption-preset-picker.tsx`), DOM text tiles (`floating-controls/text-preset-picker.tsx`, `panels/components/presets-section.tsx`) |

### 4.3 Export rendering implementations

- Web block: `native-export-setup-modal.tsx:224/254` (“Native Export is
  currently under development.” / “The native runtime is required for
  export.”), gated by `native-export/config.ts` `installersAvailable: false`.
- Implementation: `rust/export/crates/runtime/src/pipeline.rs` — frame loop
  evaluate → render → encode (`EvaluationEngine::evaluate` +
  `RenderPipeline::render_frame_timed`).
- Default encoder: ffmpeg CLI `libx264`, raw RGBA piped by
  `crates/muxer` (`mux_streaming`; H.264/AAC/MP4 default profile).
- Opt-in: `config.video.backend == "native-h264"` → pure-Rust `ner-h264enc`
  (`crates/h264-backend`) packetised, muxed with ffmpeg `-c:v copy`.

### 4.4 Rust vs TypeScript responsibilities

**Rust (native preview ≡ export — shared implementation):**

- `rust/engine/crates/octavius-playback` monitor: `render_monitor →
  project_to_state → EvaluationEngine::evaluate → TimelineRenderer::render_frame`.
- `rust/export/` workspace (packages `ner-*`): `evaluation` (details parsing,
  canonical IR, layout, animation, **CPU glyph rasterizer** via `ab_glyph`),
  `renderer` (CPU+wgpu frame pipeline; `render_text_clip` delegates to
  evaluation), `snapshot`/`protocol` (project/snapshot model), `effects`,
  `color`, `decoder`, `encoder`, `muxer`, `runtime`, `h264enc`/`h264-backend`.
- Single details reader: `evaluation/src/text_render_ir/builder.rs
  build_text_render_ir` (declared “SINGLE reader of clip.details”);
  per-word maps in `typography_eval/*`.
- Fonts: `ab_glyph` (`FontStore`, bundled Inter fallback); shared font-store
  builder in `renderer/src/fonts.rs` explicitly “used by BOTH export
  pipeline and native preview player”. No `fontdue`/`rusttype`/`cosmic-text`/`swash`.
- `octavius-captions` is the ASR pipeline, not a renderer; `octavius-core`
  holds model + template data ports only.

**TypeScript:**

- Owns preset definitions, preset application, canonical writers/readers,
  dock/gallery previews, animation card previews, and the TS→Rust snapshot
  boundary (`render/export/types.ts ExportSnapshot`, `snapshot.ts`).
- MIRRORED (not shared) styling formulas in `player/styles/*` and
  `panels/caption-preview.tsx` — constants differ (see §4.6). Comments in
  both files acknowledge the mirroring burden vs native.

### 4.5 SceneIR / intermediate representation

- **`SceneIR` NOT FOUND** in `apps/editor-ui/src` or `rust/export`
  (only a historical hit in `rust/engine/docs/native/MIGRATION_GRAPH_RAW.json`).
- TS→Rust boundary is an untyped details bag inside a snapshot:
  TS `ExportSnapshot/ExportClip` → Rust `ner-protocol ExportSnapshot` →
  `ner-snapshot ProjectState`, `Clip { details: HashMap<String,Value> }`.
- Inside Rust there is a text IR: `TextRenderIR`
  (`evaluation/src/text_render_ir/types.rs`) — font/fill/stroke/shadow/glow/
  box/transform/words + layered effect lists — mapped to `TypographyStyle` →
  `EvaluatedTypography`. Golden tests compare `CanonicalTextFrame`
  (`evaluation/src/canonical.rs`) via `tests/common/canonical.rs`.

### 4.6 Effect-layer compositing order

- **TS preview (player resolver):** shadow layers → glow layers (two passes
  `r`, `r*0.5`) as CSS `textShadow`; **single-slot stroke** (first enabled
  stroke layer, else first outline) with `paintOrder:"stroke fill"` — code
  comment flags degraded vs native multi-layer. Dock preview duplicates
  with different glow math (clamped `min(blur,14)`, second pass `r*0.4`).
- **Rust (`text_renderer/word_run.rs`, documented bottom→top):** glow layers
  → glyph shadows → **all** stroke layers → **all** outline layers → fill/
  gradient; box/group background before all (`pipeline.rs`). Glow blur is
  gaussian `sigma=radius/2`.
- Consequence for TXT-011: preview/export divergence is structural today —
  TS first-layer-only stroke/outline and differing glow constants vs Rust
  all-layers compositing. Native preview and export share the Rust path, so
  they agree with each other; TS previews do not fully agree with either.

### 4.7 Animation timing evaluation

- TS gallery tiles: CSS keyframes (`player/animated/css-keyframes/gallery-keyframes.ts`,
  header states gallery-only) and frame-based `computeFrameBasedStyle`
  (`frame-based-style.ts`) driven by RAF in cards; preset canvas tiles have
  their own progress switch (`preset-gallery-panel.tsx:138-213`).
- Rust: `animation_eval/config.rs AnimationConfig::from_clip`
  (`animations.{in,out,loop}` + `animDurationMs` + `perWordStaggerMs`,
  precedence over legacy `animation/animationDuration`);
  `typography/animation/gallery.rs compute_frame_based_style` (Rust mirror)
  + `evaluate_dynamic`; golden resolver samples at 1000/1900 ms.

### 4.8 Shared vs merely similar — verdict

- **Native preview ≡ native export: shared implementation** (same
  evaluation → renderer → `render_text`, same font store). Parity between
  Program Monitor (in shell) and MP4 is therefore a property of the Rust
  pipeline + encoder, not of duplicated formulas.
- **TS preview vs Rust: duplicated formulas, golden spec as only contract.**
  Dock preview, player resolver, animation cards, and three thumbnail
  renderers each re-derive styling from the same details bag with differing
  constants (§4.6). This duplication is the central TXT-011 fidelity risk.
- NOT FOUND (explicit): `SceneIR` types; `caption-word-renderer.tsx` file;
  live TS DOM monitor renderer; `textGlowPatch` in `clip-compat.ts`;
  `fontdue`/`rusttype`/`cosmic-text`/`swash` deps; text-clip dock
  mini-preview; any separate export text rasterizer.

## 5. Blockers for TXT-011

1. **Rebuild + identity:** `.next` is gone. TXT-011 intake must run the
   production build and `build-id` protocol; if BUILD_ID changes, record a
   new identity and do not reuse `428f35f24356` for new captures.
2. **Native session required:** player + export parity legs (TXT-011 core
   objective) cannot be evidenced from the web build; a Tauri/native-runtime
   session on its own verified identity is required.
3. **Visual verdicts pending:** all TXT-001…TXT-010 visual dimensions are
   `not_verified`; evaluator inspection of the 79 captures (Appendix A) is
   outstanding and gates any closure claims.
4. **Physical-pointer leg (TXT-008/TXT-010):** OS-level clicks delivered zero
   page events in this environment (visible window); needs a physical session
   or explicit acceptance of CDP-pipeline evidence.
5. **TXT-001 spot re-verification recommended:** desktop multi-select was
   regressed between TXT-009 and TXT-010 (layout-sync wipe); confirm TXT-001
   Q3/Q6 behaviour on the rebuilt identity at TXT-011 intake.
6. **Disk discipline:** C: recovered to 23.31 GB free by cleanup, but Edge
   profile churn consumed ~7 GB within one workstream; TXT-011 GUI runs
   should budget and clean profiles. D: healthy at 62.99 GB free.
7. **Uncommitted tree:** 57 porcelain entries on `rename/catalogue-rebrand`;
   TXT-011 baseline should record a commit-or-carry decision (audit took no
   Git action).
8. **`rust/export/target` absent:** first Rust gate run under TXT-011 will
   rebuild export test artifacts (time/disk cost).

## Appendix A — Evidence SHA-256 manifest (recomputed 2026-12-14)

```
TXT-001-Q0-initial-c6242f90c6d5.png 2FC00CDE2B07DC8267A4D1920530B689083E04089D7552EF614A85083850FFB1
TXT-001-Q1-c6242f90c6d5.png 3C2CBEF76F1902D0B972140F9F21EEDD7416135F7811D27CB1CC677DB5312E85
TXT-001-Q1b-added-c6242f90c6d5.png 944EB0EE13C430764CE885013C0615C9724731786B82BF113ABA778C9BAD141D
TXT-001-Q1b-textclip-c6242f90c6d5.png DAF99810859D8D9B612367EFBC2C8FB0DA6BC7623665ABD0C034A86FEE87A365
TXT-001-Q1c-after-import-c6242f90c6d5.png B2E21E71750EBBEE8930BF4D15D0ECCA7E8032B8C2E3D11ED55D235354681081
TXT-001-Q1c-deselected-c6242f90c6d5.png 584CBBFC4E320FFC224E52FF62FE086DC5ECCB25F8090D585B66CA653FC2AC16
TXT-001-Q1c-import-dialog-c6242f90c6d5.png FF8E9F12674A012DAB5C16890CDDEBB8F247FA85885BC28B0E01BABF1C835B4E
TXT-001-Q1c-returned-empty-c6242f90c6d5.png 5B4983811E4D94985D84350FF5D56BF92BA0945103D69A16B5D90D9CB82AA9DE
TXT-001-Q1c-selected-c6242f90c6d5.png 7906A4516CF88D353A9D811748FE23DC9139087B7A44CC083E07414A45431AF3
TXT-001-Q2-c6242f90c6d5.png ED0ACED7C3ADB8895A69CEF7EA316E97C1E1D7EFF848EE5F4ADE345DB195AE47
TXT-001-Q3-after-edit-c6242f90c6d5.png 1834273AB28AE1128312A83EBB1099E6511FC9A36B5613C73D0E2BF91B6694FF
TXT-001-Q3-banner-c6242f90c6d5.png C44D9C9902E6B273C0BC8D6E2727465A13ECDE75EC6238617B7B496E66D8C00C
TXT-001-Q4-after-apply-c6242f90c6d5.png 7104B617D741B4D11BF6D2C79A0C4FDA581A400977741AB325F3E8437F19596F
TXT-001-Q4-banner-c6242f90c6d5.png F7F04804B971FB27C881BAEA16F578A4E301CA6BED39BC5F45FCBB98D6E43951
TXT-001-Q5-after-apply-c6242f90c6d5.png 3D2D01BCE1FB6A17D439B470D79DB4CFE312035E1154409AED4385539108AB90
TXT-001-Q5-banner-c6242f90c6d5.png AC68E644DDF0921752452C9CB2E2AA8F12FB0FE34F5B5C5C69EFFC2881368056
TXT-001-Q6-after-anim-c6242f90c6d5.png D3E978BB8671EFA40BA295FBFE37D3D4EDF54547FDC59924C83AB1B3EBC31CC5
TXT-001-Q6-after-preset-c6242f90c6d5.png CD8342C497D4E5017B97A492788860A14F1337E7CC00B690A2BD12DAE957B76B
TXT-001-Q6-fixture-c6242f90c6d5.png 8F541C1BED13D2CDDDCD76526D7C701884BBB0B9CCC1B8DFA7CC9EF6790062CE
TXT-001-Q6-textpanel-c6242f90c6d5.png 313A3D5B58BEC8CD219C7AD2461781DD3570690EBAEFFF9A136A6410776021B5
TXT-002-Q1-afteredit-da3f73f9d01f.png 2F96FBF9AF0C54F949BC070E85CBF98217D4151F33819F87EBBBC44D1D1F8D6C
TXT-002-Q1-legacy-073f6c4c8363.png 82F6F87E25ED7E7F7DEB724D587632770976D8D5146D1B7583E203D46301515E
TXT-002-Q1-shadow-da3f73f9d01f.png F21B4E06DE3E0366C759CDEC000E294B45D3A593E5BC0D7B077470A3C17091CA
TXT-002-Q1-stroke-da3f73f9d01f.png 80B44E5536CF139D06416EE558B880FDDDCBA04851EB5AE908D99C47C6AC4002
TXT-002-Q1-styles-da3f73f9d01f.png B76185927C535CF27257D78E7377844096FE5E2FCDA0113EE24336D54E895C1E
TXT-002-Q2-recheck-428f35f24356.png 849B0768347896A8871B6411B1490050C44EAFA10635364473C9D9C955A86E9B
TXT-002-Q2-shadow-da3f73f9d01f.png 5B2BFB4EFC363737780B93A68F63DDB5F91475C3B3E340B8FD2A9CA0E60DBDB5
TXT-002-Q2-stroke-da3f73f9d01f.png A1D90ED9D6EAC93A372310FD47CE40AFEF7A861E591BAEBA3188F276EF250206
TXT-002-Q3-after-edit-073f6c4c8363.png F6FD7E98C3B68A91F04BB119BC63D1380E41823D3E0735D3F4C4EBCD428E3119
TXT-002-Q3-before-edit-073f6c4c8363.png B5C905D4B1195EF6F4C5A56200FC51934C36C7AAA73990F2694F7D5333A0E81D
TXT-002-Q4-preset-073f6c4c8363.png F110754775ACC1BD3D5A740B213D3A43430660C5238C0DE493376B38186CC61E
TXT-002-explore-aftertext-073f6c4c8363.png 5C51E6B2674FD692DB9AFD85D8CE7FB974EC0DBBC4BDEF1ABB0E42905BCC525D
TXT-002-explore-initial-073f6c4c8363.png 80DAFC0E80EB185FCEFDA32EC645871A7EA2E61F00BF6EC502A259DE56D41B92
TXT-002-narrow-aftertext-073f6c4c8363.png 68CB8A8E370DF812D02EC74B6EC8CB4CEBEDEBD6CD3022B19E3333CF3BF2506C
TXT-002-narrow-initial-073f6c4c8363.png 915CF70F05EF07E638FBE6EB018A8562431CB6D9CCB581E16B823ADD32F8798A
TXT-003-Q1-preview-1faca092fc63.png 54003F4101EA56CEA6B8B59E7C692F6D19B4301F5A0D162619EC7C376939FA9B
TXT-003-Q2-preview-1faca092fc63.png C15F127A98D0D9EE97AAFBCF90111E9A23EC5A950DB938315D8EC917AB7616D6
TXT-003-Q3-preview-1faca092fc63.png 69B2C0415B3F6DF91C822F8B6F28D01663CC235CAC758C9930E0EBBCE504BEE3
TXT-003-Q4-preview-1faca092fc63.png CF46F89475948C87B5153EFA91EC7AACDF593F9F2ECE42F8842061DF3DE6DFE2
TXT-003-export-1faca092fc63.png 5FB0BC23787176F5BCBE19E689715C5CD1FE174D554E8B2693749F7C0A64098B
TXT-003-export-run-1faca092fc63.png 9313889BA97047C8E8C6B746AE9E503EA702DBB1498414714E17B0E90EF3E683
TXT-004-Q1-attempt-1faca092fc63.png 6EFAC7DAA9A62F6F59ED0BDDC2FA63D3A61B63707EFFC8F86ADCFA0C6C5028FE
TXT-004-Q2-apply-1faca092fc63.png 7FC06941D703082CA9F0610BDD3C3AE48A8D21A31ED09662C7ADB5DEEE660F7B
TXT-004-Q3-reopen-1faca092fc63.png 075AFEF477734D6CB9EA364408BC474A797E62CFBA2D8A44DA9F55E3C6A89A9A
TXT-004-Q5-textpreset-1faca092fc63.png A7F0E9217EE163F0086B1E95C6F262C49CAE5F591BF0C1B112A0428A6C904486
TXT-005-Q1Q2-cards-1faca092fc63.png 693E12F2EE8F495433653634C10511A9C0D3FB9E2D4AE2535609E57A7A5948C5
TXT-005-Q2-gradient-1faca092fc63.png 693E12F2EE8F495433653634C10511A9C0D3FB9E2D4AE2535609E57A7A5948C5
TXT-005-Q2-gradient-container-1faca092fc63.png 693E12F2EE8F495433653634C10511A9C0D3FB9E2D4AE2535609E57A7A5948C5
TXT-005-Q3-duration-1faca092fc63.png 9C91685C54AD31B04C701A73ECEB93A962814CA61410A7CBF9372E4119ED2CCA
TXT-005-diag-1faca092fc63.png 693E12F2EE8F495433653634C10511A9C0D3FB9E2D4AE2535609E57A7A5948C5
TXT-007-Q1-da3f73f9d01f.png 979D2C4E42E286A6F24C41B25342FAEA052794F60E7D7C6BFD049978BDFFF574
TXT-007-Q1-fillopen-da3f73f9d01f.png 8DBE7A6F658D88935BD248E630F6FE725B5EC4A624BA861E477864C1FB5B69B3
TXT-007-Q2-da3f73f9d01f.png 0274B53EC25C2ED4F6DB127E9632A408EAA06529759C558DA150A34D82B1012A
TXT-008-cdp-multi2-da3f73f9d01f.png 8AAF9E388FE25914F2FBA800F854DAAFCB27886D57F0C97A257FAE283D5005B3
TXT-008-cdp-multi3-da3f73f9d01f.png 937A40C62AAC7604BB8D3A6CE9335EA040F88D2473B408BA2BADBCB8EDFBFF09
TXT-008-cdp-toggleoff-da3f73f9d01f.png 8AAF9E388FE25914F2FBA800F854DAAFCB27886D57F0C97A257FAE283D5005B3
TXT-008-diag-425141e004f5.png 1E62C24864F4C6CFE8F23706D927414B223354FC03A5F8F7AC80F9215D67D58F
TXT-008-diag-events-da3f73f9d01f.png 136E4162753C7A285279A82E1095295C2B65F020CB7184BBD99E597C30B6985B
TXT-008-diag-split-da3f73f9d01f.png 8AAF9E388FE25914F2FBA800F854DAAFCB27886D57F0C97A257FAE283D5005B3
TXT-008-diag-window-da3f73f9d01f.png E3CBD5C267BC29DE6ED386497786D1C8435A7BABD08E10CA63599E3DB85FA8B0
TXT-008-fix-broadcast-428f35f24356.png 1EED1AF06E3A7B9F758EC2B4619B27BA53BA03EAD78A6AC66DF2DCBA85CB05E5
TXT-008-fix-multi2-428f35f24356.png B1300D38B38D214E4EDB6CC343D3BE7BB9D486836AB940C422F0C6D684924C6B
TXT-008-fix-multi3-428f35f24356.png 19F1BAE0FF9D3683BF3953B14D3F0BAB26252B846FA76BBBB911CECF171CC4BF
TXT-008-fix-toggleoff-428f35f24356.png D9386B8E656C7940B8EAE76C12DD065A6D47854C2429A71DA37E09CBCF08FB0F
TXT-008-multiselect-425141e004f5.png 08AFB1B2FEE619C296A62332F3EB4574B28C3C227ADD5652BFADA9271BA9E90B
TXT-008-phys-align-failed-da3f73f9d01f.png 136E4162753C7A285279A82E1095295C2B65F020CB7184BBD99E597C30B6985B
TXT-008-phys-multi2-da3f73f9d01f.png 136E4162753C7A285279A82E1095295C2B65F020CB7184BBD99E597C30B6985B
TXT-008-phys-multi3-da3f73f9d01f.png 136E4162753C7A285279A82E1095295C2B65F020CB7184BBD99E597C30B6985B
TXT-008-phys-toggleoff-da3f73f9d01f.png 136E4162753C7A285279A82E1095295C2B65F020CB7184BBD99E597C30B6985B
TXT-008-phys2-geom-failed-da3f73f9d01f.png 136E4162753C7A285279A82E1095295C2B65F020CB7184BBD99E597C30B6985B
TXT-008-physfix-multi2-428f35f24356.png 136E4162753C7A285279A82E1095295C2B65F020CB7184BBD99E597C30B6985B
TXT-009-animations-55c356dc4238.png F6386D97E724F93E76F9865CD0A93662DADD5766FE0C603D8F78063282420A55
TXT-009-bar-55c356dc4238.png 1898F98221A1654128545DEE21CC5481658ACAB0C4A200DBE498F6F6AE1FE63D
TXT-009-preset-55c356dc4238.png 988BB2818EEFD505EBE085439050CFC7B8173D84C0B8207A1168713041C3E738
TXT-009-probe-1faca092fc63.png 52694784A070AE197B2264F3CD1FB2962947203BD44F235F0661A7239F5684AE
TXT-009-shadow-55c356dc4238.png 9D09F035ED7AC53DFBAD3A38C032599D3978129A2FB5B02321EE40427E80F2E9
TXT-009-shadow-after-55c356dc4238.png 35A5FB8131EA8733F0FB0AEA7876350042EEB7BE91B6339950ECB2F5046ABBF6
TXT-009-stroke-55c356dc4238.png B98D55EFAB98790DA64E911D13CF8799582D4BCD0A1972BF19143A0FCCDC926A
TXT-009-styles-55c356dc4238.png 72380D605828826411AF90124BFA217A40A4AC731244A2AF4D45A1B710E3B6D3
```
