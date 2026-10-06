# 09 — Acceptance Suite (native Tauri harness — NO Playwright)

v1 correction applied: Playwright is not part of the product architecture
and must not be introduced. All E2E runs on the **native Tauri/in-process
harness actually kept**: Octavius Desktop → WebView → native bridge → Rust
→ (browser runtime → Chromium/CDP where applicable) → tool result →
ToolLoopAgent → engine state. Contract unit tests stay (planner, registry,
slash parsing, resolution, envelopes) but green units never substitute for
these twelve live runs.

Trace requirement for browser tests: one continuous trace must exist per run
(`Agent tool call → Rust browser command → worker command → CDP command →
Chromium → observation → tool result`).

## Current status (honest record)

Levels 1–2 (unit + integration against real modules) are implemented and green:
106 Agent X tests, plus 247 Rust tests. These cover every invariant and every
per-tool contract in the table below.

Levels 3–4 (native Tauri E2E / live acceptance) are **BLOCKED in this
environment** for two reasons that are environmental, not code defects:

- No Tauri desktop shell is running here, so `window.__TAURI_INTERNALS__` is
  absent and every native command is inert by design.
- Owned Chromium is not staged (`chromium/` is absent from the repo), so the
  browser runtime correctly fails closed with `BROWSER_RUNTIME_UNAVAILABLE`
  rather than falling back to an installed browser.

Each row below therefore records the automated coverage that exists now, and
what remains to be executed by hand in the desktop app.

| # | Stimulus | Expectation | Automated coverage | Live |
| - | -------- | ----------- | ------------------ | ---- |
| T1 | `Hi` | 0 tools, 0 editor actions, normal chatter | `ai-tool-capability.test.ts` trivial path; `agent-x-no-config-ui.test.ts` | pending |
| T2 | `Trim the selected clip to 5 seconds.` | planner → editor_core → `trim_clip` → mutation → re-read → one task / one undo | `agent-x-undo-cancel.test.ts` (real engine store), `agent-x-routing.test.ts` | pending |
| T3 | Three videos. `Import the video into the timeline.` | NO mutation; NL "which one…?" (selection PendingTask) | `agent-x-media-ambiguity.test.ts`, `agent-x-pending-task.test.ts` | pending |
| T4 | `Remove silence…` → `Aggressive.` | NO mutation, then resume same task → verified | `agent-x-silence.test.ts`, `agent-x-resume.test.ts` | pending |
| T5 | `Find me some scenic city sunset skyline footage.` (no "browser" word) | semantic route → browser available | `agent-x-routing.test.ts` | pending |
| T6 | `Use the second one.` | stored candidate + current `pageStateId` | `agent-x-task-context.test.ts`, `agent-x-pending-task.test.ts` | pending |
| T7 | `Download it.` | authorization → opaque `downloadId`, never a path | `browser-tools.ts` contract; native `DropMediaResult` | pending |
| T8 | `Import it to Project Media.` | asset appears → verified | `browser_add_to_timeline` re-read path | pending |
| T9 | `Put it on V2 at the end.` / `… at 10 seconds.` | structured placement → no question → verified | `agent-x-placement.test.ts` (11 cases) | pending |
| T10 | `Download this clip.` on login-gated site | `awaiting-user-auth` → takeover → resume → fresh observe | `agent-x-run-states.test.ts`, `agent-x-pending-task.test.ts` (auth kind) | pending |
| T11 | `Generate captions for the selected video.` | caption backend → S-track clips → verified | `ai-tools.ts` description + asset resolution; backend path is pre-existing | pending |
| T12 | `Stop.` mid run | no further provider call, tool, mutation, or orphan batch | `agent-x-undo-cancel.test.ts` (Invariant K), `agent-x-run-states.test.ts` | pending |

### Negative / recovery cases (automated)

| Case | Coverage |
| ---- | -------- |
| "the seventh one" when only three exist → no mutation, ask again | `agent-x-pending-task.test.ts` |
| Reply that cannot resolve candidates (`blue`, `I don't know`) | `agent-x-pending-task.test.ts`, `agent-x-resume.test.ts` |
| "blue" must not match the stem of `one.mp4` | `agent-x-pending-task.test.ts` (generic-name guard) |
| Tool-less model → clear NL notice, no diagnostics screen | `agent-x-auto-probe.test.ts` |
| Transport/stream failure never poisons the tool cache | `agent-x-auto-probe.test.ts` |
| `needsInput` creates zero undo entries, no orphan batch | `agent-x-undo-cancel.test.ts` |
| Read-only tool creates zero undo entries | `agent-x-undo-cancel.test.ts` |
| Grant never shrinks within a run | `agent-x-grant.test.ts` |
| Browser runtime source/staged drift is detected | `agent-x-runtime-drift.test.ts` |
| Protocol commands deserialize; version matches worker | `protocol.rs` unit tests (Rust) |
| Parity matrix has no empty/unknown cells | `agent-x-parity-matrix.test.ts` |

Entry precondition for every live run above: Octavius Desktop with
`!!window.__TAURI_INTERNALS__ === true`, owned Chromium staged
(`pnpm fetch:chromium`), and L3 tool-calling proven via automatic
`ensureAgentPathProbed` (02.2). L3-red aborts the suite with "switch to a
tool-capable model", not tool debugging.
