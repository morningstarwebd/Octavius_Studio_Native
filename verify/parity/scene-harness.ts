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
import { compileScene } from "../../apps/editor-ui/src/features/editor/render/shared/compile-scene";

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

  // The shared parity scene is a single solid-red `image` clip whose
  // `details.src` is "parity-solid". Both engines key media by that src: the
  // native side is handed a solid-red `FrameProvider` (`scene_parity.rs`), so
  // the web side must hand the golden renderer the *identical* solid-red image,
  // or the diff compares two different pictures.
  //
  // Return null for any other clip so a fixture mismatch shows up as an empty
  // frame (a loud FAIL), never as a silent pass.
  const resolveMedia = async (nodeId: string): Promise<CanvasImageSource | null> => {
    if (nodeId !== "img1") return null;
    const canvas = document.createElement("canvas");
    canvas.width = 64;
    canvas.height = 64;
    const ctx = canvas.getContext("2d")!;
    ctx.fillStyle = "rgb(255,0,0)";
    ctx.fillRect(0, 0, 64, 64);
    return canvas;
  };

  const rgba = await renderSnapshotFrameToRgba(snapshot, spec.frameIndex, resolveMedia);

  // Diagnostics: if the frame comes back empty we must be able to tell whether
  // the scene itself was empty (harness bug) or the renderer drew nothing.
  const input = new SnapshotEvaluationInput(snapshot);
  const timeMs = (spec.frameIndex / snapshot.fps) * 1000;
  const evaluated = evaluateSceneAtTime(input, timeMs);
  const first: any = (evaluated.clips ?? [])[0];
  const snapFirst: any = Object.values((snapshot as any).clips ?? {})[0];
  const scene = compileScene(input);
  const node: any = Array.from((scene as any).nodeIndex?.values?.() ?? [])[0];
  const diag = {
    fps: snapshot.fps,
    timeMs,
    snapshotClips: Object.keys((snapshot as any).clips ?? {}).length,
    evaluatedClips: (evaluated.clips ?? []).map((c: any) => `${c.type}:${c.clipId}`),
    snapshotFirstTransform: snapFirst?.transform,
    compiledNodeTracks: node?.tracks
      ? {
          scaleX: node.tracks.scaleX?.staticValue,
          x: node.tracks.x?.staticValue,
          opacity: node.tracks.opacity?.staticValue,
        }
      : undefined,
    firstTransform: first?.transform,
    firstCompositing: first?.compositing,
  };
  return { b64: toBase64(rgba), w: snapshot.width, h: snapshot.height, diag };
}

(window as any).renderSceneRef = renderSceneRef;
