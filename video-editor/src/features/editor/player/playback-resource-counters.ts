// playback-resource-counters.ts
//
// Live active-handle counters for loop-degradation leak detection (Issue 2).
//
// The symptom: playback is clean on loop #1 but lags then freezes on loops
// #2-#4. That pattern points to accumulation — rVFC chains, rAF loops, store
// listeners, or registries that are created but never fully released, so each
// loop adds more per-frame work. These counters track EXACTLY how many such
// handles are live at any moment, so [Playback:LOOP-STATE] can show whether
// they grow across loops.
//
// rafActive semantics (IMPORTANT):
//   A requestAnimationFrame callback fires exactly ONCE, then may reschedule.
//   Counting every reschedule (as a naive call-site wrapper would) makes the
//   number grow unboundedly even in a healthy loop — that is a measurement
//   artifact, not 15k pending callbacks. So rAF tracking is done by patching
//   window.requestAnimationFrame: the handle is ADDED when scheduled and
//   REMOVED when the callback FIRES (or is cancelled). rafActive therefore
//   counts genuinely-pending callbacks. trackRaf/untrackRaf are pass-throughs
//   so existing call-site wrappers don't double-count.
//
// rvfcActive semantics:
//   requestVideoFrameCallback is element-scoped (not patchable globally), so it
//   is tracked at the call sites via trackRvfc/untrackRvfc. The rVFC chain in
//   player.tsx was the prime suspect and IS leaked by the app (fixed there);
//   untrack happens on explicit cancel, so rvfcActive reflects real pending
//   rVFC handles.

const _rvfc = new Set<number>();
const _raf = new Set<number>();
let _storeListeners = 0;
let _rafPatched = false;

function patchRaf(): void {
  if (_rafPatched || typeof window === "undefined") return;
  const w = window as any;
  const origRaf = w.requestAnimationFrame?.bind(w);
  const origCancel = w.cancelAnimationFrame?.bind(w);
  if (typeof origRaf !== "function") return;

  w.requestAnimationFrame = function (cb: FrameRequestCallback): number {
    const h = origRaf(function (this: unknown, t: number) {
      // The callback fired — this handle is no longer pending.
      _raf.delete(h);
      return (cb as (time: number) => unknown).call(this, t);
    } as FrameRequestCallback);
    if (typeof h === "number") _raf.add(h);
    return h;
  };

  if (typeof origCancel === "function") {
    w.cancelAnimationFrame = function (h: number): void {
      if (typeof h === "number") _raf.delete(h);
      origCancel(h);
    };
  }
  _rafPatched = true;
}

export function trackRvfc(h: number): number {
  if (typeof h === "number" && h > 0) _rvfc.add(h);
  return h;
}
export function untrackRvfc(h: number): void {
  if (typeof h === "number" && h > 0) _rvfc.delete(h);
}
export function getRvfcActive(): number {
  return _rvfc.size;
}

// Pass-throughs: real rAF tracking is via the patched requestAnimationFrame.
// Kept so call sites that wrap (trackRaf(requestAnimationFrame(...))) and
// explicitly untrackRaf on cancel remain correct without double counting.
export function trackRaf(h: number): number {
  return h;
}
export function untrackRaf(h: number): void {
  if (typeof h === "number" && h > 0) _raf.delete(h);
}
export function getRafActive(): number {
  if (typeof window !== "undefined") patchRaf();
  return _raf.size;
}

export function setStoreListeners(n: number): void {
  _storeListeners = n;
}
export function getStoreListeners(): number {
  return _storeListeners;
}

// Patch eagerly in the browser so the count is accurate from the first frame.
if (typeof window !== "undefined") patchRaf();
