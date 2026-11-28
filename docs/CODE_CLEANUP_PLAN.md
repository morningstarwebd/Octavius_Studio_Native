# Code Cleanup & Production-Readiness Plan

**Canonical implementation plan:** [`Code cleanup/IMPLEMENTATION_PROGRESS.md`](Code%20cleanup/IMPLEMENTATION_PROGRESS.md)

This root file is a discoverability pointer only. The plan itself — including the non-negotiable rules, phase map (Phase 0 through Phase 6), per-finding prove-first tests and safe fixes, the avoid list, the verification protocol, and the completion-report template — lives in the `Code cleanup/` folder.

**Current assignment:** complete Phase 0 (working-tree protection and baseline), then implement P0-2 through P0-8 in small, independently verified changes. P0-1 is a separate documentation/instruction-safety change. Do not proceed to P1 until the P0 set is verified.

**Critical constraint:** the working tree contains staged deletions, modified files, and untracked additions belonging to in-flight feature work. Do not reset, stash, clean, restore, overwrite, commit, or push any of it. See Phase 0 of the canonical plan.
