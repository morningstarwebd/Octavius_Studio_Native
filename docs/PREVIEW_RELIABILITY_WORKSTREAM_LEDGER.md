# Preview Reliability Workstream — Completion Ledger

Branch: `fix/preview-and-performance-issues`.
Baseline HEAD before this workstream: `8a82ab9f7`.

## Step 3 — Generation and cancellation ownership

Status: Implemented · Tested · Independently audited · Remediated · Accepted.

Commit: `fix(preview): isolate generation and cancellation ownership`.

Main changes:
- Live and still cancellation tokens are separate; a new still supersedes only the previous still token.
- Still generation moves use a coordinated bump that invalidates armed preroll and wakes workers.
- Publish-time identity revalidation is serialized with generation/revision transitions by a shared publish gate; analysis tap occurs only after the publish decision.
- Provider cancellation injection is restricted to private-provider contexts (historical preview).

Verification: targeted `worker_clock_tests` 30/30; full shell library 1083 passed, 0 failed, 1 ignored. Independent audit: no BLOCKER/HIGH/MEDIUM findings after remediation.

## Step 4 — Rational FPS and time consistency

Status: pending.

## Step 5 — Stream lifecycle and decoder configuration

Status: pending.

## Step 6 — Playback diagnostics and analysis synchronisation

Status: pending.
