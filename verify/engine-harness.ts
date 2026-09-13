// Preview (WebGL) transition oracle for native-vs-preview parity.
//
// Bundled by esbuild and run inside headless Edge (Playwright). Exposes
// `window.renderRef(spec)` which renders ONE transition frame with the real
// Preview `TransitionEngine` at an explicit `progress` and returns the raw
// RGBA8 bytes (base64) so Node can diff against the native WGSL dump.
//
// This uses the EXACT preview render path the editor uses
// (renderTransitionFrame -> family renderer -> TransitionEngine.execute), so a
// mismatch here means the native export genuinely diverges from what the user
// sees in the Preview.

import { createTransitionEngine } from "../video-editor/src/features/editor/render/transition-engine";
import { renderTransitionFrame } from "../video-editor/src/features/editor/transitions/pipeline";

const W = 64;
const H = 64;

function solidCanvas(r: number, g: number, b: number): HTMLCanvasElement {
  const c = document.createElement("canvas");
  c.width = W;
  c.height = H;
  const ctx = c.getContext("2d")!;
  ctx.fillStyle = `rgb(${r},${g},${b})`;
  ctx.fillRect(0, 0, W, H);
  return c;
}

let engine: any = null;
let engineCanvas: HTMLCanvasElement | null = null;

async function getEngine() {
  if (!engine) {
    engineCanvas = document.createElement("canvas");
    engineCanvas.width = W;
    engineCanvas.height = H;
    engine = createTransitionEngine();
    const ok = await engine.initialize(engineCanvas as HTMLCanvasElement);
    if (!ok) throw new Error("TransitionEngine.initialize returned false");
  }
  return engine;
}

export async function renderRef(spec: {
  kind: string;
  progress: number;
  durationMs?: number;
  params?: Record<string, number>;
}): Promise<{ b64: string; w: number; h: number }> {
  const eng = await getEngine();
  const out = solidCanvas(255, 0, 0);
  const inc = solidCanvas(0, 0, 255);

  const res = renderTransitionFrame(eng, {
    kind: spec.kind,
    progress: spec.progress,
    durationMs: spec.durationMs ?? 1000,
    outgoing: out,
    incoming: inc,
    size: { width: W, height: H },
    params: spec.params ?? {},
    frame: 0,
    extraTexture: null,
  });
  const read = document.createElement("canvas");
  read.width = W;
  read.height = H;
  const rctx = read.getContext("2d")!;
  rctx.drawImage(res.canvas as HTMLCanvasElement, 0, 0);
  const data = rctx.getImageData(0, 0, W, H).data;
  let binary = "";
  for (let i = 0; i < data.length; i++) binary += String.fromCharCode(data[i]);
  return { b64: btoa(binary), w: W, h: H };
}

(window as any).renderRef = renderRef;
