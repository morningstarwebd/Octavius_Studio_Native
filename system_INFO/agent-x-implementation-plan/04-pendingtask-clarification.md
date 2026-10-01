# 04 — PendingTask Clarification (invisible state machine, NL voice)

## 4.1 Why it exists

Verified gap: zero hits for `PendingTask|pendingTask|AWAITING_` in
`apps/editor-ui/src`. Today ambiguity is stateless
`{ok:false, matches:[...]}` (`tools/resolve.ts:187-199`) + prompt rule
"must ask" (`tools/registry.ts:175-177`). The next user message must
reconstruct the task from chat history. Approval waiting is SDK part states
(`hooks/use-agent-chat.ts:238-241`), not a task machine.

Locked: durable per-run `PendingTask` + `awaiting-*` run states. The user
never sees the struct — only the agent's NL question.

## 4.2 Type (with kind discriminator — v2 correction)

New file: `apps/editor-ui/src/features/editor/ai/runtime/pending-tasks.ts`

```ts
export type PendingKind =
  | "clarification"  // parameter decision: mode / language / placement value
  | "selection"      // object choice: which clip / asset / browser candidate
  | "auth"           // human must act in browser (login etc.)
  | "approval";      // sensitive action awaiting approval (mirrors SDK parts)

export interface PendingTask {
  id: string;
  runId: string;
  kind: PendingKind;             // ← v2 addition: selection vs parameter
  tool: string;                  // e.g. "remove_silence" | "browser_add_to_timeline"
  intent: string;                // e.g. "remove_silence" | "media_search_and_place"
  resolved: Record<string, unknown>;
  // clipId / assetId / downloadId / pageStateId / targetTrackId? / placement?
  missing: string[];             // e.g. ["mode"] or ["targetTrackId","placement"]
  candidates?: Array<{ id: string; name: string }>; // set when kind==="selection"
  choices?: string[];            // set when kind==="clarification"
  question: string;              // machine source; LLM phrases it naturally
  createdAt: number;
}

export function createPending(t: Omit<PendingTask, "id" | "createdAt">): PendingTask;
export function consumePending(id: string): PendingTask | null;
export function getPendingForRun(runId: string): PendingTask | null;
export function clearPendingForRun(runId: string): void;
```

Semantics:

```ts
// parameter decision — "aggressive" is the answer, "second one" is NOT
{ kind: "clarification", tool: "remove_silence",
  missing: ["mode"], choices: ["conservative","balanced","aggressive"] }
// object choice — "the second one" is the answer
{ kind: "selection", tool: "import_media",
  candidates: [{id, name} x3], missing: ["assetId"] }
```

The agent uses `kind` to disambiguate continuation:
`"the second one"` → selection index; `"aggressive"` → parameter value.

## 4.3 Tool contract

New helper `tools/preconditions.ts`:

```ts
export function needsInputResult(args: {
  runId?: string; tool: string; intent?: string; kind: PendingKind;
  resolved: Record<string, unknown>; missing: string[];
  question: string; choices?: string[]; candidates?: Array<{id:string;name:string}>;
}) {
  return { ok: false as const, needsInput: true as const, ...args };
}
```

Tool `execute` returns this instead of mutating. The envelope
(`runtime/agent-tasks.ts:377-420`) must NOT open an engine batch for
`needsInput` results and must persist the `PendingTask` + transition the run
(see 4.4) before returning to the loop.

User-choice values (free text allowed):

```ts
// remove_silence without mode → NO default, NO mutation
return needsInputResult({
  tool: "remove_silence", kind: "clarification",
  resolved: { clipId: clip.id }, missing: ["mode"],
  question: "How aggressively should I remove silence?",
  choices: ["conservative", "balanced", "aggressive"],
});
```

## 4.4 Run states (internal)

Extend `runtime/agent-run.ts:22-51`:

```ts
export type AgentRunState =
  | "planning" | "streaming" | "tool-executing"
  | "awaiting-approval"       // existing (SDK approval parts)
  | "awaiting-clarification"  // NEW — kind=clarification
  | "awaiting-selection"      // NEW — kind=selection
  | "awaiting-user-auth"      // NEW — kind=auth (login / take_control)
  | "verifying"               // NEW — postcondition check step
  | "done" | "cancelled";     // terminal, no exits (invariant kept)
```

Legal edges to add:

```text
tool-executing → awaiting-clarification | awaiting-selection
               | awaiting-user-auth | verifying | streaming | done | cancelled
awaiting-* → streaming | tool-executing | done | cancelled
verifying  → streaming | done | cancelled
```

`done/cancelled` remain terminal (existing test invariant).

## 4.5 Resume path (`hooks/use-agent-chat.ts:138-180` area)

In `prepareStep`, before planning:

1. `pending = getPendingForRun(liveRunId)`.
2. If none → normal plan path (03).
3. If pending → inject into instructions:
   `RESUMED PENDING <id> kind=<kind> tool=<tool> missing=<missing>
   resolved=<json> — interpret the latest user text against it; on match,
   call <tool> with completed args; else ask the remaining question again.`
4. While `awaiting-*` with no resolution, return
   `{ instructions: <question>, activeTools: [] }` — no tool storm.
5. On successful tool completion after resume → `consumePending`,
   `onTransition(runId, "verifying" → "streaming"/"done")`.

Slash path (`ui/ai-panel.tsx:365-450 runSlash`): `/silence` (or any tool
slash) with missing required/user-choice fields creates the same
`PendingTask` instead of defaulting. Same resume.

## 4.6 Rendering rule

- Render: agent's NL question text only.
- Never render: `NEEDS_INPUT`, raw `missing/choices/candidates` JSON, or
  capability/profile names.
- Choice chips (if the design system has them) are optional shortcuts; the
  typed NL reply path must always work, including out-of-enum phrasings.
