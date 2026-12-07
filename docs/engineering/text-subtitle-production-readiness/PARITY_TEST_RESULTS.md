# Parity Test Results

Date: 2026-12-07. Only executed results are listed as passing.

## Executed and passing

| What | Command | Result |
|---|---|---|
| Identity/migration harness | `node --import tsx --test tests/word-identity.test.ts tests/caption-migration-harness.test.ts` | 37 tests · 37 pass · 0 fail (earlier this session) |
| Caption/text suite | `node --import tsx --test <14 caption/text files>` | 159 tests · 159 pass · 0 fail (earlier this session) |
| TypeScript | `npm run typecheck` | clean (earlier this session) |

These are **semantic** tests: property presence/preservation, identity uniqueness, override migration accounting, unknown-field preservation and idempotency. They do not render pixels.

## Not executed

| What | Reason | Status |
|---|---|---|
| Rust adapter tests (`text_adapter_test`, `caption_adapter_test`, `font_adapter_test`, `keyframe_adapter_test`) | Build exceeded 600 s in this environment with concurrent cargo activity; not retried | Blocked, no result claimed |
| Export typography/IR tests | Heavy build; same constraint | Not run |
| DOM-vs-Rust semantic parity | No shared fixture format or resolver DTO exists yet | Not implemented |
| Pixel/golden rendering parity | No caption golden harness; requires rendered evidence | Not implemented |
| Persistence round-trip | Requires authorized project fixtures and shared format test surface | Not implemented |
| Line-level override parity | No model exists | Not possible yet |

## Implemented parity coverage (semantic)

- 30-field semantic matrix in `word-identity.test.ts` proves the comparator detects changes to each renderer-observable family it receives.
- Migration harness proves non-map and unknown details survive, every map entry is accounted for, and no project object is mutated.
- Identity harness proves explicit `confident/ambiguous/unmatched` classification and uniqueness.

## Proposed next parity fixtures (not implemented)

Synthetic caption pairs rendered through both resolvers and compared as serialized semantic trees: typography, solid/gradient fill, box with each fill type, layered effects, per-word overrides, transform, animation entry. Pixel comparison only after a golden-image harness exists.

## Distinction

Semantic parity: partially covered. Pixel-level parity: not covered. No visual parity is claimed.
