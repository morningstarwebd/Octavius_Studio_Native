# Test Results

Only executed commands are listed as passed. Nothing else is claimed.

## Baseline: caption/text TypeScript suite

Command (run in `apps/editor-ui`):

```
node --import tsx --test tests/caption-copy-mapping.test.ts tests/caption-creation-cp-honesty.test.ts tests/caption-text.test.ts tests/caption-timeline-build.test.ts tests/per-word-effects.test.ts tests/text-native-dispatch-contract.test.ts tests/text-template-contract.test.ts tests/native-captions-contract.test.ts tests/recordly-caption-ops.test.ts tests/recordly-caption-sidecar.test.ts tests/recordly-caption-carriers.test.ts tests/font-contract.test.ts
```

Result (before changes and after changes, identical):

```
tests 122 · suites 17 · pass 122 · fail 0 · cancelled 0 · skipped 0 · todo 0
```

## Type checking

Command: `npx tsc --noEmit` / `npm run typecheck` (in `apps/editor-ui`).

Current result: **clean** (`npm run typecheck`, after the word-identity module was added). An earlier run during concurrent edits returned non-zero with no diagnostics in touched files; it is superseded by the clean run.

## Word identity & migration validation (2026-12-07)

Commands:
```
node --import tsx --test tests/word-identity.test.ts tests/caption-migration-harness.test.ts
→ 37 tests · 37 pass · 0 fail

node --import tsx --test <14 caption/text files>
→ 159 tests · 159 pass · 0 fail

npm run typecheck
→ clean
```

Coverage: identity across timing edits, insertions, repeated/ambiguous words, removals, uniform shifts, reordering and Unicode normalization; uniqueness and no-resurrection invariants; explicit `confident/ambiguous/unmatched` classification; index→WordId override migration over synthetic legacy fixtures (all 21 maps, malformed data, unknown fields, deleted/reordered words, multi-track projects, idempotency); 30-field semantic matrix.

Benchmark (synthetic, ms/op, greedy after optimization): 0.174 (25 words), 0.356 (50), 0.411 (100), 2.764 (250), 31.412 (1000). Global alignment at 1000: 286.983. Greedy selected; see `MIGRATION_READINESS_REPORT.md`.

## Caption Words edit planning (2026-12-07)

`node --import tsx --test tests/caption-words-edit.test.ts` → **6 tests · 6 pass · 0 fail**.
`npm run typecheck` → clean.

Covers: one and multiple captions, clip-id preservation, patch touches no unrelated property, regrouping classified as restructure (never in-place), unknown type noop, empty batch. Undo/redo and facade transaction boundaries remain **unverified** (no component harness exists; adding one would require a new framework, which the programme forbids).



## Not run

| Suite | Reason | Status |
|---|---|---|
| Rust export text/typography tests (`cargo test`) | Heavy build; parallel engineering work on the machine | Not run |
| `text_caption_coverage_audit`, `typography_e2e_test`, `caption_template_suite_resolves` | Same | Not run |
| VCS caption/text adapter tests | Same | Not run |
| Visual regression / golden images | No harness for captions in this session | Not run |
| Migration fixtures | No canonical model implemented yet | Not run |
| SRT/VTT import | Not implemented | Not run |
| Auto-caption runtime | Requires desktop shell + verified model | Not run |
