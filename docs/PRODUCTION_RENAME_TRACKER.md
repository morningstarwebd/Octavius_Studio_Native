# Production Rename Tracker — effects / transitions / caption presets

Purpose: living memo for the catalogue rebrand (remove donor/creator/trademark
name fingerprints from shipped Octavius code). Update this file as items move
between states; never delete rows, only change state.

States: `Not started · In progress · Implemented · Unit-tested ·
Contract-tested · Integration-tested · Independently audited · Deferred ·
Not implemented`

## Decisions (defaults applied 2026-12-12, user said "do it, keep agenda")

- Prefix: `ocx-` for all renamed ids/kinds.
- GPUI (`apps/native-gpui`): **out of scope, untouched** — being discarded.
- Licensing/attribution: out of scope per user instruction; LICENSE/NOTICE untouched.
- Saved projects: one-time alias resolvers at read boundaries (generated from
  the same mapping); originals never rewritten destructively.
- `filmcraft-main/` (donor original), `graft/`, `docs/` prose, `connector/`
  (Premiere interchange names are an external standard): untouched.

## Locked files (no parallel edits until this lands)

`data/caption-templates.ts`, `data/caption-template-apply.ts`,
`data/caption-template-types.ts`, `data/video-effects/**`,
`data/video-transitions/**`, `data/adopted-transitions/**`,
`data/effect-capability-manifest.ts`, `data/transitions.ts` (read-only check),
Rust: `rust/export/crates/evaluation/src/types/**`,
`rust/export/crates/renderer/src/vendor/**`,
`rust/engine/crates/octavius-core/src/caption_templates*.rs`.

## Keep-list (basic names — must NOT be renamed)

Transition kinds: `none fade slide wipe flip clockWipe star circle rectangle`
(`data/transitions.ts`). Generic effect kinds (gaussian-blur, sharpen,
brightness, contrast, saturation, sepia, invert, …) and generic audio DSP
kinds (compressor, reverb, chorus, …). Codemod asserts no collision with this list.

## Agenda

| # | Item | Location | State |
|---|---|---|---|
| 1 | Caption presets: rename all 31 ids; creator-branded display names replaced descriptively | `data/caption-templates.ts` | Implemented · Integration-tested |
| 2 | Video effects: rename 17 `FI:` effects (id+name), `lumetri-color` kind, `film-impact-*` categories | `data/video-effects/**`, `constants.ts` | Implemented · Integration-tested |
| 3 | Adopted transitions: `donorId`→`id` with `ocx-tr-*`, hostKinds → `ocx-*` (except basic targets), descriptions scrubbed | `data/adopted-transitions/**` | Implemented · Integration-tested |
| 4 | Legacy video transitions: `t-*` ids + kinds aligned to mapping; `film-impact-*` categories | `data/video-transitions/**` | Implemented · Integration-tested |
| 5 | TS capability layer: kind lists | `effect-capability-manifest.ts`, `video-effects/constants.ts`, snapshot validator | Implemented · Contract-tested |
| 6 | Rust core caption registry regenerated from TS (fixes 30-vs-31 drift) | `extract-caption-template-inventory.cjs` → `caption_templates_registry.rs` | Implemented · Unit-tested |
| 7 | Rust export: kind lists, dispatch match arms, GPU shader arms, preflight lists, vendor modules | `rust/export/crates/{evaluation,gpu,renderer,preflight}` | Implemented · Integration-tested |
| 8 | Desktop Tauri: verify pass-through compiles (no catalogue defs there) | `apps/desktop/src-tauri` | Implemented (verified: no catalogue defs; pass-through) |
| 9 | Tests/fixtures/specs renamed or regenerated | TS tests, `rust/export/tests`, `specs/canonical-text-schema` | Implemented · Integration-tested |
| 10 | Alias resolvers for old saved projects (captions TS+Rust core, transitions TS+Rust export, effects Rust export) | generated from mapping | Implemented · Contract-tested |
| 11 | Grep gate: old names only inside alias tables (61 hits) + deferred cosmetic file names (see Deferred) | `apps/editor-ui/src`, `rust/export/crates`, `rust/engine/crates` | Implemented (allowlisted) |
| 12 | Verification: TS typecheck + targeted tests; `cargo check` export+core; parity suites | — | Done — see Log |
| 13 | Independent audit (non-implementing pass): grep gate, alias-only old strings, line limits | — | Not started (next step for reviewer) |

## Deferred (explicitly not done)

- Lumetri panel file/component names (`panels/components/lumetri-color-panel.tsx`,
  `lumetri-color/` dir, `LumetriColorPanel`) — internal file names only; display
  name was already "Color Grading", kind is `ocx-color-grade`. Rename when convenient.
- `rust/engine/crates/octavius-core/src/effects_registry/color/lumetri.rs`,
  `lumetri.rs`, `effects_registry/film_impact.rs` file names — internal modules.
- `renderer/src/vendor/VENDOR.md` line mentioning `film-impact-lights` — kept
  verbatim because `third-party-attribution-preservation.test.ts` hashes it.
- `extract-transition-inventory.cjs` generator is pre-existing broken (reads
  `video-transitions.ts`, since split into a directory); core
  `transitions_registry.rs` was synced by codemod + header note. Fix generator later.
- FI/light duplicate effect pairs renamed as separate rows (no merges) — dedupe
  decision still open.
- GPUI mirrors — discarded product surface, untouched by design.

## Known pre-existing issues found (not caused by this rename)

- GPUI caption list has 30 presets vs TS 31 (GPUI discarded — ignore).
- Rust caption registry has 30 templates vs TS 31 (`kalakar-gfxm` added in TS, registry not regenerated) — fixed by item 6.
- ~10 duplicate effect pairs (`fi-edge-glow-fx` vs `lights-edge-glow`, etc.) — renamed as separate rows; dedupe/merge is a separate decision, recorded here, not done silently.
- Working tree was dirty at start (27 files incl. caption catalogue) on `chore/batch-457-commits`; carried onto `rename/catalogue-rebrand`. Owner of that work must expect catalogue diffs mixed in.

## Log

- 2026-12-12: Branch `rename/catalogue-rebrand` created from `chore/batch-457-commits`. Tracker created. Codemod next.
- 2026-12-12: Mapping + codemod (`scripts/catalogue-rename/codemod.py`, `mapping.json`) applied: 31 captions (aristocratic names, id+display), 17 FI effects + `lumetri-color`→`ocx-color-grade`, 112 adopted transitions (`donorId`→`id`, `ocx-tr-*` ids, `ocx-*` host kinds except basic), 34 legacy transitions, 9 category slugs, 553 `fi-*`→`ocx-*` unifications. GPUI untouched.
- 2026-12-12: Caption registry regenerated (31 templates). Alias resolvers added: TS `getTemplate`/`getTransitionDef`, Rust core `legacy_caption_template_alias`, Rust export `resolve_donor_transition_alias` (364 arms) + `canonical_effect_kind` (evaluator/bridges/effect_domain). Vendor kernel ids canonicalized to snake form; CPU_ONLY deduped against SUPPORTED (22 kinds); KNOWN_TRANSITIONS deduped (22 rows).
- 2026-12-12: Verification — TS typecheck clean; TS targeted suites 128/128; full TS suite 3965/3971 (4 pre-existing failures in files byte-identical to HEAD: color-matte ×2 untracked WIP, keyframe K1, drag contract). Rust export: 1993 passed, 2 failed (typography certification = pre-existing stale fixture, unrelated drift fields `master_volume`/`solo` + dirty-renderer PNGs; media_streaming cold-start = timing flake, passes isolated). octavius-core: 300/300. octavius-vcs effect_merge: 12/12.
- 2026-12-12: Baseline comparison proof: video effects (122) and audio effects (46) definitions identical to pre-rename baseline ignoring renamed kind/category/id fields; host transitions identical except family-map keys (fixed); adopted transitions differ only in scrubbed note text.
- Next: independent audit (item 13), then commit. NOTE: working tree also contains pre-existing parallel dirty work (~27 files from before this branch) mixed into the diff — reviewer must separate before committing.
