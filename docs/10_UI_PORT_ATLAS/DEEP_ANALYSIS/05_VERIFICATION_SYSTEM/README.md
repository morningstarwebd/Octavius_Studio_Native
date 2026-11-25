# Verification system — dual-bag behavioural logger

## Why screenshots are insufficient

A screenshot proves one frame at one instant. The editor's behaviour lives in **transitions**:
a click that dispatches a command, a reducer that changes a slice, a revision bump, a drag that
coalesces into one history entry, a playhead that advances 30 times a second. None of that is
visible in a static image. Two different implementations can produce identical pixels while
behaving differently — which is exactly the class of bug this work must catch.

## The two bags (hence "2 sensitive log bagged system")

| Bag | Name | Content | Purpose |
|---|---|---|---|
| **A** | `event_bag` | Append-only ordered stream of every input, command, reducer result, revision, changed slice, transport tick, panel state change, animation phase | Proves *what happened and in what order* |
| **B** | `state_bag` | Content-hashed snapshots of the authoritative state at defined commit points | Proves *what the state actually became*; enables minute diffs |

Both sides emit the same schema:

- **Web side**: instrument the running built export through CDP — hook `engineStore.dispatch`,
  `nativeContentRouter.dispatch`, `octavius://project-changed`, transport events, `livePlayhead`,
  and panel visibility. All observed events are serialised into bag A; state snapshots come from
  `getProject()` / `engineStore.getState()` canonicalised with random ids normalised.
- **Native side**: instrument GPUI through a `tracing` layer plus explicit `EngineBridge` hooks —
  every `EditorCommand`, `DispatchOutcome`, revision, changed slice, `PanelVisibility` toggle,
  verify-state hook and render frame boundary goes into bag A; `store.project` snapshots go into
  bag B.

## Sensitivity requirements

1. **Input-level**: every pointerdown/up/move, key, wheel and focus change with coordinates and
   target id.
2. **Command-level**: exact `EditorCommand` type + payload (camelCase wire shape), including
   commands that were declined.
3. **Reducer-level**: applied/not-applied, revision before/after, `changed_slices`.
4. **Transport-level**: every `octavius://playback-tick` (throttled representation allowed only if
   the throttling rule is recorded), seeks with origin, play/pause flips, mark in/out.
5. **State-level**: full canonical project snapshot at every commit point with SHA-256.
6. **Animation-level**: phase transitions with duration/easing and the frame they started.

## Comparison method

A scripted interaction sequence is played against both sides. The two bags are then compared by
`compare_bags.mjs` (to be implemented in the next phase), producing a diff report:

- **exact** — same event sequence, same state hashes at every commit point.
- **semantic** — different event ids but identical resulting state hashes and visible-command set.
- **divergent** — any state hash mismatch, missing command, extra command, or different ordering.

Every divergence is classified as `bug | documented-approximation | deferred-native-surface`.
Only `documented-approximation` and `deferred-native-surface` may be accepted, and each requires
a citation to a decision record.

## Files

| File | Purpose |
|---|---|
| `behavioral-log.schema.json` | JSON schema for a bag A event and a bag B snapshot |
| `detection-rules.json` | The minute-change detectors with thresholds and verdicts |
| `verification-plan.md` | How to run the system per panel, and the acceptance gate |

## Honest limits

- Real preview frames, audio, screen capture, export runner, VCS, power-word detection and
  connectors are Deferred; their events will be absent on the native side and that is not a bug.
- GPUI 0.2.2 has no FLIP / `backdrop-blur` / `clip-path`; animation phase events will differ in
  representation and are recorded as documented approximations.
- Instrumentation must not change behaviour: it is a passive tap, never a dispatcher.
