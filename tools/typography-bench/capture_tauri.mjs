// Phase 1C Tauri desktop capture (isolated tooling, NOT production code).
// Launches the prebuilt shell with WebView2 CDP, seeds monster fixture,
// captures Program Monitor region at 1080p and DSF-2 (3840px) widths.
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { readFileSync, writeFileSync, existsSync, statSync } from "node:fs";
import { extname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";

const here = fileURLToPath(new URL(".", import.meta.url));
const repoRoot = normalize(join(here, "..", ".."));
const CDP_PORT = 9334;
const EXE = process.env.TAURI_EXE || "D:/octavius-tauri-target/debug/octavius-tauri-shell.exe";

function seedProject(canvasW, canvasH) {
  const monster = JSON.parse(readFileSync(join(repoRoot, "docs/text-subtitle-workstream/evidence/typo-phase0/monster_project.json"), "utf8"));
  const clips = {};
  for (const c of monster.clips) {
    const t = c.transform || {};
    clips[c.id] = {
      id: c.id, type: c.type, trackId: c.track_id, name: c.name,
      display: c.display, trim: c.trim,
      transform: {
        x: t.x ?? 0, y: t.y ?? 0, scaleX: t.scale_x ?? 1, scaleY: t.scale_y ?? 1,
        rotate: t.rotate ?? 0, opacity: t.opacity ?? 1,
        flipX: t.flip_x ?? false, flipY: t.flip_y ?? false,
        anchorX: t.anchor_x ?? 0.5, anchorY: t.anchor_y ?? 0.5,
      },
      details: c.details || {},
      appliedEffects: c.applied_effects || [],
      effectIds: [], keyframeIds: c.keyframe_ids || [],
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
    id: "proj-typo-1", name: "Phase1C Parity", version: 2, rootSequenceId: seqId,
    sequences: { [seqId]: { id: seqId, name: "Main", duration: 10000, fps: 30, canvas: { width: canvasW, height: canvasH }, trackIds, background: { type: "color", value: "#000000" }, timebase: { num: 30, den: 1 }, pixelAspect: { num: 1, den: 1 } } },
    tracks, clips,
    assets: {}, effects: {}, transitions: {}, captions: {}, keyframes: {}, markers: {},
    ui: {
      selection: ["clip-text"], playheadTime: 0, isPlaying: false, playbackRate: 1,
      markIn: null, markOut: null, zoom: 0.1, scrollX: 0, scrollY: 0,
      timelineVisible: true, activeMenuItem: null, showMenuItem: false,
      showControlItem: false, showToolboxItem: false, activeToolboxItem: null,
      floatingControl: null, drawerOpen: false, controItemDrawerOpen: false,
      typeControlItem: "", labelControlItem: "", cropTarget: null,
      cropArea: [0, 0, 0, 0], cropSrc: "", cropElement: null, cropFileLoading: false,
      cropSize: { width: 0, height: 0 }, projectId: "proj-typo-1", activeSequenceId: seqId,
    },
    uploads: [], folders: [], mediaAssets: [], showUploadModal: false,
    fonts: [], keyframesByClip: {}, sceneMoveableRef: null,
    background: { type: "color", value: "#000000" }, viewTimeline: true,
    timelineMarkers: [], globalGrading: { enabled: false, params: {} }, masterVolume: 1,
  };
}

const MIME = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json", ".woff2": "font/woff2", ".ttf": "font/ttf", ".png": "image/png", ".svg": "image/svg+xml", ".ico": "image/x-icon" };

function startDevServer(outDir) {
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
      if (!existsSync(file)) file = join(outDir, "index.html");
      const data = readFileSync(file);
      res.writeHead(200, { "Content-Type": MIME[extname(file)] || "application/octet-stream" });
      res.end(data);
    } catch {
      res.writeHead(404); res.end();
    }
  });
  return new Promise((resolve) => server.listen(3000, "127.0.0.1", () => resolve(server)));
}

async function main() {
  const outDir = join(repoRoot, "apps/editor-ui/out");
  const devServer = await startDevServer(outDir);
  const gstBin = join(repoRoot, "apps/desktop/src-tauri/gstreamer-runtime/bin");
  const env = {
    ...process.env,
    PATH: gstBin + ";" + (process.env.PATH || ""),
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${CDP_PORT} --remote-allow-origins=*`,
  };
  const app = spawn(EXE, [], { env, stdio: "ignore", detached: false });
  const kill = () => { try { app.kill(); } catch {} };
  try {
    let target = null;
    for (let i = 0; i < 60; i++) {
      try {
        const r = await fetch(`http://127.0.0.1:${CDP_PORT}/json/list`);
        const list = await r.json();
        target = list.find((t) => t.type === "page");
        if (target) break;
      } catch {}
      await new Promise((r) => setTimeout(r, 1000));
    }
    if (!target) throw new Error("no CDP page target from Tauri shell");
    console.log("TARGET:", target.url);
    const ws = new WebSocket(target.webSocketDebuggerUrl);
    await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
    let nextId = 1;
    const pending = new Map();
    const send = (method, params = {}) => new Promise((resolve) => {
      const id = nextId++; pending.set(id, resolve);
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
    await new Promise((r) => setTimeout(r, 5000));
    console.log("BOOT:", JSON.stringify(await evalJs("document.body.innerText.slice(0,200)")));
    const seed = JSON.stringify(seedProject(1920, 1080));
    await evalJs(`localStorage.setItem("acs_project_v1", ${JSON.stringify(seed)})`);
    await send("Page.reload");
    for (let i = 0; i < 30; i++) {
      await new Promise((r) => setTimeout(r, 1000));
      const t = await evalJs("document.body.innerText.includes('Buffering') ? 'buffering' : 'ready'");
      if (t === "ready") { console.log("PREVIEW READY after", i + 1, "s"); break; }
    }
    console.log("SEEDED:", JSON.stringify(await evalJs("document.body.innerText.slice(0,400)")));
    const canvases = await evalJs(`Array.from(document.querySelectorAll("canvas")).map(c=>{const r=c.getBoundingClientRect(); return {w:c.width,h:c.height,x:r.x,y:r.y,ww:r.width,wh:r.height}}).filter(c=>c.ww>200)`);
    console.log("CANVASES:", JSON.stringify(canvases));
    const shot = await send("Page.captureScreenshot", { format: "png" });
    writeFileSync(join(here, "out", "tauri_full_1080p.png"), Buffer.from(shot.result.data, "base64"));
    console.log("CAPTURED tauri_full_1080p.png");
    const getRect = () => evalJs(`(() => { const cs = Array.from(document.querySelectorAll("canvas")).map(c=>{const r=c.getBoundingClientRect(); return {x:r.x,y:r.y,width:r.width,height:r.height,bw:c.width,bh:c.height}}).filter(c=>c.width>300); if(!cs.length) return null; cs.sort((a,b)=>(b.width*b.height)-(a.width*a.height)); return cs[0]; })()`);
    let rect = await getRect();
    console.log("MONITOR_RECT:", JSON.stringify(rect));
    if (rect) {
      const scaleF = rect.bw / rect.width;
      const clipShot = await send("Page.captureScreenshot", { format: "png", clip: { x: rect.x, y: rect.y, width: rect.width, height: rect.height, scale: scaleF } });
      writeFileSync(join(here, "out", "tauri_monitor_1080p.png"), Buffer.from(clipShot.result.data, "base64"));
      console.log("CAPTURED tauri_monitor_1080p.png scale", scaleF);
    }
    // 4K viewport pass.
    await send("Emulation.setDeviceMetricsOverride", { width: 3840, height: 2160, deviceScaleFactor: 1, mobile: false });
    await new Promise((r) => setTimeout(r, 5000));
    rect = await getRect();
    console.log("MONITOR_RECT_4K:", JSON.stringify(rect));
    if (rect) {
      const scaleF = rect.bw / rect.width;
      const clipShot = await send("Page.captureScreenshot", { format: "png", clip: { x: rect.x, y: rect.y, width: rect.width, height: rect.height, scale: scaleF } });
      writeFileSync(join(here, "out", "tauri_monitor_4k.png"), Buffer.from(clipShot.result.data, "base64"));
      console.log("CAPTURED tauri_monitor_4k.png scale", scaleF);
    }
    ws.close();
  } finally {
    kill();
    try { devServer.close(); } catch {}
  }
}

main().catch((e) => { console.error("TAURI CAPTURE FAILED:", e); process.exit(1); });
