# Word Identity Hardening & Semantic Preservation

Date: 2026-12-07 · Module: `apps/editor-ui/src/features/editor/captions/word-identity.ts` (additive, unwired) · Tests: `apps/editor-ui/tests/word-identity.test.ts`

Status: unit-verified. The full caption lifecycle is **not** verified. No shared state, persistence or editor command was touched.

## A. Identity hardening

Changes made after adversarial review:
- **Uniqueness enforced on ids, not only indices** (`idAllocator`): even corrupt input with duplicate ids yields unique output; a live id is never assigned twice.
- **Generated ids never reuse a reserved id** (any previous id, including deleted words), so a deleted identity cannot be resurrected by the id factory.
- **Sufficient-evidence rule**: an id is inherited only when normalized text matches AND (real overlap after shift, or same position when no duration exists). Empty text never matches.
- **Uniform-shift detection** requires a cluster of agreeing pairs (≥2 within 50 ms) before compensating a wholesale retime; reordered words produce contradictory deltas and therefore no fabricated shift.
- **Unicode normalization**: NFC before comparison (`café` composed == decomposed).
- **Ambiguity is explicit**: exact score ties prefer the same array position, otherwise the earliest candidate; documented and tested for determinism.

Invariants tested: (1) one id per live word, (2) no id reused, (3) fresh ids for new words, (4) deleted ids not resurrected, (5) inheritance requires evidence, (6) ambiguity deterministic, (7) repeated runs identical.

### Greedy vs global alignment

A global DP matcher (`assignWordIdsGlobal`, O(n·m)) was implemented as an alternative and benchmarked against the hardened greedy matcher.

| Caption size | Greedy | Global |
|---|---|---|
| 10 words | 0.055 ms | 0.101 ms |
| 100 words | 1.602 ms | 3.271 ms |
| 1000 words | 116.997 ms | 263.793 ms |

Both are O(n·m); greedy has ~2× lower constants and satisfies every invariant. Global was equal or tied on quality in the tested cases (ties are resolved by the same evidence score). **Decision:** greedy remains the default; global is kept as a benchmarked reference, not wired anywhere.

## B. Override migration

`migrateIndexedWordOverrides` is generic over map keys, so every legacy per-word map (known or unknown) is handled identically:
- valid index + surviving word id → merged into `byWordId[id]` (multiple properties merge);
- negative, non-integer, out-of-range index, missing word, deleted word, or word without an id → preserved under `legacyUnmatched["<map>[<index>]"]`;
- repeated migration is idempotent; inputs are never mutated;
- unknown legacy map names are preserved, not filtered.

Not covered by this helper: non-map aliases (`details.glow`, `gradientEnabled/gradientStops`, `xPos/yPos/...`, `details.animation` vs `animations`). Those belong to the canonical-model migration, still blocked on G9.

## C. Semantic comparator

`compareCaptionSemantics` diffs every key recursively. Default ignored keys: `migratedFrom`, `migrationNotes`, `updatedAt`, `savedAt` only. `legacy` is **compared by default** because fallback renderers may still consume it; callers may ignore it only explicitly (`ignoredKeys`) after proving it is bookkeeping. Unknown keys are compared, never skipped. Arrays compare by length and element order (order is semantic for words, effect layers and gradients).

A matrix test asserts that changing each of 30 renderer-observable fields (text, words, lineBreaks, font family/size/weight/style/decoration/align/transform, letter/word spacing, line height, color, gradient, box fields, effects, 2 word maps, animation(s), x/y/rotation/anchor, opacity, template id) produces a semantic difference.

## D. Property coverage matrix

| Property family | Storage | Renderer consumer | Semantic comparator | Legacy migration | Tests | Gap |
|---|---|---|---|---|---|---|
| text / words / lineBreaks | clip details | preview, export IR | Yes | word maps only | caption-text, word-identity | word ids not persisted |
| word timings / flags | details.words, metadata.words | preview, karaoke, export | Yes (details) | n/a | caption-timeline | metadata copy not compared |
| typography | details | Text/Format/Spacing panels, preview, export | Yes | No alias migration | semantic matrix | G9 |
| fill (color, gradient) | details | Colors panel, preview, export | Yes | No (legacy gradient aliases) | semantic matrix | G9 |
| background / box | details.box* + legacy | Background panel, preview, export | Yes | No (legacy aliases) | semantic matrix | G9 |
| effects layers | details.effects + legacy | Effects panel, preview, export | Yes | No (legacy aliases) | semantic matrix | G9 |
| 21 per-word maps | details | Subtitle edit, preview, export | Yes | Yes (map keys) | word-identity | needs word ids in data |
| animation(s) | details | Gallery, export | Yes | No | semantic matrix | two shapes |
| transform | clip.transform | timeline, scene, VCS | Only if included in compared object | No | transform-section | not part of details helper |
| details.xPos/yPos/... | details | some preview paths | Yes | No | semantic matrix | competing owner |
| keyframes | keyframe store | transform animation | **No** (separate store) | No | transform-section | must be compared separately |
| project.fonts | project | font resolution | **No** | No | font-contract | outside helper |
| `Project.captions` | project | VCS only | **No** | No | VCS caption tests | unused by UI |

## E. Integration readiness (contracts required from the state-machinery owner)

1. Where the caption domain model lives in `Project` (new field vs namespaced bag) and its schema-version marker.
2. `EditorCommand` variants for semantic caption operations, with batch = one undo entry and rollback on decline.
3. Confirmed undo authority (Rust) and the ack/hydrate revision contract for the optimistic TS preview.
4. Keyframe property-path stability/aliases for migrated caption properties.
5. The validation hook used by the publication gate (so caption validation is not a side path).
6. Explicit agreement that `clip.details` stays a transport bag until migration completes (no third store).
7. Rust→TS DTO generation/synchronization mechanism.
8. Ownership of `snapshot-validator` and the `TextRenderIR` input contract.

Until these exist, this module stays unwired.

## F. Verification

```
node --import tsx --test tests/word-identity.test.ts
→ 25 tests · 25 pass · 0 fail (410 ms)

node --import tsx --test <13 caption/text test files>
→ 147 tests · 147 pass · 0 fail (1.75 s)

npm run typecheck
→ clean
```

Limitations: synthetic data only; no project fixtures; no Rust suites; no preview/export parity; no persistence round-trip. The 1000-word benchmark is a stress case, not a normal caption.
