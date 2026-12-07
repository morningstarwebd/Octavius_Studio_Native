# Decision Report — Phase 1 Preparation

Date: 2026-12-07 · Branch `gstreamer` · HEAD `b4c943ded` · No Git staging/commit/push/reset/clean/stash/branch switch.

## 0. Evidence status

- Source-verified: everything cited below.
- Runtime-verified this session: 122 caption/text TS tests pass; `npm run typecheck` clean.
- Not run: Rust suites, visual parity, migration fixtures, auto-caption runtime.
- Assumptions are marked.

## 1. Repository and workstream coordination

Current tree carries several parallel initiatives (verified via `git status`): preview, VCS RS-5/RS-9, audio export, effect/naming catalogs, native-gpui effect UI, state machinery. The state-machinery initiative's own registers (`docs/state_machinery/PARALLEL_WORKSTREAM_IMPACT_REGISTER.md`, `REMEDIATION_REGISTER.md`) list this Text/Subtitle work as Workstream E and classify the following as shared:

| Shared contract | State-machinery status | Consequence for this workstream |
|---|---|---|
| `Project` model (`octavius-core/src/model.rs`) | G9 ownership decision QUEUED | Do not add canonical fields yet |
| `EditorCommand` union (Rust + `engine-core/commands.ts`) | Phase 2/G7 QUEUED | Reuse existing commands; no new variants without coordination |
| `engine-core/reducer.ts`, `store.ts` | G6 QUEUED | Do not edit |
| `dispatch-facade.ts` | Phase 3/5 QUEUED | Treat as frozen interface |
| `use-keyframe-store.ts` | Phase 5 QUEUED | Do not edit |
| Keyframe identity | Highest-risk contract | Migration must respect existing property aliases |

The state workstream has completed G1 (filesystem boundary) only. G9, which decides single ownership, is explicitly "decision required". Therefore the shared canonical contract this workstream needs does **not** exist yet.

## 2. Re-verification of open defects (current source)

| Defect | Current evidence | Classification |
|---|---|---|
| Index-based word identity | Overrides keyed by numeric index; `words[]` entries have no id (`caption-preview.tsx:12-18`); 21 maps routed by index (`subtitle-edit-panel.tsx:158-195, 235-275`) | Confirmed, unresolved |
| Multi-selection mixed values | Panel reads first clip's `details`, broadcasts writes to all ids (`subtitle-edit-panel.tsx:48-72`) | Confirmed, unresolved |
| Preset delete/recreate | `LAYER_DELETE` + `ADD_ITEMS` still present (`caption-preset-picker.tsx:185-191`, `caption-words.tsx:392-397`) | Confirmed, unresolved |
| Validation coverage | Both validators still list only 6 word maps and 5 numeric fields (`validate.rs:335-351`, `snapshot-validator/part_01.ts:75-83`) | Confirmed, unresolved |
| Empty caption preset library | `STYLE_CAPTION_PRESETS = []` (`caption-preset-picker.tsx:56`) | Confirmed, unresolved |
| Dead Target Mode | `Select defaultValue="normal"` with no handler (`subtitle-typography.tsx:116-124`) | Confirmed, but file is unreachable (dead UI) |
| Remote fonts | Google Fonts/CDN URLs across font catalog and editors (e.g. `constants/font.ts:8`, `data/fonts/handwriting.ts`, `use-auto-caption.ts:100`) | Confirmed, broader than initially reported |
| Resolver duplication | `calculateTextStyles` has exactly one consumer (`caption-preview.tsx:94`); preview re-derives effects/box/gradient itself; three DOM resolvers exist | Confirmed |

Previously repaired (still present in the working diff, 6 files, +75/−46): hooks violation, undefined id lists, shared preset mutation, caption track type, regroup guards, template label, animation in/out merge.

## 3. What exists today

- Two UI entry points: Text panel (`panels/text-properties-panel.tsx`) and Subtitle panel (`panels/subtitle-panel.tsx` → `subtitle-edit-panel.tsx` + galleries).
- Untyped persistent details bag: `Clip.details: Record<string, unknown>` (TS) and `serde_json::Value` (Rust), shallow-merged in both reducers.
- 21 parallel index-keyed word override maps; no line storage; no word id.
- Multiple dispatch paths: direct `UPDATE_CLIP`, command factories, `mergeEffects`, facade single/batch, module-level facade, legacy event bus.
- A well-documented single facade with native batch/undo semantics (`dispatch-facade.ts`), already the approved boundary.
- Rust export text pipeline: `text_render_ir`, `typography_eval`, `text_renderer`, snapshot validator, feature registry.
- VCS adapters: `CaptionAdapter` owns only `project.captions`; `TextAdapter` owns only `details.text/fontFamily/fontUrl`; everything else rides per-key details-bag merge.
- Interchange: SRT export only; no import.

## 4. What is defective (root causes)

1. **No single owner**: same visual property stored in 2-3 carriers (transform, glow, gradient, animation, background). Root cause: untyped bag plus incremental feature additions.
2. **Position-based word identity**: any retokenize/regroup shifts overrides. Root cause: no persisted id.
3. **Non-atomic legacy mutations**: preset/regroup delete and recreate clips. Root cause: legacy store actions predating the command facade.
4. **Validation mirrors a subset**: the validator lists were written once and not extended with the UI. Root cause: two hand-maintained lists instead of one schema.
5. **Resolver duplication**: preview re-implements styling to approximate the renderer. Root cause: no shared resolved DTO.
6. **Silent multi-edit misrepresentation**: display from one clip, writes to many.
7. **Empty/dead interfaces presented as features** (caption presets, Target Mode).

## 5. What should be retained

- All per-word styling, line/word selection, effects, boxes, gradients, templates, animations, karaoke, auto-caption, AI caption tools, presets, keyframed transform, native export IR and renderer.
- `dispatch-facade` as the single boundary (it already implements optimistic preview + native authority + batch undo).
- Tauri in-process command transport. No REST server is justified now: no demonstrated requirement, and it would duplicate the existing contract while adding auth/lifecycle risk. The application-service contract should be transport-agnostic.
- Existing `text_render_ir` and `text_renderer`; extend, never replace.

## 6. What should change

1. Caption-domain typed model (owned by this workstream) with stable word/line ids and structured overrides.
2. Generic project-state integration only through the state workstream's contract when G9 lands.
3. One resolver contract feeding both DOM preview and Rust evaluation.
4. Preset/regroup semantic commands (in place) replacing delete/recreate.
5. Validation generated from the schema, not two hand-written lists.
6. Mixed-value display for multi-selection.
7. Interchange import (SRT/VTT) and local font resolution.

## 7. Canonical model design (Octavius-native)

```ts
// Caption domain only; Text domain stays separate and shares primitives.
interface CaptionDetailsV1 {
  schemaVersion: 1;
  content: { text: string; words: CaptionWord[]; lineBreaks: number[] };
  typography: Typography;            // fontFamily/faceId, size, weight, style, decoration,
                                    // transform, align, letterSpacing, wordSpacing, lineHeight
  layout: { maxWidth?: number; linesPerCaption?: number };
  fill: Fill;                        // solid | gradient
  background: BoxBackground;         // fill, padding, 4 radii, border, shadow, blur
  effects: Effects;                  // shadows/glows/strokes/outlines: typed layer arrays
  animation: CaptionAnimation;       // discriminated union (entry, exit, stagger, karaoke)
  wordOverrides: Record<WordId, WordOverride>;
  lineOverrides: Record<LineId, LineOverride>;
  template?: { id: string };
}

interface CaptionWord { id: WordId; text: string; startMs: number; endMs: number;
  isKeyword: boolean; isPower: boolean; confidence?: number | null }
type WordId = string;   // persisted, e.g. "w-" + nanoid; never an array index
type LineId = string;   // persisted per caption line
```

Rules:
- **Identity**: ids are created at transcription/tokenization and matched on text edits by deterministic sequence alignment (exact text + timing proximity), falling back to new ids. Overrides follow ids; unmatched overrides are preserved under `legacy` metadata, never dropped.
- **Precedence**: project defaults → track/caption style → caption style → line override → word override, then keyframed value at time *t* over static. One function implements it.
- **Validation**: Rust owns the schema and invariants (finite numbers, ranges, enum values, color/stop validity, bounded layer counts, word/line references exist, timings ordered and inside the cue). TS types are synchronized; TS validation mirrors only for immediate UI feedback.
- **Versioning**: `schemaVersion`; unknown newer version is read-only preserved; migrations are idempotent.
- **Migration/recovery**: dual-read, dual-write, legacy keys retained; conflicting values preserved under a `legacy` bag with a warning.
- **Text vs caption**: separate `TextDetailsV1` and `CaptionDetailsV1`; shared `Typography`, `Fill`, `BoxBackground`, `Effects`, `Animation` primitives.

## 8. Migration engineering

Stages: M0 fixtures → M1 dual-read → M2 dual-write → M3 per-property migration with provenance → M4 validation warnings → M5 snapshot canonicalization → M6 retirement after two cycles.

Mandatory fixture classes: multiple caption clips; per-word formatting; multiple overrides; animation + keyframes; background + typography; template/preset references; unknown legacy fields; malformed data.

Acceptance lifecycle (the standard this workstream is judged by):
`Create → Edit → Split → Merge → Undo → Redo → Save → Close → Reopen → Preview → Export`, asserting identity, styling, animation and timing at every step.

No real user project is opened or rewritten without authorization. No fixture was captured this session (no safe project data was provided).

## 9. Command architecture

Existing machinery is sufficient and should be reused:
- Single: `dispatchEditorCommand`; gesture batch: `dispatchEditorCommands` (one native transaction, one undo entry, rollback on decline).
- Under native authority, Rust owns undo; the TS leg is a non-undoable optimistic preview.
- Required work is migration of call sites, not new machinery: route text/caption edits through the facade; replace `LAYER_DELETE`/`ADD_ITEMS` with semantic in-place commands (`caption.applyTemplate`, `caption.regroup`, `caption.split/merge/move/trim`, `wordOverride.set`); batch multi-selection; implement mixed-value display in the panel.
- New command variants touch the shared `EditorCommand` union → coordinate with the state workstream before adding.

## 10. Files and workstreams affected

- This workstream owns: `panels/{subtitle-panel,subtitle-edit-panel,text-properties-panel,caption-preview}.tsx`, `panels/components/*`, `control-item/*`, `data/caption-template*`, `captions/*`, `recordly/caption-*`, `adapter/{caption,text}.rs`.
- Coordinate before touching: `engine-core/{types,commands,reducer,store}`, `dispatch-facade.ts`, `octavius-core/src/{model,commands,reducer}`, `use-keyframe-store.ts`, `snapshot-validator/*`.
- Do not touch: active VCS merge files, preview files, audio export, naming/effect catalogs, native-gpui effect UI, root-level renamed docs.

## 11. Risks

| Risk | Severity | Likelihood | Mitigation |
|---|---|---|---|
| Canonical model conflicts with G9 ownership decision | Critical | High | Design in this workstream; integrate only through the agreed contract |
| Word-id migration mismatches words | High | Medium | Deterministic alignment + preserve unmatched under legacy bag |
| Legacy fields dropped | Critical | Medium | Dual-read/write, unknown-key preservation |
| Preset path identity loss | High | Certain while unfixed | Semantic in-place commands before removing legacy |
| Preview/export drift | High | High | Shared resolved DTO + parity fixtures |
| Parallel edits collide | High | Medium | File ownership register; coordinate shared files |

## 12. Compatibility protection

- Additive fields only; no removals/renames without migration.
- Unknown data preserved verbatim.
- `Project.captions` untouched and never merged into clip details.
- Clip/track/keyframe/effect ids and selection preserved.
- Feature gate: legacy reader stays until fixtures prove canonical equivalence.

## 13. Verification plan

- Unit: schema, precedence, word identity, override resolution, validation.
- Command: atomicity, identity preservation, undo/redo per gesture, multi-selection, failure rollback.
- Migration: open/migrate/resolve/save/reopen/compare per fixture; idempotency; malformed input.
- Parity: fixture details → Rust resolved DTO vs DOM resolver; golden renderer images.
- Interchange: SRT/VTT import/export round-trip, BOM/CRLF/encoding/malformed.
- Offline: no network font resolution.
- Regression: full caption/text suites + existing project fixtures.

## 14. Decision summary

| Question | Decision |
|---|---|
| Keep current feature set? | Yes, unchanged |
| Keep Rust renderer? | Yes; extend `text_render_ir` |
| Introduce REST now? | No; transport-agnostic contract, Tauri remains |
| Implement canonical model now? | No shared integration; caption-domain design prepared here |
| Competing state implementation? | Rejected; blocked on state workstream G9 |
| Safe autonomous work now | Defect repair (done), design/migration plan (this), tests (run where possible) |

## 15. Blockers

1. State-machinery G9 ownership decision (shared `Project`/command/undo contracts) not complete.
2. No authorized representative project fixtures.
3. Rust caption/typography suites not run this session (heavy builds alongside parallel work).
