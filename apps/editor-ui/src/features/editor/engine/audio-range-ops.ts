/**
 * audio-range-ops.ts — editing operations over the audio workspace's time-range
 * selection. Every operation is non-destructive where the underlying engine
 * supports it; structural operations work purely through SPLIT_CLIP /
 * DELETE_CLIP, so they participate in ordinary undo.
 *
 * Operations act on the CURRENT range selection only. With no selection they
 * no-op (callers are expected to disable their buttons).
 *
 * Window coordinate contract: the range selection is CLIP-LOCAL milliseconds;
 * the engine speaks ABSOLUTE timeline milliseconds. All conversions happen
 * here through `display.from + local`.
 *
 * Atomicity: every mutating sequence is applied locally inside ONE
 * beginBatch/endBatch (one undo entry) and replayed in the SAME ORDER inside
 * ONE native batch (rollback-on-decline mirrors existing editor behavior).
 * Commands are RECORDED during the local leg — never reconstructed later —
 * so the native mirror always receives the exact sequence the local reducer
 * applied, including every SPLIT_CLIP that minted fresh ids.
 */

import {
  engineStore,
  type Clip,
  type EditorCommand,
} from "../engine/engine-core";
import {
  splitClip,
  deleteClips,
  updateDetails,
  setPlayhead,
  mergeClips,
} from "../engine/commands";
import { showEditorNotice } from "../editor-notice";
import { nativeContentRouter } from "../bridge/native-content-driver";
import { dispatchEditorCommand } from "../bridge/dispatch-facade";
import { nativePersistenceClient } from "../bridge/native-persistence-client";
import { hydrateFromNativeProject } from "../bridge/native-authority-hydrate";
import { audioEditorStore } from "../panels/audio-workspace/audio-editor-store";
import { seekToTimeMs } from "../player/native-seek";
import { addRangeEffect } from "./range-effects";
import { copyRangeToClipboard } from "./audio-range-clipboard";
import {
	clipDescriptors,
	mintedSince,
	replayRecordedBatch,
	type MintedClip,
} from "./audio-range-replay";

interface RangeContext {
  clip: Clip;
  startMs: number;
  endMs: number;
  startAbs: number;
  endAbs: number;
}

const clamp01 = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));

export function getRangeContext(): RangeContext | null {
  const sel = audioEditorStore.getState().rangeSelection;
  if (!sel) return null;
  const state = engineStore.getState();
  const clip = state.clips[sel.clipId];
  if (!clip) return null;
  const base = clip.display.from;
  const visible = Math.max(0, clip.display.to - base);
  const startMs = clamp01(Math.min(sel.startMs, sel.endMs), 0, visible);
  const endMs = clamp01(Math.max(sel.startMs, sel.endMs), 0, visible);
  if (endMs - startMs < 1) return null;
  return {
    clip,
    startMs,
    endMs,
    startAbs: base + startMs,
    endAbs: base + endMs,
  };
}

export const hasActiveRange = (): boolean => getRangeContext() !== null;

/** Atomic local batch + ordered native replay inside one native batch. */
function runAtomicOp(
  label: string,
  fn: (rec: (cmd: EditorCommand) => void) => void,
): void {
  const commands: EditorCommand[] = [];
  // Locally minted split segments per command index (id translation at
  // replay time — see audio-range-replay.ts).
  const mintedByIndex = new Map<number, MintedClip[]>();
  engineStore.beginBatch();
  const rec = (cmd: EditorCommand) => {
    const before = clipDescriptors(engineStore.getState().clips);
    const index = commands.length;
    commands.push(cmd);
    engineStore.dispatch(cmd);
    if (cmd.type === "SPLIT_CLIP") {
      const minted = mintedSince(before, clipDescriptors(engineStore.getState().clips));
      if (minted.length > 0) mintedByIndex.set(index, minted);
    }
  };
  try {
    fn(rec);
  } finally {
    engineStore.endBatch(label);
  }
  if (commands.length === 0) return;
  void (async () => {
    try {
      // Split-minted ids are translated during replay (audio-range-replay.ts):
      // verbatim replay silently diverges, because Rust mints its own segment
      // ids and answers `true` for deletes of unknown ids.
      await replayRecordedBatch(commands, mintedByIndex, {
        beginBatch: () => nativeContentRouter.batchBegin(),
        endBatch: () => nativeContentRouter.batchEnd(),
        cancelBatch: (restore) => nativeContentRouter.batchCancel(restore),
        dispatchNative: (cmd) => nativeContentRouter.dispatch(cmd),
        fetchNativeClips: async () => {
          const project = await nativePersistenceClient.getProject();
          return (project?.clips ?? {}) as Record<string, Clip>;
        },
      });
    } catch (err) {
      console.error("[audio-range-ops] native mirror failed", err);
      // D17: the local batch already committed. Restore the mirror from
      // native truth so a declined or failed replay cannot leave the two
      // stores describing different edits (the facade reconciles the same
      // way on a native decline). The batch itself was cancelled with
      // restore inside replayRecordedBatch.
      try {
        const project = await nativePersistenceClient.getProject();
        if (project) await hydrateFromNativeProject(project);
      } catch (reconcileError) {
        console.error("[audio-range-ops] reconcile after failed mirror failed", reconcileError);
      }
    }
  })();
}

function newClipIdsSince(since: Set<string>): string[] {
  const state = engineStore.getState();
  return Object.keys(state.clips).filter((id) => !since.has(id));
}

interface SplitResult {
  preId: string | null;
  midId: string | null;
  postId: string | null;
}

/**
 * Split at the window bounds and return the surviving segment ids.
 * Splits are recorded through `rec` so they reach the native mirror too.
 */
function splitRange(
  ctx: RangeContext,
  rec: (cmd: EditorCommand) => void,
): SplitResult {
  const state = engineStore.getState();
  const before0 = new Set(Object.keys(state.clips));
  let midId = ctx.clip.id;
  let preId: string | null = null;
  let postId: string | null = null;
  const from = ctx.clip.display.from;
  const to = ctx.clip.display.to;

  if (ctx.startAbs > from + 0.5 && ctx.startAbs < to - 0.5) {
    rec(splitClip(midId, ctx.startAbs));
    const stateNow = engineStore.getState();
    const ids = newClipIdsSince(before0);
    // D21: a linked split mints companions on OTHER tracks with the same
    // display range. Match by the source clip's track as well, or this can
    // pick a companion and act on the wrong linked clip.
    const sameTrack = (id: string) => stateNow.clips[id]?.trackId === ctx.clip.trackId;
    preId =
      ids.find((id) => {
        const c = stateNow.clips[id];
        return sameTrack(id) && c && c.display.to <= ctx.startAbs + 0.5;
      }) ?? null;
    const right = ids.find((id) => {
      const c = stateNow.clips[id];
      return sameTrack(id) && c && c.display.from >= ctx.startAbs - 0.5 && c.display.to > ctx.startAbs;
    });
    if (right) midId = right;
  }

  const midNow = engineStore.getState().clips[midId];
  if (!midNow) return { preId, midId: null, postId: null };
  const midTo = midNow.display.to;
  if (ctx.endAbs > midNow.display.from + 0.5 && ctx.endAbs < midTo - 0.5) {
    const before1 = new Set(Object.keys(engineStore.getState().clips));
    rec(splitClip(midId, ctx.endAbs));
    const ids = newClipIdsSince(before1);
    const stateNow = engineStore.getState();
    const sameTrack = (id: string) => stateNow.clips[id]?.trackId === midNow.trackId;
    const left = ids.find((id) => {
      const c = stateNow.clips[id];
      return (
        sameTrack(id) && c && c.display.from >= midNow.display.from - 0.5 && c.display.to <= ctx.endAbs + 0.5
      );
    });
    const right = ids.find((id) => {
      const c = stateNow.clips[id];
      return sameTrack(id) && c && c.display.from >= ctx.endAbs - 0.5;
    });
    postId = right ?? null;
    if (left) midId = left;
  }
  return { preId, midId, postId };
}

/** Delete the selected range, leaving the rest of the clip intact. */
export function deleteRange(): void {
  const ctx = getRangeContext();
  if (!ctx) return;
  runAtomicOp("Delete range", (rec) => {
    const { midId } = splitRange(ctx, rec);
    if (midId) rec(deleteClips([midId]));
  });
  clearRangeSelection();
  showEditorNotice("Range deleted");
}

/** Copies the range to the audio clipboard, then deletes it. */
export function cutRange(): void {
  const ctx = getRangeContext();
  if (!ctx) return;
  copyRangeToClipboard();
  deleteRange();
}

/** Keep only the selected range of the clip; drop the rest. */
export function trimToRange(): void {
  const ctx = getRangeContext();
  if (!ctx) return;
  runAtomicOp("Trim to selection", (rec) => {
    const { preId, postId } = splitRange(ctx, rec);
    const victims = [preId, postId].filter((v): v is string => !!v);
    if (victims.length > 0) rec(deleteClips(victims));
  });
  clearRangeSelection();
  showEditorNotice("Trimmed to selection");
}

/** Replace the selected range with silence (clip gain 0 — non-destructive). */
export function silenceRange(): void {
  const ctx = getRangeContext();
  if (!ctx) return;
  runAtomicOp("Silence range", (rec) => {
    const { midId } = splitRange(ctx, rec);
    if (midId) rec(updateDetails(midId, { volume: 0 }));
  });
  clearRangeSelection();
  showEditorNotice("Range silenced (clip gain 0)");
}

/** Fade in the selected range (through the segment's fadeInMs). */
export function fadeInRange(): void {
  const ctx = getRangeContext();
  if (!ctx) return;
  const fadeMs = Math.min(500, Math.floor((ctx.endMs - ctx.startMs) / 2));
  runAtomicOp("Fade in range", (rec) => {
    const { midId } = splitRange(ctx, rec);
    if (midId) rec(updateDetails(midId, { fadeInMs: fadeMs }));
  });
  clearRangeSelection();
}

/** Fade out the selected range (through the segment's fadeOutMs). */
export function fadeOutRange(): void {
  const ctx = getRangeContext();
  if (!ctx) return;
  const fadeMs = Math.min(500, Math.floor((ctx.endMs - ctx.startMs) / 2));
  runAtomicOp("Fade out range", (rec) => {
    const { midId } = splitRange(ctx, rec);
    if (midId) rec(updateDetails(midId, { fadeOutMs: fadeMs }));
  });
  clearRangeSelection();
}

/** Attach an ordinary audio effect as a RANGE effect on the selection. */
export function applyEffectToRange(
  kind: string,
  params: Record<string, number | string | boolean>,
): void {
  const ctx = getRangeContext();
  if (!ctx) {
    showEditorNotice("Select a time range first");
    return;
  }
  const state = engineStore.getState();
  const clip = state.clips[ctx.clip.id];
  if (!clip) return;
  const spectral = audioEditorStore.getState().spectralSelection;
  addRangeEffect(
    // D17: through the facade, not engineStore directly. A range effect
    // dispatched locally only is never mirrored and silently vanishes at the
    // next hydrate boundary.
    (cmd) => {
      void dispatchEditorCommand(cmd);
    },
    clip,
    kind,
    params,
    ctx.startMs,
    ctx.endMs,
    spectral ? { lowHz: spectral.lowHz, highHz: spectral.highHz } : undefined,
  );
  showEditorNotice("Effect applied to selection only");
}

/** Split the clip at both selection boundaries; keep all three segments. */
export function splitAtSelection(): void {
  const ctx = getRangeContext();
  if (!ctx) return;
  runAtomicOp("Split at selection", (rec) => {
    splitRange(ctx, rec);
  });
  clearRangeSelection();
  showEditorNotice("Split at selection");
}

/**
 * Join two selected adjacent audio clips back into one. Uses the engine's
 * MERGE_CLIPS (native + TS reducers enforce the same compatibility rules:
 * same track/type, adjacent display ranges, no applied effects).
 */
export function joinSelectedClips(): void {
  const state = engineStore.getState() as any;
  const sel: string[] = state.ui?.selection ?? [];
  if (sel.length !== 2) {
    showEditorNotice("Join needs exactly two adjacent selected clips (Ctrl/⌘-click to multi-select).");
    return;
  }
  const [aId, bId] = sel;
  const a = state.clips[aId];
  const b = state.clips[bId];
  if (!a || !b) return;
  const [first, second] = a.display.from <= b.display.from ? [a, b] : [b, a];
  const compatible =
    first.trackId === second.trackId &&
    first.type === second.type &&
    Math.abs(first.display.to - second.display.from) < 0.5;
  if (!compatible) {
    showEditorNotice("Join needs two adjacent clips on the same audio track.");
    return;
  }
  const firstFx = (first.appliedEffects ?? first.details?.appliedEffects ?? []) as unknown[];
  const secondFx = (second.appliedEffects ?? second.details?.appliedEffects ?? []) as unknown[];
  if (firstFx.length > 0 || secondFx.length > 0) {
    showEditorNotice("Join works only when neither clip has applied effects.");
    return;
  }
  runAtomicOp("Join clips", (rec) => rec(mergeClips([first.id, second.id])));
}

export {
  hasRangeClipboard,
  copyRangeToClipboard,
  pasteRangeAtPlayhead,
  loopRange,
} from "./audio-range-clipboard";
export function clearRangeSelection(): void {
  audioEditorStore.clearSelection();
}

export function seekToRangeStart(): void {
  const ctx = getRangeContext();
  if (!ctx) return;
  // PLAY-001A: authoritative pathway (store write via the direct-store
  // adapter this engine helper already uses, plus native transport/audio
  // seeks so the paused monitor follows).
  seekToTimeMs((cmd) => { engineStore.dispatch(cmd); }, ctx.startAbs);
}
