# 11 — Autonomous implementation loop (run until the result is appropriate)

> **Mission.** Keep the CHECK → IMPLEMENT → VERIFY → SUPERIMPOSE → REGISTER loop running
> **until the acceptance gate in §7 is met**. Do not hand back to a human to ask a question, to
> report a partial result, or because a build/test/capture failed. Failures are inputs to the
> recovery procedure in §5, not reasons to stop.

This document is the **controller**. Volume 10 is the per-element procedure. This volume decides
what to work on next, what to do when something breaks, when to retry, when to park an element, and
exactly what "appropriate result" means.

---

## 0. The three invariants

1. **No questions.** Every ambiguity is resolved by the decision engine (§5) against the atlas,
   then recorded in `DECISIONS_GPUI_PORT.md` and acted on.
2. **No premature stop.** The loop stops only at `ACCEPTED` (§7) or a genuine blocker (§8). A
   compile error, a red test, a no-op selector, a missing rect or a failed capture are **not**
   blockers — they are recovery cases.
3. **No green without evidence.** An element is green only with its five artifacts. A checklist
   saying "Implemented", a compiling binary, or a close-looking screenshot is never sufficient.

---

## 1. Persisted state (the loop's memory)

State lives in `docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/AUTONOMOUS_STATE.json` and is rewritten **after every
iteration** (atomic write: temp file + rename). It must survive an agent restart.

```json
{
  "schema": 1,
  "startedAt": "...",
  "updatedAt": "...",
  "iteration": 0,
  "currentWp": 1,
  "currentElement": "R13_E07_text_fontsize",
  "elements": {
    "R13_E07_text_fontsize": {
      "class": "Placeholder",
      "stages": {
        "check":       { "status": "pass", "artifact": "measurements/R13_E07_check.json" },
        "implement":   { "status": "pass", "files": ["ui/text_tab.rs"] },
        "verify":      { "status": "pass", "artifact": "verify/R13_E07_test.txt" },
        "superimpose": { "status": "pass", "artifact": "measurements/R13_E07_compare.json" },
        "register":    { "status": "pass", "artifact": "PARITY_LEDGER.md" }
      },
      "attempts": 1,
      "lastError": null,
      "blockedReason": null
    }
  },
  "parityHistory": [
    { "iteration": 0, "overall": 30, "shell": 90, "panels": 20, "source": "baseline" }
  ],
  "accepted": false
}
```

`git` diff fingerprint is stored per iteration so a restart can detect whether source actually
changed (prevents the loop from "completing" an element whose edit was lost).

---

## 2. The outer loop

```text
load state (create from baseline if absent)

while state.accepted == false:

    # 1. choose work
    element = pick_next_element(state)
        # order: lowest WP first; within WP, DOM order;
        #        prefer elements with class Placeholder/Wrong model/Missing;
        #        skip elements whose stages are all pass;
        #        skip Deferred elements (native-only).

    # 2. one element through all five stages
    for stage in [CHECK, IMPLEMENT, VERIFY, SUPERIMPOSE, REGISTER]:
        try:
            result = run_stage(element, stage)      # volume 10
            record stage pass + artifact path
        except Error as e:
            category = classify(e)                  # §5
            if category == BLOCKER:
                mark element BLOCKED with reason; break
            apply_recovery(category, element, stage) # §5–6
            retry stage (max attempts per §6)
            if still failing after max:
                mark element BLOCKED; break

    # 3. measure progress
    numbers = run_measurement_driver()              # tools/autonomous_loop.mjs
    append numbers to parityHistory
    detect_meaningful_motion(state)                 # §10
    persist state

    # 4. acceptance?
    if acceptance_gate(numbers, state) == PASS:
        state.accepted = true
        run_independent_audit()
        write final report
        break

    # 5. iteration report (§11), then loop immediately — no human pause
```

The loop never sleeps waiting for a human. It may sleep only for a build/capture process it is
waiting on.

---

## 3. `pick_next_element` policy

| Priority | Rule |
|---:|---|
| 1 | Unfinished elements in the **lowest WP** (WP-1 … WP-10) |
| 2 | Within a WP: DOM order, so shared state stays stable |
| 3 | Within the same position: worse classification first — `Missing > Wrong model > Placeholder > Wrong geometry > Near` |
| 4 | Elements with a failing stage in a previous iteration |
| 5 | Never pick a `Deferred` (native-only) element |
| 6 | If all non-deferred elements are green → go to acceptance |

Parent panels are processed before their children so the container exists before its buttons.

---

## 4. Inner loop recap (one element)

For each element, volume 10 §1 applies verbatim:

- **CHECK** — complete the 12-field card, assign class, write the delta spec.
- **IMPLEMENT** — typed DTO, ≤320-line module, remove static literals, `cargo check`.
- **VERIFY** — green tail + a reddening mutation.
- **SUPERIMPOSE** — fresh dual-viewport captures, rect pair ≤1 px, explained MAE.
- **REGISTER** — ledger row with eight-state status and evidence paths.

If a later stage fails, the element returns to the stage where the missing evidence originated —
never advance with a note like "will fix later".

---

## 5. Error taxonomy and autonomous recovery

| Category | Symptom | Autonomous recovery (no human) | Max attempts |
|---|---|---|---:|
| `BUILD` | `cargo check` red | Read compiler diagnostic; fix types/imports/borrow/lifetime; re-run `cargo check` | 3 |
| `TEST_ASSERT` | guard stays green when broken | Rebuild the assertion to target the discriminating invariant; re-run mutation | 2 |
| `TEST_RED` | targeted test fails | Root-cause vs source; fix DTO/renderer; re-run; never weaken the test to pass | 3 |
| `SELECTOR` | React action returns no-op / element not found | Re-probe DOM (pattern: `tools/probe_tabs.mjs`), record correct selector, update `react_capture.mjs`, re-capture | 3 |
| `INJECTION` | editor empty after injection | Re-check storage quirks (non-blob src, `mediaAssets` array, `text://`/`caption://` token); ensure reload; re-inject | 2 |
| `CAPTURE` | GPUI window/capture not found | Check binary mtime vs newest source; rebuild if stale; relaunch with `OCTAVIUS_GPUI_VERIFY`; re-capture | 2 |
| `GEOMETRY` | rect >1 px after align | Re-measure both sides; re-derive from React source/clean state; if proportions genuinely differ, record new `Wrong geometry` rect and re-implement | 3 |
| `METRIC` | suspiciously clean number (exact 0 / perfect parity) | Root-cause rect pair, resampling, and whether crops are of the same surface; never accept the number | 2 |
| `ANIMATION` | needs `backdrop-blur`/`clip-path`/FLIP | Implement closest native approximation; record exact deviation in `DECISIONS_GPUI_PORT.md`; continue | 1 (recorded) |
| `NATIVE_ONLY` | real import/preview/waveform/silence | Mark `Deferred` with exact blocker string; continue with next element — **not** a failure | — |
| `BLOCKER` | genuine unrecoverable issue | Write blocker report (symptom, tried, hypotheses), park element, continue independent elements | — |

**Never** treat "need to ask the user", "unclear selector", "slow build", or "compile error" as
`BLOCKER`. Those are always `SELECTOR`/`BUILD`/etc.

---

## 6. Retry policy and backoff

- Attempts are counted **per stage per element** and stored in state.
- Before each retry, **erase the partial artifact** from the failed stage (a stale blend or test
  tail is a false green on the next pass).
- Backoff is only for process sleeps (build/capture settle), never for decision-making.
- After max attempts: mark `BLOCKED` with the last error and the full attempt log; move to the next
  element. A blocked element is revisited once after every full WP sweep.
- If three consecutive iterations advance **no** stage anywhere, trigger §10 (meaningful-motion
  check) before continuing.

---

## 7. The "appropriate result" — acceptance gate

The loop exits only when **all** of these are true:

1. Every element in the ledger is green (`Implemented · Unit-tested · Contract-tested ·
   Integration-tested · Independently audited`) **or** `Deferred` with a recorded native blocker.
2. Measured overall parity **≥ 85%**, and ≥ 90% for shell / navbar / panel frames.
3. Text / Subtitle / Recording group **≥ 85%** (from ~10% baseline).
4. Context menus: **100%** of rows, rects and z-values (with Label z re-measured).
5. Expansion animation has an implemented approximation with a recorded deviation.
6. All rects within **1 px** at both viewports; strings and control counts exact.
7. `GPUI_PORT_CHECKLIST.md` statuses match source — no unsupported `Implemented`.
8. Quirks still reproduced; stubs still stubbed; source-only controls still absent.
9. `cargo check`, targeted tests, affected-crate tests and final workspace suite pass with
   **verbatim tails** in `verify/`.
10. An independent session audits source + screenshots and signs off in
    `docs/20_SUBSYSTEM_SPECS/Version_control_subsystem/maintenance_documentation/`.

A number is never rounded up to meet a threshold. If parity is 84.6%, the gate fails and the loop
continues.

---

## 8. Stop conditions (genuine blockers only)

The loop may stop **only** when one of these is written down:

- `ACCEPTED` — §7 passed and audit signed off.
- A guard cannot redden after two rebuilds **and** the element is not needed for any ≥85% surface
  (park it, finish the rest, then stop with it `Deferred` + reason).
- A rect cannot be matched within 1 px after three independent re-measures **and** source
  re-derivation — park with blocker report.
- A native-only surface requiring the real Tauri shell — always `Deferred`, never a stop.
- Explicit human instruction to stop.

Everything else — including "we have been running a long time" — is not a stop condition.

---

## 9. Resume after interruption

1. Load `AUTONOMOUS_STATE.json`.
2. Compare stored git fingerprint with `git diff` — if source changed externally, re-run CHECK for
   affected elements (their evidence is stale).
3. Delete any stage artifact whose file mtime is older than its source edit.
4. Resume at `currentElement`/`currentStage` with the stored attempt count.
5. Append a `resume` event to the state log; never restart the whole WP from scratch.

---

## 10. Meaningful-motion check (anti-spin)

Every iteration must either:
- advance at least one stage, **or**
- produce a new measurement that changes a parity number, **or**
- write a recorded deviation/blocker.

If none of these happened for three consecutive iterations:
1. stop choosing new elements;
2. root-cause the loop itself (driver broken? artifact check wrong? stage falsely green?);
3. fix the driver/artifact detection;
4. resume.

A loop that "runs" without advancing is a defect, not progress.

---

## 11. Reporting format (every iteration)

Report exactly:
1. element and WP;
2. stage attempted and result;
3. files changed;
4. architecture rules affected;
5. commands executed (verbatim);
6. results with verbatim tails;
7. error category + recovery applied (if any);
8. known limitations;
9. remaining work;
10. **measured parity before and after**, with the source of each number.

Classify every claim with: `Implemented · Unit-tested · Contract-tested · Integration-tested ·
E2E-tested · Independently audited · Deferred · Not implemented`.

---

## 12. Driver usage (mechanical stages only)

`tools/autonomous_loop.mjs` performs the **measurable** parts of the loop — it scans evidence
artifacts, computes per-element completeness and parity, emits `AUTONOMOUS_STATE.json`, and prints
the next element to work on. The reasoning stages (CHEC/IMPLEMENT) are performed by the coding
agent using volume 10.

```bash
# initialize state from the current evidence
node docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/tools/autonomous_loop.mjs --init

# after every element / every WP: re-measure and print the next element
node docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/tools/autonomous_loop.mjs --step

# check the acceptance gate without modifying state
node docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/tools/autonomous_loop.mjs --gate
```

Exit codes: `0` = still looping (next element printed), `2` = `ACCEPTED`, `1` = driver error.
An agent orchestrating the loop simply runs `--step`, reads the printed next element, executes
volume 10 for it, then runs `--step` again — repeating until exit code `2`.

---

## 13. Human handoff

The only legitimate handoff is at `ACCEPTED` (with the full report and audit sign-off) or at a
written blocker report. Do not hand back intermediate results "for review". Do not ask which WP to
do next — §3 decides. Do not ask whether a quirk should be fixed — quirks are reproduced. Do not
ask whether to implement a native-only surface — it is `Deferred`.
