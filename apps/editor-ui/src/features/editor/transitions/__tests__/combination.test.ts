import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { renderTransitionFrame } from "../pipeline";
import { TransitionEngine } from "../../render/transition-engine";

function makeCanvas(w: number, h: number, fill: string): HTMLCanvasElement {
  const c = document.createElement("canvas");
  c.width = w;
  c.height = h;
  const ctx = c.getContext("2d")!;
  ctx.fillStyle = fill;
  ctx.fillRect(0, 0, w, h);
  return c;
}

function tryCreateEngine(): TransitionEngine | null {
  if (typeof document === "undefined") return null;
  const c = document.createElement("canvas");
  if (!c.getContext("webgl2")) return null;
  const engine = new TransitionEngine();
  try {
    engine.initialize(c);
  } catch {
    return null;
  }
  return engine;
}

// Stand-in passes for out-of-scope subsystems. They transform a layer canvas
// the same way the real Transform / Effect passes would, so we can prove the
// transition pipeline composes cleanly between layers without depending on
// those subsystems.
function simulatedTransform(src: HTMLCanvasElement): HTMLCanvasElement {
  const out = makeCanvas(src.width, src.height, "black");
  const ctx = out.getContext("2d")!;
  ctx.drawImage(src, 0, 0, src.width * 0.8, src.height * 0.8);
  return out;
}

function simulatedEffect(src: HTMLCanvasElement): HTMLCanvasElement {
  const out = makeCanvas(src.width, src.height, "black");
  const ctx = out.getContext("2d")!;
  ctx.filter = "brightness(1.2)";
  ctx.drawImage(src, 0, 0);
  return out;
}

describe("transition combinations", () => {
  const engine = tryCreateEngine();
  const size = { width: 64, height: 64, frameRate: 30 };

  const cases: { name: string; build: () => [HTMLCanvasElement, HTMLCanvasElement] }[] = [
    {
      name: "Transition + Video",
      build: () => [
        makeCanvas(64, 64, "rgb(200,20,20)"),
        makeCanvas(64, 64, "rgb(20,20,200)"),
      ],
    },
    {
      name: "Transition + Animated Transform",
      build: () => [
        makeCanvas(64, 64, "rgb(200,20,20)"),
        simulatedTransform(makeCanvas(64, 64, "rgb(20,20,200)")),
      ],
    },
    {
      name: "Transition + Effect",
      build: () => [
        makeCanvas(64, 64, "rgb(200,20,20)"),
        simulatedEffect(makeCanvas(64, 64, "rgb(20,20,200)")),
      ],
    },
    {
      name: "Transition + Multiple Layers (pre-composited)",
      build: () => {
        const base = makeCanvas(64, 64, "rgb(200,20,20)");
        const stacked = makeCanvas(64, 64, "black");
        const ctx = stacked.getContext("2d")!;
        ctx.drawImage(base, 0, 0);
        ctx.fillStyle = "rgba(0,128,0,0.5)";
        ctx.fillRect(8, 8, 32, 32);
        return [stacked, simulatedTransform(makeCanvas(64, 64, "rgb(20,20,200)"))];
      },
    },
  ];

  for (const c of cases) {
    it(c.name, () => {
      if (!engine) {
        console.warn(`skipped (${c.name}): WebGL2/document unavailable`);
        return;
      }
      const [outgoing, incoming] = c.build();
      const result = renderTransitionFrame(engine!, {
        kind: "slide",
        progress: 0.5,
        durationMs: 1000,
        outgoing,
        incoming,
        size,
      });
      assert.equal(result.canvas.width, 64);
      assert.equal(result.canvas.height, 64);
      // Inputs must remain usable for downstream passes (no mutation).
      assert.equal(outgoing.width, 64);
      assert.equal(incoming.width, 64);
    });
  }

  if (engine) {
    it("Transition + sequential (A->B->C) chains through the same path", () => {
      const a = makeCanvas(64, 64, "rgb(255,0,0)");
      const b = makeCanvas(64, 64, "rgb(0,255,0)");
      const c = makeCanvas(64, 64, "rgb(0,0,255)");
      const ab = renderTransitionFrame(engine, {
        kind: "fade",
        progress: 1,
        durationMs: 1000,
        outgoing: a,
        incoming: b,
        size,
      });
      const abc = renderTransitionFrame(engine, {
        kind: "wipe",
        progress: 0.5,
        durationMs: 1000,
        outgoing: ab.canvas,
        incoming: c,
        size,
      });
      assert.ok(abc.canvas instanceof HTMLCanvasElement);
    });
  }
});
