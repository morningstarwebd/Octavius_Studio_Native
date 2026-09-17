/**
 * media/mediainfo-runtime.ts
 *
 * Local replacement for the `mediainfo.js` npm package.
 * Loads the MediaInfoLib WASM binary directly via fetch() from /public/mediainfo/,
 * avoiding the `import.meta.url` resolution that Turbopack/webpack cannot handle.
 *
 * This is adapted from mediainfo.js v0.3.7 (MIT license).
 * Original: https://github.com/nicolo-ribaudo/mediainfo.js
 */

const WASM_PATH = "/mediainfo/MediaInfoModule.wasm";

interface MediainfoModule extends Record<string, unknown> {
  _mi_new: (formatPtr: number, coverData: number, full: number) => number;
  _mi_delete: (ptr: number) => void;
  _mi_open_buffer_init: (ptr: number, size: number, offset: number) => void;
  _mi_open_buffer_continue: (ptr: number, data: number, size: number) => void;
  _mi_open_buffer_continue_goto_get: (ptr: number) => void;
  _mi_open_buffer_finalize: (ptr: number) => void;
  _mi_inform: (ptr: number) => number;
  _mi_close: (ptr: number) => void;
  _malloc: (size: number) => number;
  _free: (ptr: number) => void;
  UTF8ToString: (ptr: number) => string;
  stringToUTF8: (str: string, ptr: number, maxBytes: number) => void;
  lengthBytesUTF8: (str: string) => number;
  HEAPU8: Uint8Array;
  calledRun: boolean;
}

// Emscripten WASM export name → canonical name mapping
// (from mediainfo.js v0.3.7 dist/esm/MediaInfoModule.js)
const EXPORT_MAP: Record<string, string> = {
  o: "_mi_new",
  p: "_mi_delete",
  q: "_mi_open_buffer_init",
  r: "_mi_open_buffer_continue",
  s: "_mi_open_buffer_continue_goto_get",
  t: "_mi_open_buffer_finalize",
  u: "_mi_inform",
  v: "_mi_close",
  w: "_malloc",
  x: "_free",
};

function createModuleFromWasmInstance(instance: WebAssembly.Instance): MediainfoModule {
  const wasmExports = instance.exports as Record<string, unknown>;
  const memory = wasmExports.m as WebAssembly.Memory;
  const HEAPU8 = new Uint8Array(memory.buffer);

  const UTF8Decoder = new TextDecoder();

  const findStringEnd = (heap: Uint8Array, idx: number, maxBytes: number) => {
    const maxIdx = idx + maxBytes;
    while (heap[idx] && !(idx >= maxIdx)) ++idx;
    return idx;
  };

  const UTF8ToString = (ptr: number, maxBytesRead?: number) => {
    if (!ptr) return "";
    const end = findStringEnd(HEAPU8, ptr, maxBytesRead ?? Infinity);
    return UTF8Decoder.decode(HEAPU8.subarray(ptr, end));
  };

  const lengthBytesUTF8 = (str: string) => {
    let len = 0;
    for (let i = 0; i < str.length; ++i) {
      const c = str.charCodeAt(i);
      if (c <= 127) len++;
      else if (c <= 2047) len += 2;
      else if (c >= 55296 && c <= 57343) { len += 4; ++i; }
      else len += 3;
    }
    return len;
  };

  const stringToUTF8Array = (str: string, heap: Uint8Array, outIdx: number, maxBytes: number) => {
    if (!(maxBytes > 0)) return 0;
    const startIdx = outIdx;
    const endIdx = outIdx + maxBytes - 1;
    for (let i = 0; i < str.length; ++i) {
      const u = str.codePointAt(i)!;
      if (u <= 127) {
        if (outIdx >= endIdx) break;
        heap[outIdx++] = u;
      } else if (u <= 2047) {
        if (outIdx + 1 >= endIdx) break;
        heap[outIdx++] = 192 | (u >> 6);
        heap[outIdx++] = 128 | (u & 63);
      } else if (u <= 65535) {
        if (outIdx + 2 >= endIdx) break;
        heap[outIdx++] = 224 | (u >> 12);
        heap[outIdx++] = 128 | ((u >> 6) & 63);
        heap[outIdx++] = 128 | (u & 63);
      } else {
        if (outIdx + 3 >= endIdx) break;
        heap[outIdx++] = 240 | (u >> 18);
        heap[outIdx++] = 128 | ((u >> 12) & 63);
        heap[outIdx++] = 128 | ((u >> 6) & 63);
        heap[outIdx++] = 128 | (u & 63);
        i++;
      }
    }
    heap[outIdx] = 0;
    return outIdx - startIdx;
  };

  const stringToUTF8 = (str: string, outPtr: number, maxBytes: number) =>
    stringToUTF8Array(str, HEAPU8, outPtr, maxBytes);

  // Map WASM exports to named functions. The _mi_* functions are attached
  // from the WASM instance's dynamic exports below (EXPORT_MAP) — the module
  // is not complete until that loop finishes, hence the boundary cast.
  const mod = {
    calledRun: true,
    UTF8ToString,
    stringToUTF8,
    lengthBytesUTF8,
    HEAPU8,
  } as unknown as MediainfoModule;

  for (const [wasmName, canonicalName] of Object.entries(EXPORT_MAP)) {
    mod[canonicalName] = wasmExports[wasmName];
  }

  // Memory is needed for HEAPU8 updates when memory grows
  Object.defineProperty(mod, "_memory", { value: memory, writable: false });

  return mod;
}

let cachedMod: MediainfoModule | null = null;

async function getModule(): Promise<MediainfoModule> {
  if (cachedMod) return cachedMod;

  const response = await fetch(WASM_PATH);
  if (!response.ok) {
    throw new Error(`Failed to fetch WASM from ${WASM_PATH}: ${response.status} ${response.statusText}`);
  }
  const bytes = await response.arrayBuffer();
  const { instance } = await WebAssembly.instantiate(bytes);

  cachedMod = createModuleFromWasmInstance(instance);
  return cachedMod;
}

// --- MediaInfo wrapper (adapted from mediainfo.js MediaInfo.ts) ---

interface MediaInfoOptions {
  format?: string;
  coverData?: boolean;
  full?: boolean;
  chunkSize?: number;
}

type ReadChunkFn = (size: number, offset: number) => Promise<Uint8Array> | Uint8Array;

export interface MediaInfoResult {
  [key: string]: unknown;
}

export interface MediaInfoInstance {
  analyzeData(
    size: number | (() => Promise<number> | number),
    readChunk: ReadChunkFn,
  ): Promise<MediaInfoResult>;
  close(): void;
}

const FLOAT_FIELDS = new Set([
  "OverallBitRate/String",
  "VideoBitRate/String",
  "AudioBitRate/String",
  "FrameRate/String",
  "Duration/String",
]);

const INT_FIELDS = new Set([
  "OverallBitRate",
  "VideoBitRate",
  "AudioBitRate",
  "FrameRate",
  "Duration",
  "StreamSize",
  "BitRate",
]);

function parseInformResult(jsonStr: string): MediaInfoResult {
  try {
    const raw = JSON.parse(jsonStr);
    const result: MediaInfoResult = {};

    // Flatten media track data
    if (raw.media && raw.media.track) {
      for (const track of raw.media.track) {
        const trackType = track["@type"] || "General";
        const trackResult: Record<string, unknown> = {};
        for (const [key, value] of Object.entries(track)) {
          if (key === "@type") continue;
          trackResult[key] = value;
        }
        result[trackType] = trackResult;
      }
    }

    return result;
  } catch {
    return { raw: jsonStr };
  }
}

async function instantiateModule(
  mod: MediainfoModule,
  options: MediaInfoOptions,
): Promise<MediaInfoInstance> {
  const format = options.format === "object" ? "JSON" : (options.format ?? "JSON");
  const coverData = options.coverData ? 1 : 0;
  const full = options.full ? 1 : 0;

  // Allocate format string in WASM memory
  const formatBytes = mod.lengthBytesUTF8(format) + 1;
  const formatPtr = mod._malloc(formatBytes);
  mod.stringToUTF8(format, formatPtr, formatBytes);
  const ptr = mod._mi_new(formatPtr, coverData, full);
  mod._free(formatPtr);

  let isAnalyzing = false;

  return {
    async analyzeData(
      sizeInput: number | (() => Promise<number> | number),
      readChunk: ReadChunkFn,
    ): Promise<MediaInfoResult> {
      if (isAnalyzing) {
        throw new Error("Cannot start a new analysis while another is in progress");
      }
      isAnalyzing = true;

      try {
        const totalSize = typeof sizeInput === "function" ? await sizeInput() : sizeInput;
        const chunkSize = options.chunkSize ?? 256 * 1024;

        mod._mi_open_buffer_init(ptr, totalSize, 0);

        let offset = 0;
        while (offset < totalSize) {
          const remaining = totalSize - offset;
          const currentChunkSize = Math.min(chunkSize, remaining);
          const chunk = await readChunk(currentChunkSize, offset);

          if (!chunk || chunk.length === 0) break;

          const dataPtr = mod._malloc(chunk.length);
          // Refresh HEAPU8 reference (memory may have grown)
          mod.HEAPU8.set(chunk, dataPtr);
          mod._mi_open_buffer_continue(ptr, dataPtr, chunk.length);
          mod._free(dataPtr);

          offset += chunk.length;
        }

        mod._mi_open_buffer_finalize(ptr);
        const resultPtr = mod._mi_inform(ptr);
        const jsonStr = mod.UTF8ToString(resultPtr);
        return parseInformResult(jsonStr);
      } finally {
        isAnalyzing = false;
      }
    },

    close() {
      mod._mi_delete(ptr);
    },
  };
}

/**
 * Factory function matching mediainfo.js API.
 * Creates a MediaInfo instance ready to analyze media buffers.
 */
export default async function mediaInfoFactory(
  options: MediaInfoOptions = {},
): Promise<MediaInfoInstance> {
  const mod = await getModule();
  return instantiateModule(mod, options);
}
