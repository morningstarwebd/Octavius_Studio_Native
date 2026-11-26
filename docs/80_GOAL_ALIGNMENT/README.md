# Goal-alignment audit — native-only end product

**Date:** 2026-11-26
**Scope:** read-only audit of `Readme.md` plus targeted source checks, followed by
documentation-only fixes to the README and a small dead-code removal in the editor bridge.
**Source of truth:** the code and tests. The README is a summary, including this folder.

---

## The goal used for every judgement

1. The end product is **one compiled native application built from source**, inside Tauri.
2. The Tauri wrapper stays — it is the window that holds the React UI.
3. There is **no separate web product** planned.
4. **No end-user feature or user experience may be destroyed.**
5. Only things with **no remaining use** are candidates for removal.

Anything that is merely *incomplete* (a switch that is off, a proof not yet recorded,
an unfinished feature) is a **fix item**, not a removal item. Deleting it would hide a
defect rather than solve it.

---

## Verdict summary

| Bucket | Meaning | Count | Action |
|---|---|---:|---|
| 1 — Safe to remove/rewrite | Dead wording or stale diagrams; zero user impact | 8 spots in the README | Applied to `Readme.md` |
| 2 — Must fix, do not remove | Blockers to producing a working native app from source | 11 items | Fix, never disable the guard |
| 3 — Keep | Real user features or intentionally deferred features | 9 items | Do not touch |
| 4 — Audit first | Cannot be called safe without a caller check | 7 items | Investigate before deciding |

The single code removal already performed is recorded in
[`05_CODE_CHANGE_RECORD.md`](05_CODE_CHANGE_RECORD.md): the selectable `mirror`
authority mode and its URL/console switches were deleted from
`apps/editor-ui/src/features/editor/bridge/native-authority.ts`.

---

## Files in this folder

| File | Contents |
|---|---|
| [`01_SAFE_TO_REMOVE.md`](01_SAFE_TO_REMOVE.md) | Every README spot that could be removed or rewritten, with reasoning and the exact change made |
| [`02_MUST_FIX.md`](02_MUST_FIX.md) | Contradictions with the goal that block a working native release — fixes, not deletions |
| [`03_KEEP.md`](03_KEEP.md) | Things that look like web leftovers but are user features — do not remove |
| [`04_AUDIT_FIRST.md`](04_AUDIT_FIRST.md) | Suspicious items that need a caller audit before any removal verdict |
| [`05_CODE_CHANGE_RECORD.md`](05_CODE_CHANGE_RECORD.md) | The one code change made, with verification evidence and limits |

---

## How to read the line numbers

Line numbers in the detail files point at `Readme.md` as it stood at the audit revision
(`8e384f78f`, 2026-11-25) **before** the safe edits were applied. After the edits, locate
items by section heading and quoted text instead — the text is authoritative, the number is
a historical anchor.

---

## Honest status

- Read-only analysis of the full README: done.
- Targeted source checks: `preview_default.rs`, `state/core.rs`, the legacy export client
  references, and the working-tree status.
- Documentation fixes: applied to `Readme.md` (see `01_SAFE_TO_REMOVE.md`).
- Code removal: applied (see `05_CODE_CHANGE_RECORD.md`).
- Items in buckets 2 and 4: **not done** — they are recorded for separate, verified work.
- No commit was made.
