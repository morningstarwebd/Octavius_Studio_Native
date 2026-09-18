// Captures the WEB render of the shared parity scene and writes
// `preview_scene.rgba` for diffing against the native `native_scene.rgba`.
//
// Mirrors verify/capture-preview.mjs (esbuild bundle -> headless Edge with
// software WebGL/SwiftShader -> local http server for ES modules).
//
// Usage: cd apps/editor-ui && node ../../verify/parity/capture-scene.mjs

// playwright/esbuild live in an isolated workspace (they must NOT be added to
// the web app's dependencies). ESM ignores NODE_PATH, so resolve them by path.
import { createRequire } from "node:module";
const MODULES =
  process.env.PARITY_NODE_MODULES ??
  "C:/Users/jishu/.workbuddy-ai/binaries/node/workspace/node_modules/";
const require = createRequire(MODULES);
const { build } = require("esbuild");
const { chromium } = require("playwright");
import { dirname, join, normalize, extname } from "node:path";
import { fileURLToPath } from "node:url";
import { writeFileSync, readFileSync, existsSync } from "node:fs";
import { createServer } from "node:http";

const HERE = dirname(fileURLToPath(import.meta.url));
const VERIFY = dirname(HERE);
const dir = process.env.PARITY_DIR ?? HERE;
const EDGE = "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe";
const FRAME_INDEX = Number(process.env.SCENE_FRAME ?? 15); // 15 @ 30fps = 500ms

if (!existsSync(EDGE)) {
  console.error(`SKIP capture-scene: Edge not found at ${EDGE}`);
  process.exit(0);
}

async function main() {
  const cases = JSON.parse(readFileSync(join(dir, "scene-cases.json"), "utf8"));

  await build({
    entryPoints: [join(HERE, "scene-harness.ts")],
    bundle: true,
    format: "esm",
    platform: "browser",
    outfile: join(HERE, "_scene-bundle.js"),
    logLevel: "warning",
  });

  const browser = await chromium.launch({
    executablePath: EDGE,
    headless: true,
    args: [
      "--headless=new",
      "--use-gl=angle",
      "--use-angle=swiftshader",
      "--enable-unsafe-swiftshader",
      "--ignore-gpu-blocklist",
      "--no-sandbox",
    ],
  });
  const page = await browser.newPage();
  const verbose = process.env.SCENE_VERBOSE === "1";
  page.on("console", (m) => verbose && console.log("[console]", m.type(), m.text()));
  page.on("pageerror", (e) =>
    console.log("[pageerror]", e.message, "\n", (e.stack ?? "").split("\n").slice(0, 6).join("\n")),
  );
  page.on("requestfailed", (r) =>
    console.log("[reqfail]", r.url(), r.failure()?.errorText),
  );
  page.on("response", (r) => verbose && console.log("[resp]", r.status(), r.url()));

  const server = createServer((req, res) => {
    const urlPath = decodeURIComponent((req.url || "/").split("?")[0]);
    // Serve OUR page/bundle from verify/parity. Do not fall back to
    // verify/harness.html — that is the transition harness and imports
    // `_bundle.js`, which is a different bundle entirely.
    let file = normalize(join(HERE, urlPath === "/" ? "_scene.html" : urlPath));
    if (!file.startsWith(HERE)) {
      res.writeHead(403);
      res.end();
      return;
    }
    try {
      const body = readFileSync(file);
      res.writeHead(200, {
        "Content-Type": extname(file) === ".js" ? "text/javascript" : "text/html",
      });
      res.end(body);
    } catch {
      res.writeHead(404);
      res.end();
    }
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  const port = server.address().port;

  // Serve a real page from the same origin as the bundle — an inline module
  // script on an about:blank page cannot import over http.
  writeFileSync(
    join(HERE, "_scene.html"),
    `<!doctype html><html><body><script type="module">
       import { renderSceneRef } from "./_scene-bundle.js";
       window.renderSceneRef = renderSceneRef;
       window.__ready = true;
     </script></body></html>`,
  );
  await page.goto(`http://127.0.0.1:${port}/_scene.html`, { waitUntil: "load" });
  await page.waitForFunction(() => window.__ready === true, null, { timeout: 30000 });

  for (const c of cases) {
    const out = await page.evaluate(
      (spec) => window.renderSceneRef(spec),
      { project: c.project, frameIndex: c.frameIndex },
    );
    const buf = Buffer.from(out.b64, "base64");
    writeFileSync(join(dir, `preview_scene_${c.name}.rgba`), buf);
    console.log(`[SCENE-PREVIEW] ${c.name} ${out.w}x${out.h} -> ${buf.length} bytes`);
    console.log("[SCENE-DIAG]", c.name, JSON.stringify(out.diag));
  }

  await browser.close();
  server.close();
}

main().catch((e) => {
  console.error("capture-scene FAILED:", e?.message ?? e);
  process.exit(1);
});
