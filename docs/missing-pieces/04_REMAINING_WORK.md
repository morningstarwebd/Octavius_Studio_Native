# 04 — What is still missing

Ordered by dependency and value. Each item states the current state and an
acceptance criterion so a later session can close it without re-deriving the
audit.

---

## Phase 4 — Scopes (next)

**Currently missing**
- HLS vectorscope (donor `crates/scopes/src/lib.rs:647-703`). Octavius has only
  the YUV vectorscope.
- HDR PQ axis and signal decimation/description in the native scope command.
- 8 scope layout presets and the numeric `scopes.read`-style agent API
  (donor `engine/src/scopes.rs` + `scopes/src/summary.rs`).
- Donor's exact colour-bar targets (75 %/100 %) and 123° skin-tone line.
- Documented performance budget with measured numbers.

**Octavius already has:** real native Waveform / RGB Parade / YUV Vectorscope /
Histogram in `rust/engine/crates/octavius-core/src/scopes.rs`, a Tauri command
(`apps/desktop/src-tauri/src/commands/scopes.rs`), browser computation, 6-up UI,
and a false-color scope (which the donor lacks).

**Acceptance criteria**
1. HLS vectorscope computed natively with a generated-pattern test asserting
   hue angle and saturation radius for known colours.
2. Numeric scope summaries available through a typed command/DTO.
3. One layout-preset test proving apply/reset does not mutate project data.
4. All new Rust code ≤400 lines/file; full affected crates green with `-j 2`.

---

## Phase 5 — Audio DSP gaps

**Currently missing (donor has, Octavius does not)**
- Chainable **ducking** generator (`audio-dsp/src/ducking.rs`, 229 lines) with
  volume-keyframe output semantics.
- Correct **9-band full parametric EQ** wiring. *Do not copy the donor defect*
  where the user-facing effect maps to a 3-band EQ; adopt the DSP and wire it
  correctly.
- **GCC-PHAT audio sync** (`audio-dsp/src/sync.rs`, 505 lines) incl. the
  documented `#[ignore]` long-recording test.
- **Remix / beat-splice engine** (`audio-dsp/src/remix.rs`, 859 lines).
- **ffmpeg `ebur128` loudness oracle** parity (external test oracle only; never
  link or ship ffmpeg).
- Presets: 8 EQ + 7 reverb + 21 Essential Sound presets.
- Audio transitions as DSP (constant-power, constant-gain, exponential fade).

**Octavius-specific gaps to fix (not donor features)**
- WSOLA pitch-preserved time stretch is a hard stub
  (`audio/time-stretch/apply.ts:99-108`).
- Pitch-shift `preserveFormants` and `quality` are dead controls.
- 8 kinds are excluded from live streaming; they use whole-clip fallback.
- No true dry / per-effect boundary taps, so gain-reduction metering cannot be
  real.
- `audio-effects/presets.ts` is an empty barrel; stale Web Audio/Worklet
  description strings remain in effect metadata.

**Acceptance criteria**
1. Each adopted DSP effect has a native signal test (finite output, neutral
   identity at default, deterministic output) and a block-vs-whole-buffer
   parity test where applicable.
2. No new `todo!()`/`unimplemented!()` in Rust audio sources.
3. Ducking produces keyframes through the existing candidate/publication path;
   never mutates the active project directly.
4. Full audio crate + integration suite green.

---

## Deferred inside the colour work (not done here)

| Item | Why deferred | Acceptance criterion when resumed |
|---|---|---|
| ~~GPU monotone-curve parity~~ | **DONE (Phase 4):** `shader.rs::lc_rgb_curve` now implements Fritsch–Carlson in WGSL; new golden test added. | **Verified:** byte-exact parity on the 3-point master curve, `mean=0.000 max=0`, and naga WGSL validation passes. |
| User `.cube` / `.3dl` loading | Parser exists in `ner-color` but there is no asset/library/UI path, no persistence ownership decision and no validation policy. | Import → list → select → apply → export round-trip with hash-checked assets; invalid files fail closed with a typed error. |
| Creative `look` / `colorSpace` / `intensity` | Still state-only in both repos' Octavius side; adopting needs look definitions and an intensity-lerp policy. | Selecting a look changes pixels; intensity 0 is identity; 100 matches the donor look. |
| GPU Input LUT | Auditor finding F-02: the GPU path had no LUT stage and silently ignored the transform. Now CPU-routed per frame by `pipeline.rs::input_lut_requires_cpu` — **mitigated, not implemented on GPU**. | Either a GPU LUT stage with CPU↔GPU parity, or keep the CPU routing and assert it with a routing test. |
| ~~Re-audit of remediation / legacy E2E~~ | **DONE:** independent re-audit found 4 remaining gaps (parity coverage, stale UI select, generator path, licence manifest); all fixed and re-verified. Five copied legacy fixtures round-trip and route correctly. | **Verified:** `08_AUDIT_CLOSURE_VERIFICATION.md` §1–§2; 7-case byte-exact parity and 5-fixture E2E, EXIT 0. GUI-click display of the legacy option remains unverified. |
| HSL curves with monotone math | Only RGB curves were switched; HSL curves retain donor-equivalent linear/Gaussian behaviour. | Add a parity test if changed. |

---

## Verification still required

1. **GUI-driven UI E2E** — in a running editor, set a log clip's Input LUT to
   S-Log3, capture preview and exported frame bytes, and confirm they match.
   Repeat for unsupported legacy values (must be byte-identical to none).
   The native export path is already verified; the browser path is not.
2. ~~Independent audit~~ — **DONE** in a fresh read-only session; see
   `08_AUDIT_CLOSURE_VERIFICATION.md` §1.
3. **Full workspace acceptance** at handover: the export workspace is green
   under `-j 1`, but `octavius-core` is **231 passed / 2 unrelated failures**
   (concurrent caption-template and keyframe D-001 work). A fresh-process GUI
   reopen of a project saved with the new `inputLut` values is still outstanding.

## Explicitly not claimed

- Production readiness at GUI level (browser E2E not run).
- Crash safety (no process-termination tests were added for this work).
- Full-workspace compliance (`octavius-core` has two unrelated failures;
  other concurrent changes remain in the tree).
- Mutation-test confirmation (inconclusive: compiler OOM / stack-buffer overrun).
- GPU Input LUT support (active LUTs are intentionally CPU-routed).
- Any audio or scopes capability beyond what §02 implemented.
