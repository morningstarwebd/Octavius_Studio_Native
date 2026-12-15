# Linked Redo Qualification Report

## Verdict

One keyboard undo restores exact baseline state.
One keyboard redo restores exact post-edit state.
Created lanes reappear with identical identities.
Link relationship grp1 survives undo redo cycle.
History availability flips correctly each step here.
No production code changes occur here.

## State Snapshots

| Step | ClipA track | ClipAA track | can_undo | can_redo |
|---|---|---|---|---|
| Baseline | track-v2 | f9bb5799d91d450a82491 | true | false |
| Post-edit | 24f7d56a0e0744f9897e7 | 2a3ad519cbc64bcca10f5 | true | false |
| After undo | track-v2 | f9bb5799d91d450a82491 | true | true |
| After redo | 24f7d56a0e0744f9897e7 | 2a3ad519cbc64bcca10f5 | true | false |

1. VERIFIED: baseline ClipA sits on track-v2. [verify/stage1redo-results.json]
2. VERIFIED: baseline ClipAA sits on f9bb lane. [verify/stage1redo-results.json]
3. VERIFIED: post-edit ClipA sits on created lane. [verify/stage1redo-results.json]
4. VERIFIED: post-edit ClipAA sits on created lane. [verify/stage1redo-results.json]
5. VERIFIED: undo state equals baseline exactly here. [verify/stage1redo-results.json]
6. VERIFIED: redo state equals post-edit exactly here. [verify/stage1redo-results.json]
7. VERIFIED: created lane IDs identical after redo. [verify/stage1redo-results.json]
8. VERIFIED: link grp1 intact at every snapshot. [verify/stage1redo-results.json]
9. VERIFIED: positions stay 0 to 20000 both clips. [verify/stage1redo-results.json]
10. VERIFIED: bystander clips B and C unchanged throughout. [verify/stage1redo-results.json]

## Interaction Evidence

| Item | Value |
|---|---|
| Drag dy | -40 px |
| Lane delta | -36 px |
| Press point | 601, 670 |
| Undo keys | Ctrl+Z |
| Redo keys | Ctrl+Shift+Z |

11. VERIFIED: drag press hits ClipA verified rect. [verify/stage1redo-results.json]
12. VERIFIED: keyboard undo flips can_redo true here. [verify/stage1redo-results.json]
13. VERIFIED: keyboard redo flips can_redo false here. [verify/stage1redo-results.json]
14. VERIFIED: one undo removes both created lanes. [verify/stage1redo-results.json]
15. VERIFIED: one redo recreates both created lanes. [verify/stage1redo-results.json]
16. INFERRED: earlier inert undo traces to mirror timing.
17. UNKNOWN: redo after mirrored batch delay here.

## Transaction Path

18. VERIFIED: batch commits as one native entry. [timeline-drag-session.ts:464]
19. VERIFIED: companion creation records mirror commands. [timeline-drag-session.ts:359]
20. VERIFIED: shell undo queries native stack first. [native-history-actions.ts:34]
21. VERIFIED: applied true hydrates Rust project truth. [native-history-actions.ts:54]
22. VERIFIED: gate diff stays empty here. [delivery.rs:10]
23. VERIFIED: Phase1b hunk remains untouched here. [state transport.rs:227]

## Disposition

24. VERIFIED: linked cross-track edit is atomic transaction.
25. VERIFIED: undo redo cycle restores complete state.
26. UNKNOWN: overlap overshoot classification remains open.
27. No further history investigation follows here.
