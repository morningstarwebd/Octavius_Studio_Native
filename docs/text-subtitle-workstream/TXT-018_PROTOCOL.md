# TXT-018 — Non-negotiable evidence and integrity protocol

Mandatory — no exceptions. Permanent record for every subsequent audit and
implementation task in the Text/Subtitle workstream. TXT-018 is an
investigation and verification campaign: **no implementation changes** during
the initial campaign (no source, formula, preset, fixture, golden,
architecture, configuration or test-expectation changes). Defects found are
documented with reproduction, root cause (proven vs hypothesis), affected
surfaces, severity, evidence, dependencies, proposed correction and required
regression/acceptance tests. Implementation waits for explicit authorisation
and then follows red-first discipline.

## 1. No shortcuts
No skipping files/components/renderers/suites/stages; no filename-based
assumptions; compilation ≠ functional correctness; unit tests ≠ integration/
runtime/visual correctness; computed CSS ≠ rendered pixels; export exit 0 ≠
correct video; no single convenient fixture where multiple configurations are
supported; no omitted hard/failing cases; no coverage reduction; no
expectation edits or golden regeneration to conceal discrepancies; no
disabling/skipping/weakening/deleting tests for green gates; no claiming an
operation was performed when it was not. Uncompletable items get the exact
limitation recorded.

## 2. Zero fabrication
Every claim traceable to: exact file paths + line ranges; actual commands +
exit codes + test counts; build logs + verified identities; runtime
observations; screenshots/recordings/pixel measurements; inspected exported
files; reproducible benchmarks; SHA-256 of evidence. Missing evidence =
NOT TESTED. Incomplete = PARTIAL. Contradictions are reported and
investigated, never defended away.

## 3. Evidence classification (dimensions kept separate)
PASS / FAIL / PARTIAL / NOT TESTED / UNSUPPORTED, per dimension:
(1) source (2) unit (3) contract/golden (4) integration (5) browser runtime
(6) native runtime (7) visual/pixel (8) export (9) performance.
A PASS in one dimension never promotes another. Source inspection alone never
earns runtime PASS.

## 4. End-to-end verification
Trace and test the real pipeline: input → canonical properties → state/
persistence → serialization → evaluation → render IR → native/browser
rendering → compositing → final output. Animation needs frames over time.
Fonts need file identity and shaping behaviour, not name strings. Export
needs the actual output file inspected (frames, timing, text, effects).

## 5. Reproducibility and source identity
Record HEAD, working-tree state, source/build identity, BUILD_ID,
environment, fixture identity, commands, evidence paths + SHA-256. Evidence
from different builds is never merged into one run. Source change ⇒ prior
evidence belongs to the prior identity and affected verification re-runs.
Append-only ledger preserved; history never rewritten.

## 6. Red-first (when correction is authorised)
Failing test/reproducible observation first → record failure → smallest
justified correction → new test passes → relevant regressions → broader
gates → runtime/visual verification. No manufactured red tests; historical
failures preserved.

## 7. No unauthorised implementation
See header. Opportunistic fixes prohibited.

## 8. Independent evidence review
Preserve actual artifacts; explain what each demonstrates; cross-check
source calculations vs DOM vs pixels vs browser vs native vs export frames.
Disagreements are investigated, not cherry-picked.

## 9. No premature completion
Compilation, golden pass, build success, clean ledger or a thorough-looking
document do not declare the system complete. Untested/partial behaviour
stays visible until verified or explicitly dispositioned.

## 10. Honest final report
Inspected vs executed vs passed/failed/partial/not-tested/could-not-test,
with limitations, contradictions and exact supporting evidence. Nothing
hidden in appendices or footnotes.

**Governing rule:** a truthful FAIL beats an unsupported PASS; a documented
NOT TESTED beats an invented verification; a complete unresolved-problem
list beats a polished concealment. Investigated ≠ Verified ≠ Completed.

## Machine-verifiable barriers (required proof)
| Barrier | Proof |
|---|---|
| Test execution | raw logs, exit codes, test counts |
| Source inspection | inventory + inspected-file manifest |
| Build identity | source hash, HEAD, BUILD_ID, verification result |
| Golden testing | before/after comparison, fixture provenance |
| Visual testing | original captures, SHA-256, resolution, methodology |
| Export testing | actual video, metadata, decoded-frame inspection |
| Animation testing | frame evidence at defined timestamps |
| Completion | every requirement mapped to evidence + disposition |

"All tests passed" without command + log + count + exit code is not accepted.
