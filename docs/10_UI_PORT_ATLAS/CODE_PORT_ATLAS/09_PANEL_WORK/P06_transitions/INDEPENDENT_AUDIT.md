# P06 — independent audit (fresh session)

A separate general agent inspected the source read-only. Verdict was **FAIL** with two
high-severity defects, two medium, three low and one process gap. All code defects were
remediated and re-verified; the process gap is closed by this record.

| # | Severity | Finding | Disposition |
|---|---|---|---|
| 1 | **high** | The browser applied GPUI donor ids (`cross_dissolve`) verbatim. React dispatches `hostKind` (`cross-dissolve`); 85/112 ids contain underscores, so the requested transition kind was silently degraded by the renderer. | **Fixed** — new `ui/transition_catalog.rs` ports all 111 available donor→hostKind pairs from `catalog-{base,extended,legacy}.ts`; `on_row_click` dispatches `host_kind_for(item.id)`. Mutation `cross_dissolve → cross_dissolve` RED, restored GREEN. |
| 2 | **high** | Delete with a mixed selection removed only the first transition and never deleted selected clips (React's toolbar does both in one click). | **Fixed** — `delete_commands_for_selection` returns every transition removal; `selected_clip_ids` returns clip ids; `timeline_transitions::delete_commands` merges them and `TimelineView::delete_selection` dispatches all. Mutation `.take(1)` RED, restored GREEN. |
| 3 | medium | Non-visual neighbouring clip reached the reducer, producing the generic decline toast instead of React's `Select a video clip`. | **Fixed** — pre-dispatch visual-neighbour guard with React's exact string. Mutation disabling the guard RED, restored GREEN. |
| 4 | medium | `params` was always `{}`; React sends `defaultTransitionParams(def)` (e.g. `dipColor` for dip-to-white). | **Fixed** — `plan_apply` calls `octavius_core::transitions::default_transition_params(kind)`. First mutation check stayed GREEN (vacuous) and the guard was rebuilt to assert the wire payload; rebuilt guard RED with `params: {}`, restored GREEN. |
| 5 | medium | P06 verify tails, ledger row, progress entry and panel README missing; plan/index still said TODO/queued. | **Fixed** — all artifacts created/updated in this work index. |
| 6 | low | Playhead containment used `<=` and a `from`-only tie-break; React uses `from <= t < to` with `(from, id)` ordering. | **Fixed** — strict upper bound and `then_with(id)` tie-break. |
| 7 | low | Success notice was set before stored-id verification. | **Fixed** — verification now happens first; failure falls back to the decline notice. |
| 8 | low | Toast title and description were merged into one line. | **Fixed** — two child elements, strings unchanged. |

## Confirmed by the audit (no defect)

- Exact guard toast strings and tones, overlap interval math and handle fallback, unclamped duration
  passed to the reducer, caller-owned non-empty id adopted by the Store, production dispatch path and
  `cx.notify()`, chip geometry/ids/track filtering, pending-kernel row gating, and all line limits
  (315 / 141 / 133 / 151 / 1295 / 764).
- The original `ApplyTransition { outgoingClipId: String::new() }` silent no-op is gone; the only
  remaining `ApplyTransition` construction in GPUI carries a real selection-derived id.

## Carry-forward

No GPUI click-driver E2E. Chip resize uses ±100 ms click stepping instead of React's pointer drag
(GPUI 0.2.2 has no per-element drag bounds); batch begin/end is a native-only concept not exposed
to this path — each step is a single reducer command.
