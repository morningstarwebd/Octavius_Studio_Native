# 04 — Logic Preservation Ledger ("Never Miss Anything")

## 1. Method

1. Every source file is registered in `02_DATASETS/file-inventory.json` (68 records, id `F-…`).
2. Every atomic behavior is registered in `02_DATASETS/logic-inventory.json` (120 records, id `L-…`).
3. Every test that must exist is registered in `02_DATASETS/test-cases.json` (156 records, id `T-…`).
4. Every `L-…` record points to a target Rust module (`M-…`) and at least one test id, unless it is explicitly dropped.
5. A work package may close only when all its `L-…` items are implemented and their tests pass.

The datasets are the authority; this document is the human-readable view.

## 2. Coverage counts

| Dimension | Count |
|---|---|
| Source files inventoried | 68 |
| `caption_engine/` files | 25 |
| `backend/` files | 9 |
| `tests/` files | 2 |
| `frontend/` files (all dropped) | 26 |
| Root support files | 5 |
| Runtime data folders | 1 |
| Logic items | 120 |
| Test cases | 156 |
| Target modules | 27 |
| Locked decisions | 12 |
| Open decisions | 6 |

## 3. Coverage by source file (logic items)

| Source file | Logic ids | Action |
|---|---|---|
| `caption_engine/main.py` | L-001…L-010, L-120 | port |
| `caption_engine/config.py` | L-011…L-014 | port / drop legacy |
| `caption_engine/audio.py` | L-015…L-018 | port (L-016/L-018 dropped) |
| `caption_engine/quality_estimator.py` | L-019…L-023, L-118 | port |
| `caption_engine/transcriber.py` | L-024…L-026 | replace |
| `caption_engine/lang_detector.py` | L-027…L-032 | port |
| `caption_engine/preprocessor.py` | L-033…L-035 | port |
| `caption_engine/llm_judge.py` | L-036…L-041 | replace (prompts ported) |
| `caption_engine/lm_check.py` | L-042…L-045 | port |
| `caption_engine/dual_scorer.py` | L-046…L-051 | port |
| `caption_engine/normalizer.py` | L-052…L-054 | port |
| `caption_engine/confidence.py` | L-055…L-058, L-117 | port + compat flag |
| `caption_engine/chunk_merger.py` | L-059…L-063 | port |
| `caption_engine/sentence_splitter.py` | L-064…L-068 | port |
| `caption_engine/aligner.py` | L-069…L-074 | replace |
| `caption_engine/alignment_models.py` | L-075…L-079 | replace |
| `caption_engine/alignment_validator.py` | L-080…L-084, L-119 | port |
| `caption_engine/drift_clamp.py` | L-085…L-088 | port |
| `caption_engine/hallucination_guard.py` | L-089…L-093 | port |
| `caption_engine/power_detector.py` | L-094…L-098 | port (LLM path dropped) |
| `caption_engine/retry.py` | L-099…L-102 | port |
| `caption_engine/cache.py` | L-103…L-105 | defer (feature flag) |
| `caption_engine/logger.py` | L-106…L-110 | port |
| `caption_engine/renderer.py` | L-111…L-113 | **dropped (D-11)** |
| `backend/**` | L-114…L-116 | dropped / fragment preserved |

## 4. Behavior categories

| Category | Meaning | Examples |
|---|---|---|
| `orchestration` | sequencing, progress, gating | L-001, L-002, L-009 |
| `media` | audio decode, chunk, metrics | L-015, L-019 |
| `inference` | model calls, prompts, fallbacks | L-024, L-036, L-075 |
| `text` | language, cleanup, merge, split | L-027, L-033, L-059 |
| `scoring` | scores and thresholds | L-042, L-050, L-056 |
| `alignment` | timestamps, drift, validation | L-069, L-085, L-080 |
| `power` | power-word selection | L-094…L-098 |
| `render` | SRT/VTT — all dropped | L-111…L-113 |
| `config` | constants and lists | L-011…L-014 |
| `observability` | logs and metrics | L-102, L-106…L-110 |
| `transport` | HTTP/WS — all dropped | L-114…L-116 |
| `bug_compat` | known source quirks | L-055, L-057, L-117…L-120 |

## 5. Bug-compatibility register

| Id | Source behavior | Target handling | Flag |
|---|---|---|---|
| B-01 / L-055 / L-117 | confidence compares `'hi'/'bn'/'en'` but detector emits `'hindi'/'bengali'/'english'` → always 0.72 | preserve as default; fix available | `confidence_language_bug_compat` (default `true`) |
| B-02 / L-057 / L-118 | `confidence_delta` key never present | preserve no-op | same flag |
| B-03 / L-119 | `repeat_ngram_check` never called | port function, keep uncalled | n/a |
| B-04 / L-105 | `ContentCache` unused | feature flag, default off | Cargo feature `content-cache` |
| B-05 / L-114 | `words_per_line` accepted but unused | drop parameter | n/a |
| B-06 / L-065 | `split_at_pauses` stub | keep as documented no-op extension point | n/a |
| B-08 / L-046 | silent fallback to keyword scoring | explicit `ScoringMode` enum | n/a |
| B-09 / L-063 | wrong return annotation | typed `MergedOutput` | n/a |
| B-10 / L-018 | `.wav` with MP3 flags | dropped with ffmpeg | n/a |
| B-11 / L-095 | unused `POWER_WORD_MAX_TOKENS` | dropped with LLM power path | n/a |
| B-12 / L-096 | rate-limit sleeps | removed (performance change, not quality) | n/a |
| B-13 / L-120 | empty chunks skip logging | preserved | n/a |
| B-14 / L-008 | Hinglish bypasses several gates | preserved exactly | n/a |
| B-15 | README/frontend drift | not propagated | n/a |

**Rule:** a bug fix is never bundled with a port. It requires its own decision record and a `fix-behind-flag` logic item.

## 6. Dropped behaviors (explicit, with owner decision)

| Behavior | Decision | Reason |
|---|---|---|
| Video upload, job queue, SQLite, REST, WebSocket, health check | D-02 | in-process editor integration |
| ffmpeg extraction, temp chunk files | D-12 | timeline supplies audio; pure-Rust decode |
| SRT/VTT rendering, bold `<b>` wrapping, subtitle burn-in | D-11 | editor owns caption layers and export |
| Per-segment LLM power-word calls, rate-limit sleeps | D-06 | deterministic rules, offline |
| Frontend UI (26 files) | user scope | editor UI replaces it |
| `ContentCache` | O-02 | unused in source; kept behind feature flag |
| `global_consistency_pass` call in orchestrator | source design | source deliberately omitted it; function itself ported |

## 7. How to verify coverage at implementation time

Run from the repo root (read-only check):

```powershell
$base = 'docs/20_SUBSYSTEM_SPECS/CAPTION_ENGINE_OFFLINE_PORT/02_DATASETS'
$files  = (Get-Content "$base/file-inventory.json"  -Raw | ConvertFrom-Json).files
$logic  = (Get-Content "$base/logic-inventory.json" -Raw | ConvertFrom-Json).items
$tests  = (Get-Content "$base/test-cases.json"      -Raw | ConvertFrom-Json).tests
$modules= (Get-Content "$base/target-modules.json"  -Raw | ConvertFrom-Json).modules

"files=$($files.Count) logic=$($logic.Count) tests=$($tests.Count) modules=$($modules.Count)"

# Every logic item must point to an existing target module and existing tests
$moduleIds = $modules.id
$testIds   = $tests.id
$logic | Where-Object {
  $_.target_module -notin $moduleIds -or
  ($_.test_ids | Where-Object { $_ -notin $testIds }).Count -gt 0
} | Select-Object id, target_module
```

Expected result: no rows in the final listing. Any row means the ledger is broken and the work package must not close.

## 8. Acceptance rule per work package

A work package closes only when:

1. All its `F-…` files have a recorded action.
2. All its `L-…` items are `implemented` (or explicitly `dropped` with a decision id).
3. All referenced `T-…` tests exist and pass at the required level.
4. Parity items (`parity_required: true`) pass the golden fixtures.
5. The eight-state status is recorded in the implementation report (repo §16).

No work package may be marked complete on "compiles" or "unit tests pass" alone.
