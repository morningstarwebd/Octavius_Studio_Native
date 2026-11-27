# 10 — Creative Look implementation progress: Batch 1 (canonical authority)

**Status: BATCH 1 EXIT CRITERIA PASSED. Stopped here for review — Batch 2 is not authorized.**
Primary audit: [`09_CREATIVE_LOOK_ADOPTION_AUDIT.md`](09_CREATIVE_LOOK_ADOPTION_AUDIT.md).
No colour mathematics, WGSL, export-pipeline change, preset implementation or
keyframe support was added in this batch. No commits or pushes.

---

## 1. Decisions applied

| Approved decision | How Batch 1 applied it |
|---|---|
| Semantic string IDs are canonical | `CREATIVE_LOOK_OPTIONS[].value` is the only identity; all eleven values are semantic slugs. Donor provenance is a separate `donor` field and is never used as an identity. |
| Preserve Basic → Curves → Creative Look | No pipeline or ordering change; no renderer file touched. |
| Public intensity 0–100 | Default contract recorded on `CreativeParams`; generated clamp asserts `creative.intensity` min 0 / max 100. No 0–200 range introduced. |
| No keyframe integration | No keyframe code or animation metadata added. |
| Procedural looks ≠ 18 presets | Only look identity/authority was changed. No preset data was added. |
| Look LUT deferred | No `look_lut` path, no LUT resolution, no claim of support. |
| CPU/WGSL parity preserved | No shader or renderer code changed; all existing parity gates re-run green. |

---

## 2. What changed

### Canonical authority

`apps/editor-ui/src/features/editor/engine/lumetri-types/model.ts` now carries
the single `CREATIVE_LOOK_OPTIONS` definition. Each entry has `label`, semantic
`value` and semantic `donor` provenance (`null` where there is no equivalent).
`CreativeParams` documents the parameter contract: `look` is a semantic id,
`intensity` is static 0–100, `enabled: false` disables the look, and
`colorSpace` claims no native transform.

| Semantic id (canonical) | Label preserved | Donor mapping | Basis |
|---|---|---|---|
| `none` | None | `none` | identity |
| `cinematic` | Cinematic | **none (unresolved)** | CSS sepia/contrast has no donor equivalent; donor `teal_orange` is split-toning |
| `vintage` | Vintage | **none (unresolved)** | CSS sepia 0.5 + brightness; no donor equivalent |
| `bw` | B&W | `monochrome` | full desaturation + S-curve family |
| `vibrant` | Vibrant | **none (unresolved)** | no donor look boosts saturation |
| `muted` | Muted | **none (unresolved)** | contrast-raised desaturation; donor `faded_matte` already maps to `faded` |
| `film` | Film | `warm_film` | warm cast + slight desaturation (approximate) |
| `warm` | Warm | `golden_hour` | warm/red lift, blue reduction (approximate) |
| `cool` | Cool | `cool_blue` | cool/blue lift |
| `high-contrast` | High Contrast | **none (unresolved)** | donor `bleach_bypass` desaturates; not equivalent |
| `faded` | Faded | `faded_matte` | lift + contrast compression + desaturation |

Donor looks **not adopted**: `teal_orange`, `bleach_bypass`, `night` — no
duplicate looks were created merely to reach the donor's count of eight.

### Consumers switched to the authority

- `data/video-effects/categories/color.ts`: the effect rack's stale 9-entry
  `creative.look` options were replaced with `CREATIVE_LOOK_OPTIONS` (now 11).
- `panels/components/lumetri-color/creative-section.tsx`: hardcoded 11 `<option>`
  literals replaced by `CREATIVE_LOOK_OPTIONS.map(...)`.
- `panels/color-workspace/lut-tool.tsx`: removed the extra hardcoded `None`
  option from the creative select (the authority already supplies it).

A targeted search of `apps/editor-ui/src` for hardcoded look option literals
(`value: "cinematic"`, `value="high-contrast"`, etc.) now finds only the
authority in `model.ts`.

### Generator and generated registries

`rust/engine/tools/migration/extract-lumetri-inventory.cjs` had two latent
defects exposed when it was actually run: its source path resolved to
`rust/apps/editor-ui/...` (missing one `..`), and it read clamp calls from
`model.ts` although they live in `validation-helpers.ts`. Both were fixed;
the header now names both authorities. Regeneration produced:

- `rust/engine/crates/octavius-core/src/lumetri_registry.rs` — look options now
  include semantic IDs and donor provenance; clamp count corrected 38 → 39.
  The clamp **JSON is byte-identical to the previous committed data** (verified
  by comparison), so only the stale count/header changed.
- `rust/engine/docs/native/LUMETRI_INVENTORY.json` — regenerated from the same
  authority.
- `rust/engine/crates/octavius-core/src/lumetri.rs` —
  `inventory_counts_match_generated_source` no longer hardcodes `38`; it
  derives the count from `LUMETRI_CLAMPS_JSON` and additionally checks the look
  option count against its JSON. This is strictly stronger than the old test.

### New verification

`apps/editor-ui/tests/creative-look-option-authority.test.ts` — three tests:
authority equality across panel/rack/generated Rust registry; semantic-ID and
mapping-table assertions (including the index-1 counterexample proving the
mapping is not positional); and the parameter contract/defaults/clamp scale.

---

## 3. Exact files changed

| Path | Change |
|---|---|
| `apps/editor-ui/src/features/editor/engine/lumetri-types/model.ts` | Canonical look options with semantic IDs + donor provenance; `CreativeParams` contract comment. |
| `apps/editor-ui/src/features/editor/data/video-effects/categories/color.ts` | Effect rack imports and uses the canonical list. |
| `apps/editor-ui/src/features/editor/panels/components/lumetri-color/creative-section.tsx` | Panel maps the canonical list. |
| `apps/editor-ui/src/features/editor/panels/color-workspace/lut-tool.tsx` | Duplicate hardcoded `None` removed from creative select. |
| `rust/engine/tools/migration/extract-lumetri-inventory.cjs` | Corrected source path; clamps read from `validation-helpers.ts`; header updated. |
| `rust/engine/crates/octavius-core/src/lumetri_registry.rs` | Regenerated (semantic IDs + donor field, count 39). |
| `rust/engine/docs/native/LUMETRI_INVENTORY.json` | Regenerated from the same authority. |
| `rust/engine/crates/octavius-core/src/lumetri.rs` | Inventory test strengthened (derived counts, look count assertion). |
| `apps/editor-ui/tests/creative-look-option-authority.test.ts` | **New** — three authority/contract tests. |
| `docs/missing-pieces/README.md`, `docs/missing-pieces/10_CREATIVE_LOOK_IMPLEMENTATION_PROGRESS.md` | Index entry and this report. |
| `verify/batch1_authority.log`, `verify/batch1_authority_ts.log` | Serial test evidence. |

No donor files were modified.

---

## 4. Tests executed and results

All Rust commands used `-j 1`. Logs: `verify/batch1_authority.log`,
`verify/batch1_authority_ts.log`.

| Command | Result |
|---|---|
| `node rust/engine/tools/migration/extract-lumetri-inventory.cjs` | `lumetri_modules=7 luts=10 looks=11 spaces=5 clamps=39`, EXIT 0 |
| `node --import tsx --test apps/editor-ui/tests/creative-look-option-authority.test.ts` | 3 passed; 0 failed, EXIT 0 |
| `node --import tsx --test apps/editor-ui/tests/input-lut-option-authority.test.ts` | 1 passed; 0 failed, EXIT 0 |
| `pnpm --dir apps/editor-ui typecheck` | EXIT 0 |
| `cargo test --manifest-path rust/engine/Cargo.toml -p octavius-core inventory_counts_match_generated_source -j 1` | 1 passed; 0 failed, EXIT 0 |
| `cargo test --manifest-path rust/export/Cargo.toml -p ner-color -j 1` | 30 passed, EXIT 0 |
| `cargo test --manifest-path rust/export/Cargo.toml -p ner-evaluation --test evaluation_test -j 1` | 85 passed, EXIT 0 |
| `cargo test --manifest-path rust/export/Cargo.toml -p ner-renderer --lib -j 1` | 451 passed, EXIT 0 |
| `cargo test --manifest-path rust/export/Cargo.toml -p integration-tests --test golden_parity_test -j 1` | 9 passed, EXIT 0 |
| `cargo test --manifest-path rust/export/Cargo.toml -p integration-tests --test input_lut_e2e_test -j 1` | 1 passed, EXIT 0 |

**Transient environment failures, not test failures:** three cargo launches in
the combined run exited `-1` with no test output (memory pressure); each was
re-run individually and passed, as recorded above. One typecheck run failed with
`TS6053` because the Next.js dev server temporarily removed
`.next/dev/types/app/{layout,page}.ts`; the immediate retry passed. Neither was
worked around by changing code or tests.

**Not re-run in this batch:** the application-level export smoke test (no export
path was touched), and the full `octavius-core` suite. The previously recorded
full-suite result remains **231 passed / 2 unrelated failures** (caption data
and keyframe D-001 work); those failures were not investigated, skipped or
altered.

---

## 5. Batch 1 exit criteria

| Criterion | Result |
|---|---|
| One authoritative option definition | **PASS** — `model.ts` only; rack, panel and LUT tool import it; repo search found no other list. |
| Stable semantic IDs | **PASS** — eleven slug values, exact list asserted; no numeric identity anywhere. |
| Correct mapping without numeric-index assumptions | **PASS** — semantic `donor` field; nulls explicit; index-1 counterexample asserted. |
| No remaining stale option registries | **PASS** — 9-entry rack and 11-entry panel lists removed; duplicate `None` removed. |
| Existing colour/LUT functionality unchanged | **PASS** — colour crate, bridge, renderer, parity and legacy E2E gates all green. |

---

## 6. Outstanding issues / unresolved mappings

- **O-1 (blocking Batch 2).** Five established Octavius looks — `cinematic`,
  `vintage`, `vibrant`, `muted`, `high-contrast` — have **no donor formula**.
  Their current behaviour exists only as CSS filters. Leaving them unmapped
  would preserve a native preview/export divergence; inventing formulas from
  CSS would be new colour mathematics outside the donor. This needs an explicit
  product decision before Batch 2: either (a) adopt native equivalents of the
  CSS filter semantics as documented Octavius-authored math, or (b) expose
  only the six mapped looks natively and report the others as unsupported.
  Do not silently drop them.
- **O-2.** Donor `teal_orange`, `bleach_bypass` and `night` are deliberately not
  adopted (no duplicate looks to reach eight). Recorded, not rejected by
  accident.
- **O-3.** `creative.colorSpace` remains metadata-only; no output/working-space
  transform is claimed.
- **O-4.** Intensity is static 0–100; keyframe integration is outside this
  milestone.
- **O-5.** `look_lut` support remains explicitly deferred; no asset or UI path
  exists.
- **O-6.** The full `octavius-core` suite remains not green due two unrelated
  failures; preserved as required.

---

## 7. Next batch prerequisites

Batch 2 (pure Creative Look mathematics in `ner-color`) may start only after:

1. O-1 is decided, including the exact set of looks whose formulas Batch 2
   must implement and the licensing record for any Octavius-authored math.
2. The mapping table in §2 is confirmed by review (especially the five
   unresolved donor mappings and the three non-adopted donor looks).
3. It is confirmed that Batch 2 stays math-only: no bridge fields, no WGSL,
   no UI, no pipeline ordering change.

Batch 2 exit evidence will be: a table test over every adopted look (exact
formulas, identity and unknown-ID fail-closed), all `ner-color` tests green,
and donor notices/`ADOPTION.md` updated for the ported module.
