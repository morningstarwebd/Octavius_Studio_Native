# 02 — Execution Gates (no sendTools; automatic probe)

## 2.1 `sendTools` is removed from the production store (locked)

Was (`hooks/use-agent-chat.ts:85-92`, `store/ai-store.ts:36-43,109-110`):

```ts
const tools = useMemo(() => {
  if (!sendTools) return {}; // Gate 1 — user toggle can zero the agent
```

Locked invariant:

```text
Agent X is an agent.
Tools are always internally available.
Model capability determines whether tool calling can actually occur.
```

Locked change (no alternatives left open):

1. Delete the `sendTools` field from the production AI store
   (`ai-store.ts:36-43,109-110`) and the checkbox at
   `ui/ai-settings-dialog.tsx:754-766`.
2. Build the tool registry unconditionally at the call-site:

```ts
// Agent X is always an agent. The user controls model/provider, never plumbing.
const tools = useMemo(() => {
  const cfg = useAIStore.getState().connection;
  return withAgentTaskEnvelope(buildEditorTools(), {
    model: cfg?.model ?? null,
    provider: cfg?.id ?? null,
  });
}, [connection]);
```

3. Keep the `!attached → chat-only` branch (`use-agent-chat.ts:129-136`) as a
   defensive fallback only (empty registry = programming/build failure, not
   user choice).
4. Tests needing a tool-less agent use a mock/injection or test-only build
   configuration — never a production Zustand field. `recordAgentPlan`
   carries no `sendTools` dimension.

Why: keeps the "no tool configuration UI" principle internally consistent,
not just visually consistent. There is no supported product state in which
the user disables the agent's core behavior.

## 2.2 L0→L3 probe becomes automatic and silent

Verified base: `provider-registry.ts:15-34` ladder, `probeAgentPath():275-316`
(real `octavius_ai_stream_probe`; oracle writes `setToolSupport` only when
the stream step passes), live 400-observer
(`gateway/gateway-model.ts:882-892`), consumer
(`hooks/use-agent-chat.ts:151-172` → `mode="chat-only" + noToolsNotice`).

Locked contract — `probeAgentPath()` returns the probe result with `steps`
directly on the result object (no nested `report` wrapper). Implement
exactly this shape (field names for the error case follow the actual
`AgentProbeResult` type):

```ts
// provider-registry.ts — new
export async function ensureAgentPathProbed(
  cfg: AIConnectionConfig,
): Promise<boolean> {
  const cached = getToolSupport(cfg.id, cfg.model);
  if (cached !== null) return cached;

  const res = await probeAgentPath(cfg);

  if (!res.steps?.stream) {
    throw new Error(
      res.detail ?? res.error ?? "Agent transport failed before tool calling.",
    );
  }

  return res.steps.tool_call; // cached inside probeAgentPath
}
```

Flow:

```text
Provider/model selected (or first agent send with unknown model)
        ↓
ensureAgentPathProbed() — silent, debounced, cached per provider\nmodel
        ↓
tool calling?
   ├── yes → normal agent run
   └── no  → clear NL explanation via existing noToolsNotice
             (capability-planner.ts:612-617):
             "This model doesn't support agent actions. Switch to a
              tool-capable model." — actionable asks get it, chatter answers
              normally. No diagnostics screen.
```

Keep internally: `recordAgentPlan(profiles, toolCount)` ledger
(`runtime/usage-store.ts:84-91`) + `toolSupport` cache + 400-observer.
These are engineering telemetry, not product UI.

## 2.3 Tauri prerequisite stays a hard gate (message, not setting)

`bridge/native-event-bridge.ts:62-81,132-156` + `browser-agent-client.ts:70-82`:
outside Tauri (`!window.__TAURI_INTERNALS__`), `invokeNative` returns `null`
and browser calls throw `BROWSER_NOT_READY`.

Locked behaviour: attempting any native/browser action off-shell yields the
existing guidance ("Open the Octavius Studio desktop app instead of
localhost…"), not a toggle or settings page. First live proof (Phase 1 in
`10-file-by-file-build-order.md`) must run inside Octavius Desktop with
`!!window.__TAURI_INTERNALS__ === true`.

## 2.4 Owned Chromium stays fail-closed

`browser/chromium.rs:1-89` release accepts only
`<exe-dir>/resources/chromium/chrome.exe`, else
`BROWSER_RUNTIME_UNAVAILABLE` (`browser/runtime.rs:210,585-589`). Binary
absent by design until `pnpm fetch:chromium` + stage script runs
(`apps/desktop/scripts/stage-tauri-runtime.mjs:28`).

No change except: surface the exact code to the agent transcript so it can
say "browser runtime isn't installed" instead of generic failure (see 06).
