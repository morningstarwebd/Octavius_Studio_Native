/**
 * render/export/mp4-muxer.ts — FFmpeg.wasm MP4 muxing
 *
 * Combines encoded frame output + WAV audio into MP4 via FFmpeg.wasm.
 * Accepts frames from any FrameEncoder implementation.
 *
 * IMPORTANT: We create a self-contained blob worker instead of using FFmpeg's
 * default load(). The default worker is bundled by webpack, which intercepts
 * `import(blobUrl)` inside the worker and throws "Cannot find module".
 * The blob worker is NOT webpack-bundled, so native `import()` works.
 */

import { FFmpeg } from "@ffmpeg/ffmpeg";

let ffmpegInstance: FFmpeg | null = null;
let ffmpegLoadPromise: Promise<FFmpeg> | null = null;

// ─── Self-contained FFmpeg worker ────────────────────────────────────────────
// Inlined from @ffmpeg/ffmpeg/dist/esm/{worker,const,errors}.js
// The only change: `import(_coreURL)` → `import(/* webpackIgnore: true */ _coreURL)`
// This prevents webpack from intercepting the dynamic import of the core module.

function buildFFmpegWorkerSource(): string {
  return `
// ── Inlined from @ffmpeg/ffmpeg/dist/esm/const.js ──
var FFMessageType = {
  LOAD: "LOAD", EXEC: "EXEC", FFPROBE: "FFPROBE",
  WRITE_FILE: "WRITE_FILE", READ_FILE: "READ_FILE",
  DELETE_FILE: "DELETE_FILE", RENAME: "RENAME",
  CREATE_DIR: "CREATE_DIR", LIST_DIR: "LIST_DIR",
  DELETE_DIR: "DELETE_DIR", MOUNT: "MOUNT", UNMOUNT: "UNMOUNT",
  ERROR: "ERROR", DOWNLOAD: "DOWNLOAD", PROGRESS: "PROGRESS", LOG: "LOG"
};
var CORE_URL = "https://unpkg.com/@ffmpeg/core@0.12.9/dist/umd/ffmpeg-core.js";

// ── Inlined from @ffmpeg/ffmpeg/dist/esm/errors.js ──
var ERROR_UNKNOWN_MESSAGE_TYPE = new Error("unknown message type");
var ERROR_NOT_LOADED = new Error("ffmpeg is not loaded, call \\"await ffmpeg.load()\\" first");
var ERROR_TERMINATED = new Error("called FFmpeg.terminate()");
var ERROR_IMPORT_FAILURE = new Error("failed to import ffmpeg-core.js");

// ── Worker message handler (from @ffmpeg/ffmpeg/dist/esm/worker.js) ──
var ffmpeg;

var load = async function(opts) {
  var _coreURL = opts.coreURL;
  var _wasmURL = opts.wasmURL;
  var _workerURL = opts.workerURL;
  var first = !ffmpeg;
  try {
    if (!_coreURL) _coreURL = CORE_URL;
    importScripts(_coreURL);
  } catch (e) {
    if (!_coreURL || _coreURL === CORE_URL)
      _coreURL = CORE_URL.replace("/umd/", "/esm/");
    // KEY FIX: webpackIgnore prevents webpack from intercepting this import
    self.createFFmpegCore = (await import(/* webpackIgnore: true */ _coreURL)).default;
    if (!self.createFFmpegCore) {
      throw ERROR_IMPORT_FAILURE;
    }
  }
  var resolvedCoreURL = _coreURL;
  var resolvedWasmURL = _wasmURL
    ? _wasmURL
    : _coreURL.replace(/\\.js$/g, ".wasm");
  var resolvedWorkerURL = _workerURL
    ? _workerURL
    : _coreURL.replace(/\\.js$/g, ".worker.js");
  ffmpeg = await self.createFFmpegCore({
    mainScriptUrlOrBlob: resolvedCoreURL + "#" + btoa(JSON.stringify({ wasmURL: resolvedWasmURL, workerURL: resolvedWorkerURL }))
  });
  ffmpeg.setLogger(function(data) {
    self.postMessage({ type: FFMessageType.LOG, data: data });
  });
  ffmpeg.setProgress(function(data) {
    self.postMessage({ type: FFMessageType.PROGRESS, data: data });
  });
  return first;
};

var exec = function(opts) {
  ffmpeg.setTimeout(opts.timeout != null ? opts.timeout : -1);
  ffmpeg.exec.apply(ffmpeg, opts.args);
  var ret = ffmpeg.ret;
  ffmpeg.reset();
  return ret;
};

var ffprobe = function(opts) {
  ffmpeg.setTimeout(opts.timeout != null ? opts.timeout : -1);
  ffmpeg.ffprobe.apply(ffmpeg, opts.args);
  var ret = ffmpeg.ret;
  ffmpeg.reset();
  return ret;
};

var writeFile = function(opts) {
  ffmpeg.FS.writeFile(opts.path, opts.data);
  return true;
};

var readFile = function(opts) {
  return ffmpeg.FS.readFile(opts.path, { encoding: opts.encoding });
};

var deleteFile = function(opts) {
  ffmpeg.FS.unlink(opts.path);
  return true;
};

var rename = function(opts) {
  ffmpeg.FS.rename(opts.oldPath, opts.newPath);
  return true;
};

var createDir = function(opts) {
  ffmpeg.FS.mkdir(opts.path);
  return true;
};

var listDir = function(opts) {
  var names = ffmpeg.FS.readdir(opts.path);
  var nodes = [];
  for (var i = 0; i < names.length; i++) {
    var name = names[i];
    var stat = ffmpeg.FS.stat(opts.path + "/" + name);
    var isDir = ffmpeg.FS.isDir(stat.mode);
    nodes.push({ name: name, isDir: isDir });
  }
  return nodes;
};

var deleteDir = function(opts) {
  ffmpeg.FS.rmdir(opts.path);
  return true;
};

var mount = function(opts) {
  var fsType = opts.fsType;
  var fs = ffmpeg.FS.filesystems[fsType];
  if (!fs) return false;
  ffmpeg.FS.mount(fs, opts.options, opts.mountPoint);
  return true;
};

var unmount = function(opts) {
  ffmpeg.FS.unmount(opts.mountPoint);
  return true;
};

self.onmessage = async function(event) {
  var id = event.data.id;
  var type = event.data.type;
  var data = event.data.data;
  var trans = [];
  try {
    if (type !== FFMessageType.LOAD && !ffmpeg) throw ERROR_NOT_LOADED;
    switch (type) {
      case FFMessageType.LOAD: data = await load(data); break;
      case FFMessageType.EXEC: data = exec(data); break;
      case FFMessageType.FFPROBE: data = ffprobe(data); break;
      case FFMessageType.WRITE_FILE: data = writeFile(data); break;
      case FFMessageType.READ_FILE: data = readFile(data); break;
      case FFMessageType.DELETE_FILE: data = deleteFile(data); break;
      case FFMessageType.RENAME: data = rename(data); break;
      case FFMessageType.CREATE_DIR: data = createDir(data); break;
      case FFMessageType.LIST_DIR: data = listDir(data); break;
      case FFMessageType.DELETE_DIR: data = deleteDir(data); break;
      case FFMessageType.MOUNT: data = mount(data); break;
      case FFMessageType.UNMOUNT: data = unmount(data); break;
      default: throw ERROR_UNKNOWN_MESSAGE_TYPE;
    }
  } catch (e) {
    self.postMessage({ id: id, type: FFMessageType.ERROR, data: String(e) });
    return;
  }
  if (data instanceof Uint8Array) {
    trans.push(data.buffer);
  }
  self.postMessage({ id: id, type: type, data: data }, trans);
};
`;
}

let cachedWorkerBlobUrl: string | null = null;

function getWorkerBlobUrl(): string {
  if (cachedWorkerBlobUrl) return cachedWorkerBlobUrl;
  const source = buildFFmpegWorkerSource();
  const blob = new Blob([source], { type: "application/javascript" });
  cachedWorkerBlobUrl = URL.createObjectURL(blob);
  return cachedWorkerBlobUrl;
}

async function ensureFFmpeg(): Promise<FFmpeg> {
  if (ffmpegInstance?.loaded) return ffmpegInstance;
  if (ffmpegLoadPromise) return ffmpegLoadPromise;

  ffmpegLoadPromise = (async () => {
    const ffmpeg = new FFmpeg();

    // Fetch core and wasm files as blob URLs (for the worker to load)
    const [coreResp, wasmResp] = await Promise.all([
      fetch("/ffmpeg/ffmpeg-core.js"),
      fetch("/ffmpeg/ffmpeg-core.wasm"),
    ]);

    if (!coreResp.ok) throw new Error(`Failed to fetch ffmpeg-core.js: ${coreResp.status}`);
    if (!wasmResp.ok) throw new Error(`Failed to fetch ffmpeg-core.wasm: ${wasmResp.status}`);

    const coreBlob = await coreResp.blob();
    const wasmBlob = await wasmResp.blob();
    const coreURL = URL.createObjectURL(coreBlob);
    const wasmURL = URL.createObjectURL(wasmBlob);

    // Use the self-contained blob worker to avoid webpack bundling
    const classWorkerURL = getWorkerBlobUrl();

    await ffmpeg.load({ classWorkerURL, coreURL, wasmURL });
    ffmpegInstance = ffmpeg;
    return ffmpeg;
  })();

  return ffmpegLoadPromise;
}

/** Safely remove all files and dirs from the FFmpeg virtual FS. */
async function safeCleanup(ffmpeg: FFmpeg): Promise<void> {
  try {
    const files = await ffmpeg.listDir("/");
    for (const f of files) {
      if (f.name === "." || f.name === "..") continue;
      try {
        if (f.isDir) {
          // List and delete contents first
          const inner = await ffmpeg.listDir(`/${f.name}`);
          for (const g of inner) {
            if (g.name === "." || g.name === "..") continue;
            try { await ffmpeg.deleteFile(`/${f.name}/${g.name}`); } catch { /* already gone */ }
          }
          try { await ffmpeg.deleteDir(`/${f.name}`); } catch { /* ok */ }
        } else {
          await ffmpeg.deleteFile(f.name);
        }
      } catch { /* file already deleted or not found — ignore */ }
    }
  } catch { /* listDir itself failed — ignore */ }
}

export async function muxToMp4(opts: {
  frames: Blob[];
  audio?: Blob | null;
  fps: number;
  width: number;
  height: number;
  onProgress?: (progress: number) => void;
}): Promise<Blob> {
  const ffmpeg = await ensureFFmpeg();

  // Pre-flight cleanup: clear any stale files from a previous failed export
  await safeCleanup(ffmpeg);

  console.log(`[Muxer] Starting mux: ${opts.frames.length} frames, ${opts.fps}fps, ${opts.width}x${opts.height}`);

  // Write frames to virtual filesystem (0% → 30%)
  for (let i = 0; i < opts.frames.length; i++) {
    const data = new Uint8Array(await opts.frames[i].arrayBuffer());
    const framePath = `frame${String(i).padStart(6, "0")}.png`;
    try {
      await ffmpeg.writeFile(framePath, data);
    } catch (writeErr) {
      console.error(`[Muxer] Failed to write ${framePath} (${(data.byteLength / 1024).toFixed(0)}KB):`, writeErr);
      throw new Error(`Failed to write frame ${i + 1} to FFmpeg FS. The video may be too large for available memory. Try a shorter video or lower resolution.`);
    }
    opts.onProgress?.((i / opts.frames.length) * 0.3);
    if (i % 50 === 0) {
      console.log(`[Muxer] Wrote frame ${i + 1}/${opts.frames.length} to FS`);
    }
  }
  console.log(`[Muxer] All frames written to FS`);

  // Write audio if present
  if (opts.audio) {
    const audioData = new Uint8Array(await opts.audio.arrayBuffer());
    await ffmpeg.writeFile("audio.wav", audioData);
    console.log(`[Muxer] Audio written to FS`);
  }

  // Build command
  const args = ["-framerate", String(opts.fps), "-i", "frame%06d.png"];

  if (opts.audio) {
    args.push("-i", "audio.wav");
  }

  args.push(
    "-c:v", "libx264",
    "-preset", "ultrafast",
    "-crf", "23",
    "-pix_fmt", "yuv420p",
  );

  if (opts.audio) {
    args.push("-c:a", "aac", "-b:a", "128k", "-shortest");
  }

  args.push("-y", "output.mp4");

  console.log(`[Muxer] FFmpeg args: ${args.join(" ")}`);

  // Listen for FFmpeg's internal progress events during exec
  // Maps FFmpeg progress (0→1) to our progress range (35%→95%)
  const PROGRESS_START = 0.35;
  const PROGRESS_END = 0.95;
  const progressRange = PROGRESS_END - PROGRESS_START;

  // Periodic elapsed-time updater — keeps the UI timer ticking during long exec
  // even if FFmpeg progress events are sparse or unavailable
  let lastProgressValue = PROGRESS_START;

  const progressHandler = ({ progress }: { progress: number; time: number }) => {
    const mapped = PROGRESS_START + Math.min(1, Math.max(0, progress)) * progressRange;
    lastProgressValue = mapped;
    opts.onProgress?.(mapped);
  };

  // Safely attach progress listener (on may not be available in all versions)
  const hasOn = typeof (ffmpeg as any).on === "function";
  if (hasOn) {
    (ffmpeg as any).on("progress", progressHandler);
  }

  // Set a timeout for exec (10 minutes)
  const EXEC_TIMEOUT_MS = 10 * 60 * 1000;
  const execStart = Date.now();

  const elapsedInterval = setInterval(() => {
    // Just re-fire the last known progress so the UI updates elapsed time
    opts.onProgress?.(lastProgressValue);
  }, 1000);

  opts.onProgress?.(PROGRESS_START);
  console.log(`[Muxer] Starting ffmpeg.exec()...`);

  try {
    // Race exec against timeout
    const execPromise = ffmpeg.exec(args);
    const timeoutPromise = new Promise<never>((_, reject) => {
      setTimeout(() => {
        reject(new Error(`FFmpeg exec timed out after ${EXEC_TIMEOUT_MS / 1000}s`));
      }, EXEC_TIMEOUT_MS);
    });

    await Promise.race([execPromise, timeoutPromise]);
  } catch (err) {
    console.error(`[Muxer] ffmpeg.exec() failed:`, err);
    throw err;
  } finally {
    clearInterval(elapsedInterval);
    if (hasOn && typeof (ffmpeg as any).off === "function") {
      (ffmpeg as any).off("progress", progressHandler);
    }
  }

  const execElapsed = ((Date.now() - execStart) / 1000).toFixed(1);
  console.log(`[Muxer] ffmpeg.exec() completed in ${execElapsed}s`);
  opts.onProgress?.(PROGRESS_END);

  let blob: Blob;
  try {
    const output = await ffmpeg.readFile("output.mp4");
    const data = output as unknown as Uint8Array;

    // Verify MP4 output
    if (!data || data.byteLength === 0) {
      throw new Error("FFmpeg produced an empty output file. The export may have failed silently.");
    }

    // Check for valid MP4 header (ftyp box at offset 4-7 should be "ftyp")
    if (data.byteLength >= 8) {
      const ftyp = String.fromCharCode(data[4], data[5], data[6], data[7]);
      if (ftyp !== "ftyp") {
        throw new Error(`MP4 header check failed: expected "ftyp" but found "${ftyp}". The output file is corrupted.`);
      }
    }

    // Minimum MP4 size check (at least 1KB for any valid MP4)
    if (data.byteLength < 1024) {
      throw new Error(`FFmpeg output is suspiciously small (${data.byteLength} bytes). The export likely failed.`);
    }

    blob = new Blob([new Uint8Array(data)], { type: "video/mp4" });
    console.log(`[Muxer] Output MP4: ${(blob.size / 1024 / 1024).toFixed(2)} MB`);
  } catch (readErr) {
    console.error(`[Muxer] Failed to read output.mp4:`, readErr);
    throw new Error(`FFmpeg encoding completed but output file could not be read (${readErr}). The video may be too large for available memory.`);
  }

  // Always clean up FS — even if read failed above
  await safeCleanup(ffmpeg);

  opts.onProgress?.(1);
  return blob;
}
