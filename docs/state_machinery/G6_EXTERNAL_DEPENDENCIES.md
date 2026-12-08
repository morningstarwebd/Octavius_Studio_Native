# G6 — External Dependencies and Owner Decisions Required

| Field | Value |
|---|---|
| Prepared | 2026-12-08 |
| Branch / HEAD | `gstreamer` / `c91a09312c7ca389d80d5ec365c4324610a42042` |
| Purpose | Exact, evidence-backed statement of every G6 obligation that cannot be closed inside G6's ownership boundary |
| Nature | Analysis and requests. **No owner decision is invented here. No shared state machinery was modified.** |

Each section states what is verified in source, what the acceptance criterion actually requires,
and the single question an owner must answer.

---

## F7 — Undo depth differs by authority

**Status: acceptance criterion appears already satisfied by documented policy. Owner sign-off
requested to close formally.**

Verified:

| Side | Value | Evidence |
|---|---|---|
| TS | `MAX_HISTORY = 10` | `engine-core/types/part_02.ts:131` |
| Rust | `MAX_DEPTH = 120` | `octavius-core/src/history.rs:45` |
| Rust byte ceiling | `MAX_HISTORY_BYTES = 64 MiB` | `history.rs:52` |

Both sides document the divergence as deliberate:

- `history.rs:5-9` — "DIVERGENCE (plan §4 binding): the approved plan mandates **120-step undo**
  in native history, so `MAX_DEPTH = 120` here. TS keeps 10. The parity log records this as an
  intentional plan-over-TS upgrade."
- `store.ts:42-45` — "Web-build undo cap, pinned by `tests/history-depth-contract.test.ts`
  (Lock 2). Native authority uses 120 (`octavius-core` history.rs, user decision 2026-09-19).
  Change neither without a plan amendment."

The registered acceptance criterion is *"One documented depth contract, **or** an explicit
per-authority policy with rationale."* The second branch is satisfied on both sides and is
pinned by a test. `resetHistory` (`store.ts:510`) is the documented bridge that drops TS entries
when native authority wins.

**Question for the architecture owner:** does the existing documented per-authority policy close
F7, or does a single unified depth remain mandated? If the former, F7 needs only a status change.

---

## K3 — Keyframe singleton is a second owner of keyframe state

**Status: BLOCKED on G9 Q6. Not implementable inside G6.**

Verified in `store/use-keyframe-store.ts`:

- `_keyframesByClip` is module-global — a second copy of state the engine store already owns.
- Hydration is skipped using a `WeakSet` of "references we produced" — a heuristic, not an
  ownership boundary.
- `markOurs` is applied to whatever the engine holds after dispatch, including when the reducer
  declined and produced no new object, so an external in-place change would never re-hydrate.

`G9_OWNER_DECISION.md` row Q6 records keyframe ownership as **ACCEPTED, DEPENDENT** —
"Conflicts with the known multiple keyframe owners (state audit S1/K1/K2); shared ownership
decision required."

**Question:** is the engine store `keyframesByClip` the single owner, with the singleton reduced
to a view/editor buffer? Answering this defines whether K3's fix is a deletion, a projection, or
a migration — three different implementations. G6 must not pick one unilaterally.

---

## G9 — Single-ownership architecture

**Status: PARTIAL DIRECTION ONLY. The state-machinery G9 findings are undecided.**

`docs/engineering/text-subtitle-production-readiness/G9_OWNER_DECISION.md` is a *Text & Subtitle*
reconciliation. Its own status line reads:

> `AUTHORIZED: SLICE 0 · SHARED INTEGRATION PENDING · NOT PRODUCTION-READY`
> "CONTRACT PROPOSED — CONTROLLED SLICE AUTHORIZED WITHIN TEXT/SUBTITLE OWNERSHIP"

What is actually settled:

| Item | Status |
|---|---|
| Q1 canonical text/caption owner (Rust owns persistent state; TS owns presentation; payload in the existing caption namespace or an approved typed slot; **never a third store**; `Project.captions` read-preserve) | **ACCEPTED WITH AMENDMENT** |
| Q2 one mutation path via the existing facade | **ACCEPTED** |
| Q7 explicit caption/text relationships | **ACCEPTED** |
| Q9 versioned migration, preserve unknown fields | **ACCEPTED** |
| Q3 revision acknowledgement, Q4 history authority, Q5 DTO contract, Q6 keyframe ownership, Q8 transient-UI separation | **ACCEPTED, DEPENDENT** on the state-machinery owner |
| S1 (multiple owners per property), S2 (transient UI in project), S3 (dual undo authority), S5 (derived state persisted) | **UNDECIDED** |

The G9 direction for captions is recorded and must be respected. It does **not** decide S1/S2/S3/S5,
which is what the remediation register's G9 row actually covers.

**Question:** state-machinery owner to land Q3/Q5/Q6/Q8 and decide S1/S2/S3/S5, or to explicitly
defer G9 with a recorded disposition.

---

## K2 — Per-key add and bezier handle state

**Status: acceptance criterion met as written; the audit narrative is a separate shared behaviour
that needs an owner decision. Nothing is blocked on Rust execution for this disposition.**

The register's criterion is *"Adding one key preserves the **other keys'** bezier handles."*
The audit narrative describes a different symptom: *"A keyframe with curved handles loses them
every time it is added through this path."* Both were measured rather than assumed
(`tests/keyframe-add-handle-semantics-k2.test.ts`, 3 tests, all passing):

| Axis | Measured behaviour |
|---|---|
| Add at a **new** time | every other key's `handles` are untouched — the criterion's literal requirement **holds** |
| Add at an **existing** time | that key is replaced with a new id and its `handles` are gone — the audit's symptom is **real** |

Crucially, this is **not a TS/Rust divergence**. Both layers implement the identical rule:

- Rust `octavius-core/src/keyframes.rs::add_keyframe` — on a time collision,
  `track.keyframes[idx] = kf` with a freshly built `Keyframe`.
- TS `keyframe-engine/part_01.ts::addKeyframe` — `// Replace at same time`, `updated[existing] = newKf`.
- The TS per-key caller passes only `{ time, value, interpolation }`
  (`use-keyframe-store.ts:530`), so no handles can survive.

Changing either layer alone would *create* a divergence. The UI comment at
`use-keyframe-store.ts:537` ("same-time replace: read the winning key back") suggests replace was
intentional.

**Question for the keyframe owner:** on a same-time add, should the key's existing
`handles` / `incoming`/`outgoing` interpolation / `presetRef` be preserved, or is full replacement
the contract? The answer decides a coordinated two-layer patch; it cannot be decided inside G6.

---

## F10 — Batch history payload

**Status: dispositioned. The acceptance criterion is satisfied; the audit's memory claim is
disproved.**

Criterion: *"Redo no longer replays a project payload (done via F2) AND the memory aspect is
decided: no second project retained per batch entry."*

Measured (`tests/batch-history-retention-f10.test.ts`, 4 tests):

- `entry.after` and `entry.command.payload.project` are the **same object** — so an entry retains
  **2** distinct projects (`before` + `after`), not the 3 the audit implied.
- Adjacent entries **share** the intermediate object (`newer.before === older.after`), so
  retention scales with distinct project versions, not with twice the entry count.
- `future` is cleared on a new entry; `past` is bounded by `MAX_HISTORY`.
- `undo`/`redo` restore `before`/`after` directly and never dispatch the payload
  (`store.ts:531-533, 559-561`).

**Limitation, stated plainly:** these are structural object-retention assertions, **not a heap
profile**. The criterion asks whether a second project is *retained*, which is what was measured;
it does not ask for a byte-level measurement, and none was performed.

---

## U3 — Legacy adapter legs

| Leg | Status |
|---|---|
| Prune references after legacy replacement | done (earlier increment) |
| Fresh store reads per `updateState` | done (earlier increment) |
| Listener exception logging | done (earlier increment) |
| Unknown `subscribeTo*` masking visible | **verified implemented** — `legacy-state-adapter.ts:263-272` warns once per unknown name |
| Per-listener snapshot cost | **measured** — ~0.02–0.09 ms per subscriber per state change at 200–350 clips. The snapshot is shallow (`:190-208`), so the conditional obligation ("measured before any cache is introduced") is satisfied and **no cache was added**, avoiding cross-listener aliasing |
| Direct `LOAD_PROJECT` dispatch | **blocked on F9** |

---

## K1 — Native single-write behaviour (shell-level)

**Status: BLOCKED ON THE CARGO GATE ONLY. A test-only observation is already possible; no API
change and no new IPC endpoint are required.**

An earlier note in this document said K1 was "blocked on instrumentation". That was too
pessimistic and is corrected here.

### Which failure mechanism K1 actually alleges — mechanism 2, not mechanism 1

There are two distinct ways one user edit could produce two native history entries:

| # | Mechanism | Observable by |
|---|---|---|
| 1 | The native command handler creates more than one entry for a single invocation | A mock IPC test |
| 2 | The frontend invokes the native command more than once for one user operation | Frontend-level test |

**K1 alleges mechanism 2.** The record is explicit:

- Register §2.1: *"K1 — Keyframe edit writes native store twice → two undo entries"*, source
  pointer `use-keyframe-store.ts:239-294`.
- Register §2.3: *"Five per-key keyframe ops both dispatched `SETKEYFRAME_TRACK` through the facade
  (native write #1) and mirrored the same edit through `octavius_keyframe_*` (native write #2) →
  two native undo entries."*
- The live source states it at `use-keyframe-store.ts:282-288`: *"Per-key edits already mirror
  natively through the per-key endpoints. Crossing the whole track too would write the native store
  twice and cost two undo entries for one edit (K1)."*

So the mock IPC test below verifies **mechanism 1**, which is *not* what K1 alleged. It is
necessary — a single `octavius_keyframe_add` must cost one entry — but it is **not K1 closure**.
This distinction must be preserved in the record, because a passing IPC test would otherwise be
reported as behavioural closure of a hypothesis it never tested.

K1 therefore decomposes into two verifications:

| Leg | Claim | Verifiable by | Gate |
|---|---|---|---|
| **K1a** | Under native authority one per-key edit emits **exactly one** native dispatch | Frontend/TS test with a recording invoke | **None** — no Cargo. **PASSES 2026-12-08** |
| **K1b** | One `octavius_keyframe_add` invocation costs **exactly one** history entry | Tauri mock IPC test | Cargo |

### K1a — VERIFIED 2026-12-08 (behavioural)

**Status: PASSES.** `tests/keyframe-native-dispatch-k1a.test.ts`, 6 tests. Interception is at
`window.__TAURI_INTERNALS__.invoke` — the real boundary `invokeNative` delegates to. The router
captures the *function* at import, but that function reads `window` per call, so a stub installed
before the ops run records every native command regardless of which module issued it. No production
code was changed to make this testable.

All five per-key ops assert the **total** recorded call count is 1 (not merely that the expected
command appears), plus zero facade `SET_KEYFRAME_TRACK`: `add`, `remove`, `move`, `update value`,
`update interpolation`. A sixth test re-asserts the facade prohibition across all five legs.

**Sensitivity (requirement 6):** a duplicate native call was injected inside `mirrorKeyframeOp`,
the suite run, and the probe removed — **0 passed / 6 failed**. After removal `grep -c
G6_K1A_MUTATION_PROBE` = 0 and `git diff` on the production file is empty.

The older source-text guard `tests/native-keyframe-mask-contract.test.ts:138` still passes and is
still useful as a structural tripwire, but it is **superseded as K1a evidence**: it counts call
sites without executing the store, so it would not catch an extra dispatch introduced *inside*
`mirrorKeyframeOp`. That is exactly the mutation the new test catches.

Verified structural facts (unchanged): five `localOnly=true` legs at `:536, :564, :589, :617, :645`,
each immediately followed by its mirror at `:540, :565, :592, :620, :648`; three facade legs at
`:680, :699, :817` with no mirror.

### K1b — native IPC command-boundary history test

This is deliberately **not** called an end-to-end test. It exercises the registered Tauri command
handler through the real IPC boundary; it does not exercise WebView2 → frontend → native.

An earlier version of this section proposed `store.dispatch(EditorCommand::KeyframeAdd { .. })`
directly. **That was inadequate and is withdrawn** — it bypasses the two layers where a doubled
write could actually originate:

1. the command-name → serde → `State` argument binding at the IPC boundary, and
2. `dispatch_content`, which wraps the store call with revision capture, cache clearing and
   change emission.

The real path, traced end to end:

```
WebView2 → IPC command "octavius_keyframe_add"   apps/desktop/src-tauri/src/commands/dispatch.rs:561
         → dispatch_content(..)                  apps/desktop/src-tauri/src/commands/dispatch.rs:476
         → store.dispatch(cmd)                   apps/desktop/src-tauri/src/commands/dispatch.rs:481
         → history.push(..)                      rust/engine/crates/octavius-core/src/history.rs
```

`octavius_keyframe_add` is registered at `app.rs:263`; `octavius_undo` at `app.rs:104`.

| Check | Finding |
|---|---|
| Prebuilt shell | `target/debug/octavius-tauri-shell.exe` exists (2026-12-07 15:39); its Rust side is current |
| History depth reachable from a test? | **Yes.** `Store.history` is a **public** field (`dispatch.rs:34`); `History::depth()` is **public** (`octavius-core/src/history.rs:796`) |
| Is a new endpoint needed? | **No.** `Store::can_undo()` is literally `self.history.depth() > 0` (`dispatch.rs:559-561`) — the quantity K1 needs already exists and is already public |
| What actually blocks it | The test must be compiled and run ⇒ **Cargo** |

**`dispatch_content` is history-neutral by inspection** — it calls `store.dispatch(cmd)` exactly
once (`:481`) and never touches `history` itself. So it cannot *introduce* a second entry. That is
an argument from source, not a test, and the operator's condition asks for the test to run through
this path regardless. Both are satisfiable: the harness already exists.

### Existing harness — no new infrastructure required

`apps/desktop/src-tauri/src/tests/ipc_boundary_tests.rs` already builds a headless mock shell with
the **production** registration macro (`crate::app::octavius_registered_commands!()`, `:30`),
manages a real `AppState::new()`, invokes commands **by name** through
`tauri::test::get_ipc_response` (`:55`), and reaches the store afterwards via
`app.state::<AppState>()` (`:88`). The `test` feature is gated at `Cargo.toml:142-148`.

Ready-to-run design (no production change of any kind):

```rust
// apps/desktop/src-tauri/src/tests/ — reuse the existing `harness()` / `invoke()` helpers
#[test]
fn keyframe_add_costs_exactly_one_native_history_entry() {
    let (app, webview) = harness();

    let depth = || app.state::<AppState>().store.lock().history.depth();
    let keys = || {
        let s = app.state::<AppState>();
        let store = s.store.lock();
        store
            .project
            .keyframes_by_clip
            .get("a")
            .and_then(|m| m.get("opacity"))
            .map(|t| t.keyframes.len())
            .unwrap_or(0)
    };

    // SETUP ONLY (not the behaviour under test): seed one track + one clip.
    // `Store::new` cold-opens a V1+A1 pair with EMPTY history (History::new),
    // but adding a clip is itself undoable — so seeding DOES populate history.
    // That is exactly why the precondition below is asserted, not assumed.
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock();
        // ... add one video track and one clip "a" ...
    }

    // PRECONDITION: genuinely clean history. `harness()` builds AppState::new()
    // -> Store::new -> History::new, so depth starts at 0; the drain is here
    // because the seeding above pushes entries. Without this assert, a test
    // could "pass" against a store whose init already left depth > 0.
    while app.state::<AppState>().store.lock().can_undo() {
        let _ = invoke(&webview, "octavius_undo", json!({}));
    }
    assert_eq!(depth(), 0, "precondition: history must start empty");
    assert_eq!(keys(), 0, "precondition: no keyframes yet");

    // ONE per-key edit through the REAL IPC command (mechanism 1 probe).
    let ok = invoke(&webview, "octavius_keyframe_add", json!({
        "clipId": "a", "property": "opacity", "timeMs": 0.0,
        "value": 100.0, "interpolation": null, "keyframeId": "k1"
    }));
    assert_eq!(ok.unwrap(), json!(true), "command must report applied");

    // The edit must actually have happened — otherwise the depth assertion
    // below could pass on a command that failed to apply but still pushed.
    assert_eq!(keys(), 1, "the keyframe must exist before undo");

    // Exactly one native write for one invocation.
    assert_eq!(depth(), 1, "one per-key edit must cost exactly one entry");

    // One undo consumes it — and the edit is actually reverted.
    let _ = invoke(&webview, "octavius_undo", json!({}));
    assert_eq!(depth(), 0, "one undo must consume the single entry");
    assert_eq!(keys(), 0, "undo must remove the keyframe");
}
```

Note the argument keys are **camelCase** (`clipId`, `timeMs`, `keyframeId`), matching the
`ipc_boundary_tests` contract — PascalCase does not bind and the call fails at deserialization.

### What does *not* count as K1 evidence

`apps/desktop/src-tauri/src/tests/ipc_clipboard_tests.rs:59` `keyframe_endpoint_contract_round_trip`
looks like coverage but is not: it calls `seeded_store()` and then `s.dispatch(..)` directly, and
asserts **no history depth at all**. It would pass unchanged if every keyframe edit pushed two
entries. It also never crosses the IPC boundary its name implies. This is a pre-existing gap in the
shell suite, recorded here so it is not mistaken for K1 closure.

### What K1 closure actually requires

Both legs, not either:

- **K1a — PASSES (2026-12-08).** Behavioural frontend test proving one per-key op emits exactly one
  native dispatch. 6 tests, sensitivity proven by a reverted duplicate-call probe.
- **K1b — pending, Cargo-gated.** The IPC history-depth test above, proving one invocation costs one
  entry.

Neither alone is behavioural closure of K1, because K1 alleges mechanism 2 and the IPC test probes
mechanism 1. **K1 overall is therefore still open even though K1a is green.**

The blocker for K1b is **G2 authorization to run Cargo**, shared with F6's Rust half — not a
missing instrument, and not GUI automation. K1a had no external blocker and is now done.

---

## F9 — `LOAD_PROJECT` through the facade is reverted

**Status: BLOCKED on a loader-contract decision. Three viable contracts exist; choosing one is
an architectural decision, not an implementation detail.**

Verified chain:

1. `bridge/native-command-scope.ts:68-76` — `NATIVE_UI_ONLY_COMMANDS` contains exactly one entry,
   `SET_SCENE_MOVEABLE_REF`. `LOAD_PROJECT` is therefore **mirrored to Rust**.
2. `octavius-core/src/reducer/reduce.rs:25` — `EditorCommand::LoadProject(_) => false, // full
   replace handled by loader`.
3. `bridge/dispatch-facade.ts:249-262` — a decline of a render-affecting command is treated as a
   real divergence: it constructs `native declined ${command.type} (reducer returned false)`,
   reports it, and re-hydrates from Rust.

Net effect: any caller using `dispatchEditorCommand(loadProject(...))` applies the load locally
and then has it reverted. `legacy-state-adapter.ts` documents that it bypasses the facade for
exactly this reason — an audited direct-dispatch exemption that F9 exists to remove.

**Question:** which contract is canonical?

| Option | Consequence | Owner |
|---|---|---|
| A. `LOAD_PROJECT` is UI-only (add to the scope list) | One-line change; the load stops being mirrored and stops being reverted. Weakening of dispatch authority is *asserted*, not proven. | AI dispatch contract owner |
| B. A native loader entry point performs the replace | `LoadProject` stops declining; needs a Rust loader contract and a new call path. | Native loader owner |
| C. `LoadProject` becomes a real reducer command | Largest change; duplicates what the loader already does. | State-machinery owner |

G6 will not implement any of them without the decision, because each changes dispatch authority
or the loader contract, both of which are explicitly outside G6's boundary.

---

## U1 — WebGPU preview status fields

**Status: Preview-owned. Not inspected for modification; recorded for handoff.**

Audit evidence (`player/webgpu-preview-state.ts`): `expireLiveness` sets `waiting` but leaves
`monitorPresentation = "displaying"` and validity true (`72-82`); `noteMonitorFailed` sets
presentation failed but leaves `status` (`161-168`); `setWebGPUPreviewStatus("failed")` leaves
presentation untouched (`96-103`); `applyNativePresentationVerdict` can set `displaying` while
status is `waiting`/`failed` (`107-121`); `noteFramePresented` sets validity true (`123-137`).

The file itself acknowledges the split: "Phase 5 monitor state (distinct from transport liveness
`status`)" (`webgpu-preview-state.ts:47`), and a module-scope `livenessTimer` (`:70`) is shared by
a process-wide singleton.

**Question:** Preview owner to define the single invariant relating `status`, presentation and
validity, and to clear `livenessTimer` on teardown.

---

## Summary of what unblocks what

| Obligation | Blocked on | Owner | G6 can proceed after |
|---|---|---|---|
| **Native verification increment** — F6 Rust parity + K1b + baseline suite | **G2 authorization to run Cargo** (one gate, three items, one increment) | G2 | Cargo run permitted |
| **K1a** — frontend duplicate-dispatch check | **Done 2026-12-08** — 6 tests, passes | — | Nothing further |
| K2 (same-time-add semantics) | A semantics decision, not Cargo | Keyframe owner | Owner answers preserve-vs-replace |
| F7 | Confirmation that documented policy closes it | Architecture owner | A yes/no |
| K3 | G9 Q6 keyframe ownership | State-machinery owner | Q6 decided |
| G9 | S1/S2/S3/S5 + Q3/Q5/Q6/Q8 | State-machinery owner | Decision recorded |
| F9 | Loader contract choice (A/B/C) | Loader / dispatch owner | Contract chosen |
| U3 dispatch leg | F9 — same loader contract | Loader / dispatch owner | Contract chosen |
| U1 | Preview invariant | Preview owner | Owner decision |

Not blocked, already dispositioned: F6 TypeScript (complete, frozen at 4145/4145 — K1a's 6 tests
are additional, giving 4151 and the U3 masking test 3 more, 4154), F10 (structural criterion
satisfied), U3 masking leg (**behaviourally verified**, 3 tests, 2026-12-08), U3 cost leg
(measured), **K1a (behaviourally verified 2026-12-08)**, F7 (evidence package complete — owner
yes/no only).
