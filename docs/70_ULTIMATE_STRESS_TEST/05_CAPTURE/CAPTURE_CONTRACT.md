# Capture contract — what must be recorded

## Per-step mandatory captures

1. **Step JSON** — schema in `../00_CHARTER/DEFINITION_OF_DONE.md` §3.
2. **Console events** — all `Runtime.consoleAPICalled` and `Log.entryAdded` with level,
   text, timestamp, and stack when present.
3. **Page errors** — `Runtime.exceptionThrown`, `unhandledrejection`, `error` events.
4. **CDP metrics** — `Performance.getMetrics` before and after:
   `Timestamp`, `AudioHandlers`, `Documents`, `Frames`, `JSEventListeners`,
   `LayoutCount`, `RecalcStyleCount`, `LayoutDuration`, `RecalcStyleDuration`,
   `ScriptDuration`, `TaskDuration`, `JSHeapUsedSize`, `JSHeapTotalSize`, `Nodes`.
5. **Long tasks** — in-page `PerformanceObserver({entryTypes:['longtask']})`, persisted
   with `startTime`, `duration`, `attribution`.
6. **Tracing** — phase-level `Tracing.start/end` with `devtools.timeline`,
   `disabled-by-default-devtools.timeline`, `v8.execute`, `blink.user_timing`, `toplevel`.
7. **Screenshot** — at each checkpoint, plus on any failure.
8. **Native log offsets** — byte offset into each process log before and after the step.
9. **Project hash** — canonical project dump + SHA-256 at CK0–CK7.
10. **In-app probes** — `takePerfProbeSnapshot()`, `__compositionRenderMs`, `__storePerf`,
    `__mediaPerf`, `__octaviusPresentationTrace.dump()`.

## Full-timeline screenshot

The user explicitly requires the **entire** timeline, not the viewport:

```js
const rect = await Runtime.evaluate("(() => { const e=document.querySelector('[data-timeline-content]'); const r=e.getBoundingClientRect(); return {x:r.x+scrollX,y:r.y+scrollY,width:r.width,height:r.height}; })()");
Page.captureScreenshot({ format:'png', captureBeyondViewport:true,
  clip:{ x:rect.x, y:rect.y, width:rect.width, height:rect.height, scale:1 } });
```

If `width × height` exceeds CDP's capture limit, tile horizontally with overlapping
clips and record every tile path plus a stitching manifest. Never silently downscale:
record the scale factor used.

## Failure capture

A failed step still produces:
- `steps/<id>.json` with `result: "Fail"` or `"Blocked"`.
- `captures/<id>-FAIL.png` (best-effort; if impossible, write `FAILED_<id>.txt`).
- exact error string and log offsets.
- findings entry id.

## Retention

Nothing in `07_RAW/` is deleted or rewritten after capture. Redaction is done on a
**copy** for published reports. `07_RAW/media/` binaries are not committed but are hashed.
