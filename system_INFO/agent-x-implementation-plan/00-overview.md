# Agent X — Locked Implementation Plan (v3, implementation-locked)

> Status: **IMPLEMENTATION-LOCKED.** Incorporates v1 + v2 review corrections.
> No open decisions remain. Build in phase order; do not skip Phases 1–3.

## Lock principle

> **Agent X decides what tools to use. The user expresses intent in natural
> language. When information is missing, Agent X asks for it naturally.
> The user never manages the agent's internal tool/capability configuration.**

That single sentence is the acceptance bar for every phase below.

## What changed from v1 → v2

```text
REMOVE (from plan AND from product code + UI)
────────────────────────────
- sendTools production store field + toggle UI (tools always built; see 02)
- user-facing L0→L3 probe button
- Playwright from E2E plan
- per-tool / per-capability checkboxes of any kind

CHANGE
────────────────────────────
- probe → automatic internal readiness check (cached, silent unless tool-less)
- browser/media routing → semantic intent, not literal "browser" word (see 06)
- clarification UI → natural-language only, no mandatory choice buttons (see 04)
- PendingTask → kind discriminator: selection vs parameter (see 04)
- transcription tool description → match actual caption-backend implementation (see 05)

KEEP (verified in codebase)
────────────────────────────
- ToolLoopAgent + prepareStep gating
- capability profiles (17) + coarse planner as firewall only
- semantic resolver ladder (never guess on ambiguous)
- PendingTask architecture (invisible to user)
- monotonic task capability grant
- browser primitives (browser_*), BrowserUse Pi / CDP runtime, local DOM-only extraction
- native editor tools → engineStore (never direct React mutation)
- withAgentTaskEnvelope task/undo model
- verified postconditions
- browser auth takeover/resume + awaiting-user-auth
- slash commands converging on same execute()
- parity matrix as lock-contract
```

## Target runtime

```text
USER NATURAL LANGUAGE
        │
        ▼
┌─────────────────────────┐
│ Intent (LLM)            │  what / which object / constraints / missing?
└────────────┬────────────┘
             ▼
┌─────────────────────────┐
│ Capability firewall     │  coarse regex grant only (never semantic brain)
│ + monotonic task grant  │  grow-only within a task
└────────────┬────────────┘
             ▼
┌─────────────────────────┐
│ ToolLoopAgent           │  inspect → decide → act → observe → act again
└──────┬─────────┬────────┘
       │         ├─ Editor (timeline/effects/keyframes/audio/text/…)
       │         ├─ Browser (open/navigate/observe/click/type/download/…)
       │         └─ Pipelines (transcription/silence/captions/render)
             ▼
┌─────────────────────────┐
│ Verification            │  re-read state; verified=true/false + changed
└────────────┬────────────┘
             ▼
   DONE / NEEDS-INPUT (PendingTask, NL question) / FAILED
```

## Document map

| File | Contents |
| ---- | -------- |
| `01-interaction-model.md` | No-toggle UX, activity feed, canonical NL examples |
| `02-execution-gates.md` | No sendTools; automatic L0–L3 probe, Tauri prerequisite |
| `03-capability-firewall-and-grant.md` | Coarse planner role + monotonic grant + escalation |
| `04-pendingtask-clarification.md` | Invisible PendingTask with kind discriminator, NL-only questions |
| `05-tool-preconditions.md` | Field classes, silence/placement/media/transcription fixes |
| `06-browser-media-orchestration.md` | Semantic routing, thin orchestration, auth |
| `07-task-context-undo-verification.md` | Task context, envelope, real verification |
| `08-parity-matrix.md` | AI parity matrix template (lock-contract) |
| `09-acceptance-suite.md` | TEST 1–12 on native Tauri harness (no Playwright) |
| `10-file-by-file-build-order.md` | Ordered code tasks F1–F28 |

## Evidence base (spot-check anchors)

- Agent gating: `apps/editor-ui/src/features/editor/ai/hooks/use-agent-chat.ts:85-92,129-172`
- Tool support cache: `apps/editor-ui/src/features/editor/ai/runtime/model-capabilities.ts:122-160`
- L0–L4 + probe oracle: `apps/editor-ui/src/features/editor/ai/provider-registry.ts:15-34,275-316`
- Registry + prompt: `apps/editor-ui/src/features/editor/ai/tools/registry.ts:37,212-247`
- Profiles: `apps/editor-ui/src/features/editor/ai/tools/tool-profiles.ts:24-82`
- Planner (coarse): `apps/editor-ui/src/features/editor/ai/tools/capability-planner.ts:11-17,55-309,393-465`
- Bridge prerequisite: `apps/editor-ui/src/features/editor/bridge/native-event-bridge.ts:62-81,132-156`, `apps/editor-ui/src/features/browser-agent/browser-agent-client.ts:70-82`
- Owned Chromium fail-closed: `apps/desktop/src-tauri/src/browser/chromium.rs:1-89`, `apps/desktop/src-tauri/src/browser/runtime.rs:210`
- Browser runtime exists (both copies): `services/browser-agent-runtime/src/{adapter,cdp,index,observe}.mjs` + `apps/desktop/src-tauri/runtime-resources/browser-agent-runtime/src/*.mjs`
- Protocol drift: `apps/desktop/src-tauri/src/browser/protocol.rs:1-102` (`1.0` vs `1.1` in `runtime.rs:8` + `index.mjs:4`)
- Structured extraction (local, DOM-only): `apps/desktop/src-tauri/src/research.rs`
- Resolver ladder: `apps/editor-ui/src/features/editor/ai/tools/semantic-resolve.ts:219-260`, `apps/editor-ui/src/features/editor/ai/tools/resolve.ts:13-114`
- Silence default bug: `apps/editor-ui/src/features/editor/ai/tools/ai-tools.ts:111-158` (`mode ?? "balanced"`)
- Timeline placement optional: `apps/editor-ui/src/features/editor/ai/tools/browser-tools.ts:361-392`
- Transcribe: `apps/editor-ui/src/features/editor/ai/tools/ai-tools.ts:21-67`, `apps/editor-ui/src/features/editor/ai/utils/transcribe.ts:48-274`
- Envelope: `apps/editor-ui/src/features/editor/ai/runtime/agent-tasks.ts:377-420`
- Slash convergence: `apps/editor-ui/src/features/editor/ai/tools/run-tool.ts:1-124`, `apps/editor-ui/src/features/editor/ai/ui/ai-panel.tsx:365-450`, `apps/editor-ui/src/features/editor/ai/slash-commands.ts:7-15,169-172`
- Run lifecycle: `apps/editor-ui/src/features/editor/ai/runtime/agent-run.ts:22-51,82-160`
- Missing PendingTask: zero hits for `PendingTask|pendingTask|AWAITING_` in `apps/editor-ui/src`
