// Scene (not transition) render oracle for web-vs-native parity.
//
// Bundled by esbuild and run inside headless Edge (Playwright). Exposes
// `window.renderSceneRef({project, frameIndex})` which renders ONE frame of a
// project through the web editor's canonical golden path —
// `createExportSnapshot` + `renderSnapshotFrameToRgba` (CanvasRenderer) — and
// returns raw RGBA8 (base64) so Node can diff against the native
// `render_monitor` dump.
//
// This is the same renderer the golden-harness parity suite uses, so a
// mismatch means the native render genuinely diverges from what the web
// editor shows.

import { createExportSnapshot } from "../../apps/editor-ui/src/features/editor/render/export/snapshot";
import { renderSnapshotFrameToRgba } from "../../apps/editor-ui/src/features/editor/render/shared/golden-harness";
import { SnapshotEvaluationInput } from "../../apps/editor-ui/src/features/editor/render/shared/evaluation-input";
import { evaluateSceneAtTime } from "../../apps/editor-ui/src/features/editor/render/shared/preview-evaluation";

function toBase64(bytes: Uint8Array): string {
  let s = "";
  const CHUNK = 0x8000;
  for (let i = 0; i < bytes.length; i += CHUNK) {
    s += String.fromCharCode(...bytes.subarray(i, i + CHUNK));
  }
  return btoa(s);
}

export async function renderSceneRef(spec: {
  project: any;
  frameIndex: number;
}): Promise<{ b64: string; w: number; h: number }> {
  const snapshot = createExportSnapshot(spec.project);
  const rgba = await renderSnapshotFrameToRgba(snapshot, spec.frameIndex);

  // Diagnostics: if the frame comes back empty we must be able to tell whether
  // the scene itself was empty (harness bug) or the renderer drew nothing.
  const input = new SnapshotEvaluationInput(snapshot);
  const timeMs = (spec.frameIndex / snapshot.fps) * 1000;
  const evaluated = evaluateSceneAtTime(input, timeMs);
  const diag = {
    fps: snapshot.fps,
    timeMs,
    snapshotClips: Object.keys((snapshot as any).clips ?? {}).length,
    evaluatedClips: (evaluated.clips ?? []).map((c: any) => `${c.type}:${c.clipId}`),
  };
  return { b64: toBase64(rgba), w: snapshot.width, h: snapshot.height, diag };
}

(window as any).renderSceneRef = renderSceneRef;
