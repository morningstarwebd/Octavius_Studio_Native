# 03 — Capability Firewall + Monotonic Task Grant

## 3.1 Planner stays a COARSE firewall (never the semantic brain)

Verified: `tools/capability-planner.ts:11-17` ("COARSE pre-selector, not a
semantic interpreter"), regex `SIGNALS:55-261`, threshold `>=2 (:384)`,
`mediaScore()` noun/verb split `:265-309`, union composer `:494-546`,
slash convergence table `:312-342`, per-step invocation
`hooks/use-agent-chat.ts:108,138,144-178`, vision-frame skip `:650-661`,
context-cost gate `runtime/context-plan.ts:62-99`.

Locked role:

```text
User language → [LLM intent] → [firewall: which tool CLASSES may be used]
→ [ToolLoopAgent decides actual calls]
```

- Keep all 17 profiles (`tool-profiles.ts:24-82`).
- Keep regexes as safety boundary only. Do NOT add NLP here; paraphrase /
  compound / implied-constraint understanding belongs to the LLM + resolvers.
- `extractPlanningText` vision-frame skip stays (prevents mid-task collapse).

## 3.2 Fix: grant is monotonic within a task (grow-only)

Problem verified: `prepareStep` re-plans from latest text every step, so
"the second one" / "download it" can shrink the grant mid-workflow
(`use-agent-chat.ts:174-178` overwrites `profiles`/`activeTools` each step).

Locked change (`hooks/use-agent-chat.ts` + `runtime/agent-tasks.ts`):

```ts
// On beginAgentRun (sendWithRun): grant = new Set(initial plan profiles)
// On each prepareStep:
//   fresh = planRequest(planningText, null, tools).profiles
//   for (const p of fresh) grant.add(p);   // grow only
//   profiles = [...grant] ordered by PROFILE_ORDER
//   activeTools = composeToolNames(profiles).filter(n => n in tools)
//   recordAgentPlan(profiles, activeTools.length)
```

Result for "find sunset footage → second one → download it → put on V2":

```text
start: editor_core + web + deep_browser + media
"the second one": same grant retained (no shrink)
"download it": same grant
"put it in project media": escalate + media_library
"put it on V2": editor_core still present
```

## 3.3 Escalation (controlled growth, never shrink)

If a tool returns `needsCapability: "<profile>"` (e.g. `browser_import`
needs `media_library`), the next `prepareStep` adds it to the run grant.
Upper bound is always `attached` registry keys — never invent tools.

Tests to add (`tests/capability-planner.test.ts`, `tests/ai-tool-capability.test.ts`
style): "second one retains deep_browser", "escalation adds media_library",
"grant never shrinks within run id".
