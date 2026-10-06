# 10 — File-by-File Build Order (F1–F28, implementation-locked)

Build strictly in order. Each item states file, change, why, and example.
Phases 1–3 are hard gates: no Phase 4+ work counts until T2/T5 live traces exist.

## Phase 1 — No sendTools + live L0→L3 (TEST 1–2 entry)

- **F1 `ai/ui/ai-settings-dialog.tsx:754-766` + `ai/store/ai-store.ts:36-43,109-110`**
  — DELETE the `sendTools` production store field and its checkbox. Why:
  01 Rule 1 + 02.1 (no tool-configuration state may exist in product code).
- **F2 `ai/hooks/use-agent-chat.ts:85-92`** — build the registry
  unconditionally via `withAgentTaskEnvelope(buildEditorTools(), …)`; keep
  `!attached` branch as misbuild fallback only. Why: no flag may zero the
  product agent.
- **F3 `ai/provider-registry.ts:275-316`** — add `ensureAgentPathProbed(cfg)`
  with the exact contract in 02.2 (`res.steps?.stream`,
  `res.detail ?? res.error`, return `res.steps.tool_call`). Why: automatic
  readiness, no probe button, no `report` wrapper.
- **F5 `ai/hooks/use-agent-chat.ts:151-172` + `ai/ui/ai-panel.tsx`** —
  `toolSupport===false` yields existing `noToolsNotice` NL ("switch to a
  tool-capable model"), chatter unaffected. No new UI surface. Why: fallback
  is a message, not a screen.
- **F6 `ai/runtime/usage-store.ts:84-91`** — keep `recordAgentPlan` ledger
  internal with no `sendTools` dimension (removed with the field). Why:
  telemetry, not UI. Tests needing tool-less mode use mock/injection or a
  test-only build config.

## Phase 2 — Tauri + one editor mutation (TEST 2)

- **F7 `editor/bridge/native-event-bridge.ts:62-81,132-156`** — add
  `requireNative(cmd)` throwing `NATIVE_NOT_READY` guidance; keep
  `invokeNative` for optional paths. Why: off-shell silence → clear message.
- **F8 Live proof** — Desktop (`__TAURI_INTERNALS__` true): "Trim selected
  clip to 5s" → `trim_clip` → verified → one undo. Why: proves the six-link
  chain (model → tools → execute → side effect → result → continue).

## Phase 3 — Browser proof + protocol alignment (TEST 5–6 entry)

- **F9 `desktop/src-tauri/src/browser/protocol.rs:1-102`** — `1.0`→`1.1`,
  add `page.source|page.links|download.status|session.*`. Why: match
  `runtime.rs:8` + `index.mjs:4`; currently masked by `Value` passthrough.
- **F10 `desktop/scripts/stage-tauri-runtime.mjs`** — hash-compare staged vs
  `services/browser-agent-runtime/src/*.mjs`, fail build on drift. Why: dup
  already diverged once.
- **F11 Live proof** — `browser_open → navigate → observe → click` full trace
  to CDP/Chromium and back. Why: only proof that counts for browser.

## Phase 4 — PendingTask + states (TEST 3–4, 6, 10 unblock)

- **F12 NEW `ai/runtime/pending-tasks.ts`** — `PendingKind`
  (`clarification|selection|auth|approval`) + `PendingTask`
  `{id,runId,kind,tool,intent,resolved,missing,candidates?,choices?,question}`
  + create/consume/get/clear. Why: 04 — selection vs parameter disambiguation.
- **F13 `ai/runtime/agent-run.ts:22-51`** — add
  `awaiting-clarification|awaiting-selection|awaiting-user-auth|verifying`
  + edges; keep `done/cancelled` terminal. Why: UI/NL choreography states.
- **F14 `ai/tools/preconditions.ts` (NEW)** — `FieldClass` + `needsInput`
  + `needsInputResult`. Why: single NEEDS_INPUT contract for all tools.
- **F15 `ai/hooks/use-agent-chat.ts:138-180`** — pending-first `prepareStep`:
  resume injection, `awaiting-*` no-tool-storm, consume on completion. Why:
  second message continues same task.
- **F16 `ai/ui/ai-panel.tsx:365-450`** — tool slashes with missing fields
  create `PendingTask` instead of defaulting. Why: NL/slash convergence.

## Phase 5 — Precondition-aware tools (TEST 3–4, 8–9, 11)

- **F17 `ai/tools/ai-tools.ts:111-160`** — `remove_silence`/`analyze_silence`:
  `mode` missing → clarification NEEDS_INPUT (choices=INTENSITIES), no
  `?? "balanced"`; return `{verified, changed, mode, …}`; `clipId` auto.
  Extend `/silence` slash with mode arg. Why: 05.2.
- **F18 `ai/tools/browser-tools.ts:361-392`** — structured placement contract
  (05.3): LLM normalises to `placement: "playhead"|"end"|"time"` (+
  `dropTimeMs` iff `"time"`); executor resolves track (explicit →
  single-compatible → ask(selection)) and placement (time/playhead/end
  → resolve; missing → ask(clarification)) deterministically, never parsing
  NL phrases. Why: complete calls ("V2 at the end") ask nothing.
- **F19 `ai/tools/resolve.ts:86-114,161-171`** — no-ref + N assets + no
  selection → `ambiguous` candidates (not "not found"); selection fallback
  only for exactly-one-selected. Why: 05.4 (TEST 3).
- **F20 `ai/tools/ai-tools.ts:21-67` + `ai/utils/transcribe.ts:48-274`** —
  rewrite description to caption-backend reality; unify/map intensity enums;
  field classes (asset auto, language explicit→use / detectable→detect /
  else ask); wire/abort poll.
  Why: 05.5; stops model reasoning from stale docs.
- **F21 `ai/tools/capability-map.ts`** — add `fieldClasses` per tool. Why:
  machine source for 05.1.

## Phase 6 — Grants + semantic routing (TEST 5–9 chain)

- **F22 `ai/hooks/use-agent-chat.ts:108-180` + `ai/runtime/agent-tasks.ts`** —
  run-scoped grow-only grant + `needsCapability` escalation. Tests: retain
  `deep_browser` on "second one", escalate `media_library`. Why: 03.2–3.
- **F23 `ai/tools/capability-planner.ts:393-407` + `SYSTEM_PROMPT`
  (`tools/registry.ts:37+`) + `ai/slash-commands.ts:321-328,416`** — intent
  routing (stock vs online/named-site/generic-agent-decides), two-path prompt
  text, `/footage` vs `/browser` force. Why: 06.1 (no literal-word routing).

## Phase 7 — Context, verification, matrix (trust lock)

- **F24 `ai/runtime/agent-tasks.ts:25-55` + `ai/runtime/context-digest.ts`** —
  task `context{intent,query,candidates,selectedCandidate,downloadId,
  targetTrack,placement{kind:playhead|end|time,atMs?},pageStateId,browserSession,tab}`
  + digest section.
  Why: 07.1; multi-step memory without chat reconstruction.
- **F25 All mutating tools** — `{ok, verified(re-read), changed, echo}`; fix
  `remove_silence` (none) + tautological `verified:true` set. Why: 07.3.
- **F26 `08-parity-matrix.md`** — fill one row per UI action; new UI blocked
  on new row. Why: contractual completeness.

## Phase 8 — Acceptance (09, native harness only)

- **F27 Native Tauri E2E T1–T12** — no Playwright, no new browser deps. Why:
  product-architecture fidelity; live proof over unit-green.
- **F28 `SYSTEM_PROMPT` voice pass** — ask-only-missing, candidate refs,
  no config talk, verified-outcome reporting. Why: 01 voice + 07.3 trust.

## Explicit non-goals (locked)

`ToolLoopAgent` rewrite; all-tools-always; LLM→React clicks;
navigation; Playwright; simulated UI clicks; resolver removal; LLM-per-slash;
`search_and_download_and_import_video()` mega-tool; capability/config UI of any
kind.

**Superseded in part (2026-10).** This list previously also contained
`browser-agent-runtime` rewrite. The runtime's *internals* have since been
rebuilt — the transport was single-target, input was synthetic, and perception
was a string diff rather than a model. The non-goal it was protecting is
unchanged and still test-locked, and is the reason the rewrite was safe: one
owned Chromium on one profile, Agent X as the only reasoner, and local
no-API-key extraction. See `06-browser-media-orchestration.md` §6.3.

This is recorded as a supersession rather than a silent edit. A locked plan
whose locks quietly disappear is worse than one that is wrong on its face,
because the next reader has no way to tell which parts still bind.
