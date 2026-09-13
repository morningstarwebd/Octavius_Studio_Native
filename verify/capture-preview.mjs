// Builds the engine harness bundle and renders the Preview (WebGL) frames for a
// curated set of transition kinds at fixed progress values, writing
// `<dir>/preview_<kind>_<p>.rgba` files. Diff these against the native WGSL
// dumps produced by the Rust `dump_native_parity_frames` test.
//
// Usage: node verify/capture-preview.mjs

import { build } from "esbuild";
import { chromium } from "playwright";
import { fileURLToPath } from "node:url";
import { dirname, join, normalize, extname } from "node:path";
import { writeFileSync, mkdirSync, readFileSync } from "node:fs";
import { createServer } from "node:http";

const __dirname = dirname(fileURLToPath(import.meta.url));
const OUT = process.env.TRANSITION_PARITY_DIR || "D:/caption-tool-master/verify/frames";
const EDGE = "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe";

// Driven by the authoritative catalog (verify/kind-manifest.json), generated
// from family-map.ts via generate-manifest.mjs. Native kind names only.
const MANIFEST = JSON.parse(readFileSync(join(__dirname, "kind-manifest.json"), "utf8"));
const KINDS = MANIFEST.map((e) => e.kind);
const PROGRESS = [0.0, 0.25, 0.5, 0.75, 1.0];

async function main() {
  // 1. Bundle the engine harness for the browser.
  await build({
    entryPoints: [join(__dirname, "engine-harness.ts")],
    bundle: true,
    format: "esm",
    platform: "browser",
    outfile: join(__dirname, "_bundle.js"),
    logLevel: "info",
  });

  // 2. Launch headless Edge with software WebGL2 (SwiftShader).
  const browser = await chromium.launch({
    executablePath: EDGE,
    headless: true,
    args: [
      "--headless=new",
      "--use-gl=angle",
      "--use-angle=swiftshader",
      "--enable-unsafe-swiftshader",
      "--ignore-gpu-blocklist",
      "--enable-webgl",
      "--disable-gpu-sandbox",
      "--no-sandbox",
    ],
  });
  const page = await browser.newPage();
  page.on("console", (m) => console.log("[page]", m.text()));
  page.on("pageerror", (e) => console.log("[pageerror]", e.message));

  // Serve verify/ over http so the module script loads (file:// blocks module
  // CORS) and crypto.randomUUID is available (secure context).
  const server = createServer((req, res) => {
    const urlPath = decodeURIComponent((req.url || "/").split("?")[0]);
    const file = normalize(join(__dirname, urlPath === "/" ? "harness.html" : urlPath));
    if (!file.startsWith(__dirname)) {
      res.writeHead(403);
      res.end();
      return;
    }
    try {
      const body = readFileSync(file);
      const ct =
        extname(file) === ".js" ? "text/javascript" : "text/html";
      res.writeHead(200, { "Content-Type": ct });
      res.end(body);
    } catch {
      res.writeHead(404);
      res.end();
    }
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  const port = server.address().port;

  await page.goto(`http://127.0.0.1:${port}/harness.html`);
  await page.waitForFunction(() => typeof window.renderRef === "function", null, {
    timeout: 30000,
  });

  mkdirSync(OUT, { recursive: true });

  for (const kind of KINDS) {
    for (const p of PROGRESS) {
      try {
        const { b64 } = await page.evaluate(
          (spec) => window.renderRef(spec),
          { kind, progress: p },
        );
        const buf = Buffer.from(b64, "base64");
        const path = join(OUT, `preview_${kind}_${Math.round(p * 100)}.rgba`);
        writeFileSync(path, buf);
        console.log(`[PARITY-PREVIEW] wrote ${path} (${buf.length} bytes)`);
      } catch (e) {
        console.error(`[PARITY-PREVIEW] ${kind}@${p} FAILED: ${e?.message || e}`);
      }
    }
  }

  await browser.close();
  server.close();
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
