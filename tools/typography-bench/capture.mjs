// Phase 1C DOM preview capture harness (isolated tooling, NOT production code).
// Serves the preserved production build, drives Chrome via CDP (no Playwright),
// seeds the monster fixture through localStorage, captures monitor region.
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { readFileSync, writeFileSync, existsSync, statSync } from "node:fs";
import { extname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";

const here = fileURLToPath(new URL(".", import.meta.url));
const repoRoot = normalize(join(here, "..", ".."));
const outDir = join(repoRoot, "apps/editor-ui/out");
const PORT = 3107;
const CDP_PORT = 9333;
const CHROME = process.env.CHROME_PATH || "C:/Users/jishu/AppData/Local/Chromium/Application/chrome.exe";

const MIME = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json", ".woff2": "font/woff2", ".ttf": "font/ttf", ".png": "image/png", ".svg": "image/svg+xml", ".ico": "image/x-icon" };

function startServer() {
  const server = createServer((req, res) => {
    try {
      let p = decodeURIComponent(new URL(req.url, "http://x").pathname);
      if (p === "/") p = "/index.html";
      let file = normalize(join(outDir, p));
      if (!file.startsWith(normalize(outDir))) { res.writeHead(403); res.end(); return; }
      if (existsSync(file) && statSync(file).isDirectory()) {
        const idx = join(file, "index.html");
        file = existsSync(idx) ? idx : join(outDir, "index.html");
      }
      if (!existsSync(file) || !file) {
        // SPA fallback to index for client routes like /edit
        file = join(outDir, "index.html");
      }
      const data = readFileSync(file);
      res.writeHead(200, { "Content-Type": MIME[extname(file)] || "application/octet-stream" });
      res.end(data);
    } catch {
      res.writeHead(404); res.end();
    }
  });
  return new Promise((resolve) => server.listen(PORT, "127.0.0.1", () => resolve(server)));
}

function seedProject(canvasW, canvasH) {
  const monster = JSON.parse(readFileSync(join(repoRoot, "docs/text-subtitle-workstream/evidence/typo-phase0/monster_project.json"), "utf8"));
  const clips = {};
  for (const c of monster.clips) {
    const t = c.transform || {};
    clips[c.id] = {
      id: c.id,
      type: c.type,
      trackId: c.track_id,
      name: c.name,
      display: c.display,
      trim: c.trim,
      transform: {
        x: t.x ?? 0, y: t.y ?? 0,
        scaleX: t.scale_x ?? 1, scaleY: t.scale_y ?? 1,
        rotate: t.rotate ?? 0, opacity: t.opacity ?? 1,
        flipX: t.flip_x ?? false, flipY: t.flip_y ?? false,
        anchorX: t.anchor_x ?? 0.5, anchorY: t.anchor_y ?? 0.5,
      },
      details: c.details || {},
      appliedEffects: c.applied_effects || [],
      effectIds: [],
      keyframeIds: c.keyframe_ids || [],
    };
  }
  const tracks = {};
  const trackIds = [];
  for (const t of monster.tracks) {
    tracks[t.id] = {
      id: t.id, type: t.type, group: t.type === "video" ? "video" : "text",
      name: t.name, order: t.order, locked: false, muted: false, hidden: false,
      clipIds: t.clip_ids || [], solo: false, appliedEffects: [],
    };
    trackIds.push(t.id);
  }
  const seqId = "seq-typo-1";
  return {
    id: "proj-typo-1",
    name: "Phase1C Parity",
    version: 2,
    rootSequenceId: seqId,
    sequences: {
      [seqId]: {
        id: seqId, name: "Main", duration: 10000, fps: 30,
        canvas: { width: canvasW, height: canvasH },
        trackIds,
        background: { type: "color", value: "#000000" },
        timebase: { num: 30, den: 1 }, pixelAspect: { num: 1, den: 1 },
      },
    },
    tracks,
    clips,
    assets: {}, effects: {}, transitions: {}, captions: {}, keyframes: {}, markers: {},
    ui: {
      selection: ["clip-text"], playheadTime: 0, isPlaying: false, playbackRate: 1,
      markIn: null, markOut: null, zoom: 0.1, scrollX: 0, scrollY: 0,
      timelineVisible: true, activeMenuItem: null, showMenuItem: false,
      showControlItem: false, showToolboxItem: false, activeToolboxItem: null,
      floatingControl: null, drawerOpen: false, controItemDrawerOpen: false,
      typeControlItem: "", labelControlItem: "", cropTarget: null,
      cropArea: [0, 0, 0, 0], cropSrc: "", cropElement: null, cropFileLoading: false,
      cropSize: { width: 0, height: 0 }, projectId: "proj-typo-1",
      activeSequenceId: seqId,
    },
    uploads: [], folders: [], mediaAssets: [], showUploadModal: false,
    fonts: [], keyframesByClip: {},
    sceneMoveableRef: null,
    background: { type: "color", value: "#000000" },
    viewTimeline: true,
    timelineMarkers: [],
    globalGrading: { enabled: false, params: {} },
    masterVolume: 1,
  };
}

async function main() {
  const server = await startServer();
  const chrome = spawn(CHROME, [
    "--headless=new", "--disable-gpu-sandbox", "--no-sandbox",
    `--remote-debugging-port=${CDP_PORT}`, "--remote-allow-origins=*",
    "--window-size=1920,1080", "--hide-scrollbars", "--force-device-scale-factor=1",
    "--user-data-dir=" + join(here, "chrome-profile"),
    "about:blank",
  ], { stdio: "ignore" });

  const cleanup = () => { try { chrome.kill(); } catch {} try { server.close(); } catch {} };
  try {
    let targets = null;
    for (let i = 0; i < 40; i++) {
      try {
        const r = await fetch(`http://127.0.0.1:${CDP_PORT}/json/list`);
        targets = await r.json();
        if (targets?.length) break;
      } catch {}
      await new Promise((r) => setTimeout(r, 500));
    }
    if (!targets?.length) throw new Error("CDP target list empty");
    const page = targets.find((t) => t.type === "page") || targets[0];
    const ws = new WebSocket(page.webSocketDebuggerUrl);
    await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
    let nextId = 1;
    const pending = new Map();
    const send = (method, params = {}) => new Promise((resolve) => {
      const id = nextId++;
      pending.set(id, resolve);
      ws.send(JSON.stringify({ id, method, params }));
    });
    ws.onmessage = (ev) => {
      const msg = JSON.parse(ev.data);
      if (msg.id && pending.has(msg.id)) { pending.get(msg.id)(msg); pending.delete(msg.id); }
    };
    const evalJs = async (expr) => {
      const r = await send("Runtime.evaluate", { expression: expr, returnByValue: true, awaitPromise: true });
      return r.result?.result?.value;
    };

    await send("Page.enable");
    await send("Runtime.enable");
    await send("Emulation.setDeviceMetricsOverride", { width: 1920, height: 1080, deviceScaleFactor: 1, mobile: false });
    await send("Page.navigate", { url: `http://127.0.0.1:${PORT}/edit` });
    await new Promise((r) => setTimeout(r, 6000));
    const bootText = await evalJs("document.body.innerText.slice(0,300)");
    console.log("BOOT:", JSON.stringify(bootText));

    const seed1080 = JSON.stringify(seedProject(1920, 1080));
    await evalJs(`localStorage.setItem("acs_project_v1", ${JSON.stringify(seed1080)})`);
    await send("Page.reload");
    await new Promise((r) => setTimeout(r, 7000));
    const afterText = await evalJs("document.body.innerText.slice(0,600)");
    console.log("SEEDED:", JSON.stringify(afterText));
    const canvases = await evalJs(`Array.from(document.querySelectorAll("canvas")).map(c=>{const r=c.getBoundingClientRect(); return {w:c.width,h:c.height,x:r.x,y:r.y,ww:r.width,wh:r.height}}).filter(c=>c.ww>200)`);
    console.log("CANVASES:", JSON.stringify(canvases));

    async function capture(label, metrics) {
      await send("Emulation.setDeviceMetricsOverride", metrics);
      await new Promise((r) => setTimeout(r, 2500));
      const shot = await send("Page.captureScreenshot", { format: "png", captureBeyondViewport: false });
      const file = join(here, "out", label);
      writeFileSync(file, Buffer.from(shot.result.data, "base64"));
      console.log("CAPTURED", file);
    }
    await capture("dom_boot_1080p.png", { width: 1920, height: 1080, deviceScaleFactor: 1, mobile: false });
    // Monitor-region crop via element clip capture.
    const rect = await evalJs(`(() => { const cs = Array.from(document.querySelectorAll("canvas")).map(c=>{const r=c.getBoundingClientRect(); return {x:r.x,y:r.y,width:r.width,height:r.height}}).filter(c=>c.width>300); if(!cs.length) return null; cs.sort((a,b)=>(b.width*b.height)-(a.width*a.height)); return cs[0]; })()`);
    console.log("MONITOR_RECT:", JSON.stringify(rect));
    if (rect) {
      const shot = await send("Page.captureScreenshot", { format: "png", clip: { x: rect.x, y: rect.y, width: rect.width, height: rect.height, scale: 1 } });
      writeFileSync(join(here, "out", "dom_monitor_1080p.png"), Buffer.from(shot.result.data, "base64"));
      console.log("CAPTURED monitor 1080p");
    }
    ws.close();
  } finally {
    cleanup();
  }
}

main().catch((e) => { console.error("CAPTURE FAILED:", e); process.exit(1); });
