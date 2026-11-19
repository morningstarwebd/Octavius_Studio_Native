# 01 — Interaction Model (locked)

## Rule 1: No per-tool / per-capability toggle UI. Ever.

The user must never see or manage:

```text
☐ Browser   ☐ Timeline   ☐ Effects   ☐ Captions
☐ Keyframes ☐ Media      ☐ Audio     ☐ Masks ...
```

Rationale: capability selection is the agent's job (planner firewall +
monotonic task grant + LLM intent). Exposing it forces the user to learn
internal capability names and breaks the coding-agent interaction model.

Concretely removed from v1:

- `sendTools` production field + checkbox in `ai-settings-dialog.tsx:754-766` → delete both (tools always built; see `02-execution-gates.md`).
  (keep value only as internal constant; see `02-execution-gates.md`).
- Any "Run L0→L3 check" button → delete from UI (probe runs automatically).
- No new capability screens, dropdowns, or tool pickers may be added with
  later phases. Activity display is allowed; configuration display is not.

## Rule 2: Clarification is natural language, agent-voiced, minimal

When a tool cannot safely invent a value (`user-choice`, or
`auto-derivable` with nothing derivable, or `ambiguous` candidates), the
tool returns machine-readable `needsInput` (see `04-pendingtask-clarification.md`),
and **Agent X asks a plain question**. No mandatory buttons/dropdowns.

```text
Tool requires decision
       ↓
PendingTask exposes machine constraints (missing / choices / candidates)
       ↓
Agent asks natural-language question
       ↓
User responds naturally (word, phrase, or sentence)
       ↓
Agent interprets → resolver validates → tool executes
```

The question must ask **only for what is actually missing**:

- Case A — one clip selected, "Remove silence from this":
  `clip = selected` is known → ask only intensity.
- Case B — three clips selected, "Remove silence from these":
  ask one confirming question ("all three?"), or apply documented
  plural-selection semantics — never three separate interrogations.
- Case C — "Put the downloaded video on V2 at the end":
  asset + track + placement known → ask nothing, execute + verify.

Free-form answers must be accepted, including answers outside the enum:

```text
"aggressive"                                     → mode=aggressive
"remove anything longer than half a second"      → agent maps to mode/threshold, validates
"keep natural pauses, only remove obvious dead air" → agent maps to conservative, validates
```

Buttons may be rendered as *optional conveniences* only if the design system
already supports them — they must never be the required input path, and the
text-reply path must always work.

## Rule 3: PendingTask is invisible; activity is visible

UI shows **activity**, never configuration:

```text
Agent X
Understanding request…
Inspecting timeline…
Searching browser…
Found 6 results…
Downloading…
Importing to Project Media…
Placing on V2…
Verifying…
```

plus the agent's NL questions and final verified report. Never:

```text
Agent capabilities: ☑ Timeline ☑ Browser …   ← forbidden
```

## Canonical examples (acceptance-level UX)

### Silence

> User: Remove silence from my video.
> Agent: I found the selected video. How aggressively should I remove the
> silence — conservative, balanced, or aggressive?
> User: aggressive
> Agent: Done. I removed 12.4 seconds of dead air from the selected clip.

### Ambiguous media

> User: Import the video into the timeline.
> Agent: I found three video files in Project Media. Which one should I use?
> User: the second one
> Agent: Got it. Where should I place it — at the playhead, at the end, or at
> a specific time?
> User: end of V2
> Agent: Done.

### Browser media (no "browser" word required)

> User: Find me some scenic city sunset skyline footage.
> Agent (decides browser research; see 06): I found several matching videos.
> I'm showing them in the browser.
> User: second one
> Agent: The video is downloaded. Should I add it to Project Media only, or
> place it on the timeline too?
> User: Put it on V2 at the end.
> Agent: Done.

## Implementation notes

- Agent voice lives in `SYSTEM_PROMPT` (`tools/registry.ts:37+`) +
  per-step injected digest/browser context (`hooks/use-agent-chat.ts:186-203`).
  Update prompt text to describe: ask-only-what's-missing, NL answers,
  candidate references ("second one"), no config talk.
- `PendingTask.question` is the machine source; the LLM phrases it. Never
  render raw `NEEDS_INPUT` / enum JSON to the user.
- `awaiting-clarification / awaiting-selection / awaiting-user-auth` are
  internal run states (`runtime/agent-run.ts`); the user only sees the question.
