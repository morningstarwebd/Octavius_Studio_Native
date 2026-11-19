# 07 — Task Context, Undo Envelope, Verification

## 7.1 Task context (stateful runtime, not chat-history reconstruction)

Today three layers exist (`runtime/context-digest.ts:16-71`,
`runtime/agent-tasks.ts` ledgers, `skills/skills-store.ts` explicit memory;
cross-session behavioural memory deliberately deferred). Digest is lossy
(counts + last-4 stubs, no tool-arg/candidate recall).

Locked addition — extend `AgentTaskRecord` (`runtime/agent-tasks.ts:25-55`):

```ts
context: {
  intent: string;                 // e.g. "media_search_and_place"
  query?: string;                 // "cinematic sunset video"
  candidates?: Array<{ id: string; name: string; url?: string }>;
  selectedCandidate?: { id: string; name: string };
  downloadId?: string;
  targetTrack?: string;
  // Structured placement mirroring the browser_add_to_timeline contract (05.3):
  // the LLM normalises user language; the executor resolves deterministically.
  placement?: { kind: "playhead" } | { kind: "end" } | { kind: "time"; atMs: number };
  pageStateId?: string;
  browserSession?: string; tab?: string;
}
```

Updated per `recordAgentStep`; surfaced in digest "PENDING/RUNNING TASK"
section so resume ("second one", "aggressive", "end of V2") resolves
against stored context, not re-derived chat text. Personalization stays
explicit config (`composePersonalization`, `use-agent-chat.ts:187`).

## 7.2 Undo envelope (keep, extend carefully)

Verified: `withAgentTaskEnvelope()` (`runtime/agent-tasks.ts:377-420`) —
first mutating tool opens `engineStore.beginBatch()`, task end commits one
`LOAD_PROJECT` entry, `taskHistory(50)`, undo/redo via
`LOAD_PROJECT(before/after)` with `skipHistory` (`:166-216`), redo cleared
on external dispatch (`:83-86`). Slash shares it
(`tools/run-tool.ts:33-35,51-123`: `getEditorTool` + `executeEditorTool`
with schema validation, `abortSignal`, `begin/endAgentRun` bracketing).
`engine:undo/redo` slash correctly bypasses task history (separate histories).

Locked rules:

- `needsInput` / `needsCapability` / read-only results never open a batch
  (`READ_ONLY_TOOLS` + `TOOL_METADATA :327-367` must cover every new tool;
  default is mutating — audit new tools for correct metadata).
- `browser_add_to_timeline` keeps native one-transaction drop
  (`lib.rs:1605-1633` begin/commit/end batch) + `PROJECT_REVISION_STALE`
  OCC guard (`:1599-1602`).
- Cancellation closes orphan batches (see 09 TEST 12; primitives already in
  `agent-run.ts` + `use-agent-chat.ts:108-116,372-388`).

## 7.3 Verification is real re-reads, not decorative flags

Verified convention `{ok:true, verified:<re-read>}` in
`track-tools.ts:106`, `timeline-tools.ts:176`, `control-tools.ts:64`,
`clip-ops-tools.ts:198` — but several tools return hardcoded
`verified:true` (transition/text/sequence/render/motion/lumetri/keyframe)
and `remove_silence` returns none (`ai-tools.ts:152-158`). TS has no
`changed`; Rust does (`lib.rs:1634-1641`).

Locked contract for every mutating tool:

```ts
{ ok: true, verified: boolean, changed: boolean, /* echo applied state */ }
```

where `verified` = post-execute `engineStore.getState()` re-read compared
against the requested postcondition:

```text
"2x"               → playbackRate === 2
"V2 at 10s"        → trackId === "V2" && display.from === 10000
captions           → S-track clips exist for the asset
silence aggressive → removedMs/cutCount consistent + clip duration matches
```

Fix list: add `verified+changed` to `remove_silence`; replace tautological
`verified:true` with re-reads; echo applied state
(`{trackId, from, mode, removedMs, captionCount, …}`) so the agent can
"report the VERIFIED outcome" (`SYSTEM_PROMPT`) truthfully.
