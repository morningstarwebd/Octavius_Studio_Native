/** Headless-Chromium rendering of the real stack SVG, both surfaces. */
import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { openBrowser } from "@remotion/renderer";
import { H, W } from "./fixtures";
import { references, type Scenario } from "./reference";

export interface Rendered {
  canvasAlpha: number[];
  cssMaskRed: number[];
}

function findBrowserExecutable(): string | null {
  const candidates = [
    "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
    "C:/Program Files/Microsoft/Edge/Application/msedge.exe",
    "C:/Program Files/Google/Chrome/Application/chrome.exe",
  ];
  return candidates.find((c) => existsSync(c)) ?? null;
}

export async function renderAll(scenarios: Scenario[], outDir: string): Promise<Rendered[]> {
  const browser = await openBrowser("chrome", {
    browserExecutable: findBrowserExecutable(),
    logLevel: "error",
    forceDeviceScaleFactor: 1,
  });
  try {
    const page = await browser.newPage({
      context: () => null,
      logLevel: "error",
      indent: false,
      pageIndex: 0,
      onBrowserLog: null,
      onLog: () => undefined,
    });
    await page.setViewport({ width: W, height: H, deviceScaleFactor: 1 });
    await page.goto({
      url: "data:text/html,<body style='margin:0;background:%23000'></body>",
      timeout: 30000,
    });
    const client = page._client();
    const send = (method: string, params?: Record<string, unknown>) =>
      (
        client.send as unknown as (
          m: string,
          p?: Record<string, unknown>,
        ) => Promise<{ value: { data: string } }>
      )(method, params);
    await send("Page.enable", {});

    const out: Rendered[] = [];
    for (const scenario of scenarios) {
      await page.evaluate(
        async ({ svg, w, h }: { svg: string; w: number; h: number }) => {
          document.body.innerHTML = "";
          const url = `data:image/svg+xml,${encodeURIComponent(svg)}`;
          const img = new Image();
          img.src = url;
          await img.decode();

          const canvas = document.createElement("canvas");
          canvas.width = w;
          canvas.height = h;
          canvas.id = "probe-canvas";
          const ctx = canvas.getContext("2d") as CanvasRenderingContext2D;
          ctx.drawImage(img, 0, 0, w, h);
          document.body.appendChild(canvas);

          const div = document.createElement("div");
          div.style.cssText = `width:${w}px;height:${h}px;background:#fff;mask-size:${w}px ${h}px;mask-repeat:no-repeat`;
          div.style.maskImage = `url("${url}")`;
          div.id = "probe-mask";
          document.body.appendChild(div);

          await new Promise((r) => setTimeout(r, 250));
        },
        { svg: scenario.svg, w: W, h: H },
      );

      const canvasAlpha = await page.evaluate(({ w, h }: { w: number; h: number }) => {
        const c = document.getElementById("probe-canvas") as HTMLCanvasElement;
        const d = c.getContext("2d")!.getImageData(0, 0, w, h).data;
        const a: number[] = [];
        for (let i = 3; i < d.length; i += 4) a.push(d[i]);
        return a;
      }, { w: W, h: H });

      const shot = await send("Page.captureScreenshot", {
        format: "png",
        clip: { x: 0, y: 0, width: W, height: H, scale: 1 },
      });
      const cssMaskRed = await page.evaluate(
        async ({ b64, w, h }: { b64: string; w: number; h: number }) => {
          const img = new Image();
          img.src = "data:image/png;base64," + b64;
          await img.decode();
          const c = document.createElement("canvas");
          c.width = w;
          c.height = h;
          const ctx = c.getContext("2d")!;
          ctx.drawImage(img, 0, 0);
          const d = ctx.getImageData(0, 0, w, h).data;
          const r: number[] = [];
          for (let i = 0; i < d.length; i += 4) r.push(d[i]);
          return r;
        },
        { b64: shot.value.data as string, w: W, h: H },
      );

      out.push({ canvasAlpha, cssMaskRed });
    }

    // Evidence: reference | rendered alpha | amplified diff, side by side.
    mkdirSync(outDir, { recursive: true });
    for (let i = 0; i < scenarios.length; i++) {
      const ref = references(scenarios[i]);
      const img = await page.evaluate(
        ({ alpha, red, l, w, h }: { alpha: number[]; red: number[]; l: number[]; w: number; h: number }) => {
          const panel = document.createElement("canvas");
          panel.width = w * 3 + 8;
          panel.height = h;
          const ctx = panel.getContext("2d")!;
          ctx.fillStyle = "#101010";
          ctx.fillRect(0, 0, panel.width, panel.height);
          for (let y = 0; y < h; y++) {
            for (let x = 0; x < w; x++) {
              const i = y * w + x;
              const v = Math.round(l[i] * 255);
              ctx.fillStyle = `rgb(${v},${v},${v})`;
              ctx.fillRect(x, y, 1, 1);
              const a = alpha[i];
              ctx.fillStyle = `rgb(${a},${a},${a})`;
              ctx.fillRect(w + 4 + x, y, 1, 1);
              const d = Math.abs(red[i] - v);
              const diff = d > 1 ? Math.min(255, d * 8) : 0;
              ctx.fillStyle = diff ? `rgb(${diff},${Math.round(diff / 4)},0)` : "#000";
              ctx.fillRect(2 * w + 8 + x, y, 1, 1);
            }
          }
          return panel.toDataURL("image/png");
        },
        {
          alpha: out[i].canvasAlpha,
          red: out[i].cssMaskRed,
          l: Array.from(ref.l),
          w: W,
          h: H,
        },
      );
      const name = scenarios[i].name.replace(/[^a-z0-9]+/gi, "-");
      writeFileSync(
        join(outDir, `${String(i).padStart(2, "0")}-${name}.png`),
        Buffer.from(img.split(",")[1], "base64"),
      );
    }
    return out;
  } finally {
    await browser.close({ silent: true }).catch(() => undefined);
  }
}
