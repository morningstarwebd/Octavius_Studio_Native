# Harness policy

**No new browser-automation dependency.** The repo engineering rules forbid Playwright
and unnecessary browser automation; the existing harness uses raw Chrome DevTools
Protocol and is reused unchanged except for documented selector/timing fixes.

## Reused tools

Location: `docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/behavioral/tools/`

| Tool | Use in this program |
|---|---|
| `cdp-client.mjs` | attach to `127.0.0.1:9222`, evaluate, screenshot, capture CDP events |
| `run-session-full.mjs` | phase driver pattern (close stale tabs, reload, log) |
| `actions.mjs` | named actions; fix the panel-expansion selector before use |
| `fixture-30min-real.mjs` | pattern for real-media fixture injection (extend to 4–5 h) |
| `probe-dom.mjs`, `probe-fixture.mjs`, `probe-expand.mjs`, `probe-interactions.mjs`, `probe-timing.mjs` | targeted diagnostics |
| `compare_behavioral.py` | post-run comparison only if a second lane is captured |

## Required fixes before reuse

1. Panel expansion must sample
   `#panel-expansion-layer [data-expand-flight="active"]`, not
   `[data-panel-id="timeline"]` (`actions.mjs:109-124` bug).
2. Expansion timing must come from `Animation.getTiming()` / CDP tracing, not sample
   wall-clock (prior samples were ~1.8 s for a 420 ms animation).
3. Use real `Input.dispatchMouseEvent` with `clickCount: 2` on the **inner**
   `.studio-panel`; synthetic `dblclick` on the outer shell does nothing.
4. Clip identity: no `data-clip-id` in DOM; use `.clip` plus `style.left`/`title`.
5. Context menu rows have no `role=menu`/`menuitem`; collect leaf button text.

## New scripts created during the run

If a new driver is needed, it is written into this `tools/` folder, passes
`node --check`, and its exact invocation is recorded in `../01_PLAN/EXECUTION_SEQUENCE.md`.
No script writes outside `07_RAW/`. No script deletes captured artifacts.

## In-app instrumentation to call, not reimplement

`window.__octaviusPerf`, `takePerfProbeSnapshot()`, `window.__compositionRenderMs`,
`window.__storePerf`, `window.__mediaPerf`,
`window.__octaviusPresentationTrace.dump()`, `pvLog` console lines.
Do not enable `?perf=quiet` or `?perf=1`: they suppress console and disarm the probe.
