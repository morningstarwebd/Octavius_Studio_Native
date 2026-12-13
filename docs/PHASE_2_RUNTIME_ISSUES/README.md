# Phase 2 Runtime Issues — Evidence Bundle

Organized: 2026-12-12. One folder for all Phase 2 runtime issues (11 raised),
their investigation tracker, code analysis, and supporting evidence files.

## Contents

| File | What it is |
|---|---|
| `01_ISSUES_TRACKER.md` | Master issue tracker, Issues 1–11 (Codex investigation version; sole edited original lives in the codex worktree — this is its organized copy) |
| `02_CODE_ANALYSIS.md` | Independent code-level re-verification (OpenCode): divergence per issue with file:line evidence + implementation plan |
| `03_RUNTIME_ATTEMPT_REPORT.md` | Original desktop runtime attempt report (commits `9b3701d` / `188b9d771` lineage): two OOM launches, no UI |
| `04_PHASE_2A_PROJECT_NAME_REPAIR.md` | Phase 2A Project Name repair report (copy; original also at `docs/PHASE_2A_PROJECT_NAME_REPAIR.md`) |
| `05_PHASE_2B_COLOR_MATTE_REPAIR.md` | Phase 2B Color Matte repair report (copy; original also at `docs/PHASE_2B_COLOR_MATTE_REPAIR.md`) |
| `evidence/` | Machine evidence collected during the successful diag runtime session |

## Issue → evidence map (detail inside 01_ISSUES_TRACKER.md)

| # | Issue | Key evidence in this folder |
|---|---|---|
| 1 | Play/pause intermittently does nothing | `evidence/tauri-codex-issue1.log` (0 decode timeouts in Codex trial); `evidence/tauri-prod3.log` (decode timeouts in earlier session) |
| 2 | Delete/add track inaccurate | Tracker §2 (Codex code reading; live repro inconclusive) |
| 3 | Adjustment Layer shrinks video | Tracker §3 + `02_CODE_ANALYSIS.md` §Issue 3 (preview-vs-export divergence) |
| 4 | Color card in Effect Controls | Tracker §4; code-verified in `02_CODE_ANALYSIS.md` |
| 5 | In/Out + pre-bake | Tracker §5 |
| 6 | Cut tool imprecise | Tracker §6 |
| 7 | Minimized browser pill | Tracker §7 (user screenshot in session record) |
| 8 | Text/caption presets | Tracker §8 |
| 9 | Sequence Settings updation | Tracker §9 |
| 10 | Navbar menu options | Tracker §10 (user menu screenshots in session record) |
| 11 | Export speed + settings fidelity | Tracker §11; `evidence/exported-video.mp4`, `evidence/frame-check-1822.png` (pixel proof: (58,130,244) vs target (59,130,246)) |

## Hash baselines (verify before/after any run)

- Original UAT project: `8814C4F039061EC6ED968C706035AE49AFB2DCBC35615AA6A0264B738FDD0CA5`
  (`C:\Users\jishu\Documents\Octavius_Independent_UAT_001\Projects\UAT001_Baseline.octavius`)
- Real shared preview-cache index, current: `76E6B29FC7261388B51CF6202890694B9F64D2DA4199C448E9270072FEBE96C4`
  (recorded originally as `5551C9F6C2A7F5459CEABBEBFC957A292CB96977E1F53B285F03331D829DFBC0`;
  changed 2026-12-12 17:18 by an unidentified run, same size — flag any further change)

## Notes

- User screenshots referenced in the tracker live in the working session record;
  machine-generated evidence (logs, frames, exported video) is copied into `evidence/`.
- Diag project/export originals remain under
  `C:\Users\jishu\.codex\diagnostics\octavius-phase2-20261212\Projects\`
  (`Phase2NameTest.octavius`, SHA-256 `7AF13BA7…6EAAE7C3A` at last check).
- Nothing in this folder is staged or committed yet.
