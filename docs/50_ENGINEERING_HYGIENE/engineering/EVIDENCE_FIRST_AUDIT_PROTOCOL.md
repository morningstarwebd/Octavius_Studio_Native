# Evidence-First Audit Protocol

Status: **active engineering standard**
Scope: all Octavius Studio implementation work — native engine, VCS, Tauri shell,
editor UI, storage, and every task that claims to be "done".

## 1. The rule

**Implementation is not completion. Verified execution is completion.**

A task is complete only when there is independently inspectable evidence that the
change exists, builds, runs, and behaves as claimed — plus an explicit list of
what remains unresolved. A narrative report is not evidence. A convincing table
is not evidence unless the commands that produced it are reproducible.

If you did not run it in this task, say so. Never present a value you did not
observe as an observed value.

## 2. The eight evidence states

Every task status must name one or more of these **separately**. One state never
implies another.

| State | Means |
|---|---|
| **Implemented** | The source change exists in the working tree. |
| **Unit-tested** | A unit test exercises the function/type in isolation and passes. |
| **Contract-tested** | A contract test exercises the interface/capability boundary and passes. |
| **Integration-tested** | Two or more modules interact correctly under test. |
| **E2E-tested** | A realistic user workflow runs end-to-end, including restart where relevant. |
| **Independently audited** | Someone/something other than the implementer inspected the source and re-executed the evidence. |
| **Deferred** | Explicitly out of the current slice, with a reason. |
| **Not implemented** | Absent. Do not describe it as done. |

Corollary: *compiles* ≠ integrated; *functions exist* ≠ wired; *unit test* ≠ E2E;
*crash test* ≠ power-loss safety.

## 3. Runtime evidence tiers (never interchangeable)

When a claim involves the running application, state which tier produced it:

| Tier | Description |
|---|---|
| T1 | Unit test — no process. |
| T2 | Integration test — modules, no UI. |
| T3 | Mocked/harness UI — not the real editor. |
| T4 | Real app, **native command invoked over the real IPC bridge**. |
| T5 | Real app, **real pointer/keyboard gesture**, observed in the running editor. |

A T4 result may not be reported as a "GUI test". A T5 claim requires that the
editor was actually launched and observed. A unit test, a native command
invocation, a mocked UI and a real editor interaction are four different levels
of evidence and must be labelled as such.

## 4. Required evidence per task

| Requirement | Minimum artifact |
|---|---|
| Repository changes | `git status --short`, `git diff --stat`, and the actual diff for the touched files |
| Build | The exact command, its exit code, and the built artifact's path/size/hash |
| Tests | The exact command and the raw pass/fail summary (counts must match the run) |
| Application launch | Process creation: PID, executable path, launch command |
| Runtime operation | The harness or gesture used, and its tier (§3) |
| Runtime result | Captured output/diagnostics: IDs, paths, sizes, hashes, timings |
| Performance | Raw measurements, workload description, measurement method, and sample count |
| Cleanup | Process list, temp-file count, staging-husk count after the run |

Measurements must be reported as measured, not as hoped. Single-sample timings
are labelled as such; a percentage is not claimed from one run.

## 5. Audit procedure (read-only)

An audit verifies; it does not implement. During an audit:

1. Inspect `git status`/`git diff` and the actual source of the claimed change.
2. Trace the production call path (not just the new function).
3. Re-run the tests against the current tree; record exit codes and counts.
4. Rebuild the real artifact; record its hash.
5. Launch the real application and exercise the workflow at the claimed tier.
6. Inspect the resulting artifacts (content hash, size, cleanup).
7. Reproduce any performance comparison with identifiable binaries.
8. Report every discrepancy between the claim and the observation.

Do not modify the implementation during an audit. Preserve the working tree.

## 6. Reporting template

```
## Task <id> — <title>

### Status by evidence state
Implemented: yes/no · Unit: n/n · Contract: n/n · Integration: yes/no
E2E: yes/no (tier T?) · Independently audited: yes/no · Deferred: … · Not implemented: …

### Changes
<files + one-line rationale each>

### Evidence
<commands + exit codes + counts; PIDs; artifact hash/size; raw measurements>

### Findings
<defects/gaps found, each with severity and the evidence that shows it>

### Remaining limitations
<what is not proven, and why>
```

## 7. Anti-patterns (reject these)

- A completion report with no command output.
- Reused or copy-pasted logs presented as a fresh run.
- "Real shell tested" when only a native command was invoked over IPC.
- A performance percentage from a single sample, or a number that changes sign
  on re-run.
- "Crash-safe" from a clean-shutdown test.
- "Fixed" when the failure mode was not reproduced first.
- Declaring acceptance while a known gap is unlisted.

## 8. Independence

Where feasible, the implementing agent and the auditing agent must be different.
When they are the same session lineage, say so: the audit can still add value by
re-executing from scratch, but it does not establish independent provenance.

## 9. Close the loop, don't loop forever

Once the core objective is verified, do not keep re-proving it. Convert each
finding into a narrowly scoped closure item, fix it, verify the fix, record the
remaining limitations, and accept. Endless verification is its own failure mode.