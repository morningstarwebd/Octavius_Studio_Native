/**
 * render/render.worker.ts
 *
 * Web Worker for background segment baking.
 *
 * Runs OffscreenCanvas + MediaRecorder to bake segments without
 * blocking the main thread.  Communicates via structured messages:
 *
 *   Main -> Worker:
 *     { type: "bake-segment", job: BakeSegmentJob }
 *     { type: "cancel", jobId: string }
 *     { type: "ping" }
 *
 *   Worker -> Main:
 *     { type: "progress", jobId: string, progress: number }
 *     { type: "done", jobId: string, blob: Blob, result: BakeResult }
 *     { type: "error", jobId: string, error: string }
 *     { type: "pong" }
 *
 * The worker receives serialized project state and a time range,
 * fetches video sources, decodes frames via WebCodecs VideoDecoder,
 * composites them onto an OffscreenCanvas, records to WebM via
 * MediaRecorder, and returns the blob as a transferable.
 *
 * NO DOM APIs are used — everything runs in a Worker-safe context.
 */

// ---- Types ----

interface BakeSegmentJob {
  id: string;
  startMs: number;
  endMs: number;
  width: number;
  height: number;
  fps: number;
  clips: Array<{
    id: string;
    src: string;
    type: string;
    display: { from: number; to: number };
    trim?: { from: number; to: number };
  }>;
  transitions: Array<{
    id: string;
    outgoingClipId: string;
    durationMs: number;
    alignment: "center" | "start" | "end";
  }>;
  stateSnapshot: unknown;
  tier: string;
}

interface BakeResult {
  compositionHash: string;
  clipIds: string[];
  transitionIds: string[];
  mimeType: string;
}

// ---- Minimal MP4 demuxer (no external dependencies) ----

interface MP4Sample {
  /** Byte offset within the file (relative to mdat start + 8). */
  offset: number;
  /** Size in bytes. */
  size: number;
  /** Decode timestamp in timescale units. */
  dts: number;
  /** Composition timestamp (may differ from dts for B-frames). */
  cts: number;
  /** Whether this is a keyframe (sync sample). */
  isSync: boolean;
}

interface MP4Track {
  timescale: number;
  width: number;
  height: number;
  /** Codec string like "avc1.64001E" or "hev1.1.6.L93.B0" */
  codec: string;
  samples: MP4Sample[];
}

interface ParsedMP4 {
  tracks: MP4Track[];
  /** Raw mdat payload (the actual encoded frame data). */
  mdatPayload: Uint8Array;
}

/**
 * Parse a top-level MP4 box header: [size(4)][type(4)].
 * Returns { size, type, dataStart } where dataStart points past the header.
 */
function readBox(data: Uint8Array, offset: number): { size: number; type: string; dataOffset: number } | null {
  if (offset + 8 > data.length) return null;
  let size = data[offset] << 24 | data[offset + 1] << 16 | data[offset + 2] << 8 | data[offset + 3];
  const type = String.fromCharCode(data[offset + 4], data[offset + 5], data[offset + 6], data[offset + 7]);
  let dataOffset = offset + 8;
  if (size === 1) {
    // 64-bit size
    if (offset + 16 > data.length) return null;
    size = data[offset + 8] << 24 | data[offset + 9] << 16 | data[offset + 10] << 8 | data[offset + 11];
    dataOffset = offset + 16;
  } else if (size === 0) {
    size = data.length - offset;
  }
  return { size, type, dataOffset };
}

/** Read a big-endian uint16/32 from a Uint8Array. */
function u16(d: Uint8Array, o: number): number { return d[o] << 8 | d[o + 1]; }
function u32(d: Uint8Array, o: number): number { return d[o] << 24 | d[o + 1] << 16 | d[o + 2] << 8 | d[o + 3]; }
function s32(d: Uint8Array, o: number): number { const v = u32(d, o); return v > 0x7FFFFFFF ? v - 0x100000000 : v; }

/** Find a child box by type within a parent box's data region. */
function findBox(data: Uint8Array, parentStart: number, parentSize: number, childType: string): { offset: number; size: number } | null {
  let pos = parentStart;
  const end = parentStart + parentSize;
  while (pos < end) {
    const box = readBox(data, pos);
    if (!box || box.size <= 0) break;
    if (box.type === childType) {
      return { offset: box.dataOffset, size: box.size - (box.dataOffset - pos) };
    }
    pos += box.size;
  }
  return null;
}

/** Parse an MP4 file buffer into tracks + raw mdat payload. */
function parseMP4(buffer: ArrayBuffer): ParsedMP4 {
  const data = new Uint8Array(buffer);
  const tracks: MP4Track[] = [];
  let mdatPayload = new Uint8Array(0);

  // Find moov and mdat at top level
  let moovOffset = -1;
  let moovSize = 0;
  let mdatOffset = -1;
  let mdatSize = 0;

  let pos = 0;
  while (pos < data.length) {
    const box = readBox(data, pos);
    if (!box || box.size <= 0) break;
    if (box.type === "moov") { moovOffset = box.dataOffset; moovSize = box.size - (box.dataOffset - pos); }
    if (box.type === "mdat") { mdatOffset = box.dataOffset; mdatSize = box.size - (box.dataOffset - pos); }
    pos += box.size;
  }

  if (moovOffset < 0) throw new Error("No moov box found in MP4");
  if (mdatOffset < 0) throw new Error("No mdat box found in MP4");

  mdatPayload = data.slice(mdatOffset, mdatOffset + mdatSize);

  // Parse moov > trak(s)
  const moovEnd = moovOffset + moovSize;
  let trakPos = moovOffset;
  while (trakPos < moovEnd) {
    const trakBox = readBox(data, trakPos);
    if (!trakBox || trakBox.size <= 0) break;
    if (trakBox.type === "trak") {
      const track = parseTrak(data, trakBox.dataOffset, trakBox.size - (trakBox.dataOffset - trakPos));
      if (track) tracks.push(track);
    }
    trakPos += trakBox.size;
  }

  return { tracks, mdatPayload };
}

function parseTrak(data: Uint8Array, trakStart: number, trakSize: number): MP4Track | null {
  // trak > mdia > minf > stbl
  const mdia = findBox(data, trakStart, trakSize, "mdia");
  if (!mdia) return null;
  const minf = findBox(data, mdia.offset, mdia.size, "minf");
  if (!minf) return null;
  const stbl = findBox(data, minf.offset, minf.size, "stbl");
  if (!stbl) return null;

  // Parse stsd for codec info
  const stsd = findBox(data, stbl.offset, stbl.size, "stsd");
  if (!stsd) return null;
  const stsdEntryCount = u32(data, stsd.offset + 4);
  if (stsdEntryCount === 0) return null;
  // First sample entry starts at stsd.offset + 8
  const entryOffset = stsd.offset + 8;
  const entryBox = readBox(data, entryOffset);
  if (!entryBox) return null;

  const entryType = entryBox.type; // e.g. "avc1", "hev1", "mp4a"
  const entryData = entryBox.dataOffset;
  let codec = "";
  let width = 0;
  let height = 0;

  if (entryType === "avc1" || entryType === "avc3") {
    width = u16(data, entryData + 4);
    height = u16(data, entryData + 6);
    // Build codec string from avcc box
    const avcc = findBox(data, entryData, entryBox.size - (entryData - entryOffset), "avcc");
    if (avcc) {
      const profile = data[avcc.offset + 1];
      const compat = data[avcc.offset + 2];
      const level = data[avcc.offset + 3];
      codec = `avc1.${hex(profile)}${hex(compat)}${hex(level)}`;
    } else {
      codec = "avc1.42001E";
    }
  } else if (entryType === "hev1" || entryType === "hvc1") {
    width = u16(data, entryData + 4);
    height = u16(data, entryData + 6);
    codec = "hev1.1.6.L93.B0"; // fallback
  } else {
    // Unsupported codec — skip this track
    return null;
  }

  // Parse stts (time-to-sample)
  const stts = findBox(data, stbl.offset, stbl.size, "stts");
  if (!stts) return null;
  const sttsEntryCount = u32(data, stts.offset + 4);
  const timeToSamples: Array<{ count: number; delta: number }> = [];
  for (let i = 0; i < sttsEntryCount; i++) {
    const eOff = stts.offset + 8 + i * 8;
    timeToSamples.push({ count: u32(data, eOff), delta: u32(data, eOff + 4) });
  }

  // Parse stsz (sample sizes)
  const stsz = findBox(data, stbl.offset, stbl.size, "stsz");
  if (!stsz) return null;
  const defaultSize = u32(data, stsz.offset + 4);
  const sampleCount = u32(data, stsz.offset + 8);
  const sampleSizes: number[] = [];
  if (defaultSize === 0) {
    for (let i = 0; i < sampleCount; i++) {
      sampleSizes.push(u32(data, stsz.offset + 12 + i * 4));
    }
  } else {
    for (let i = 0; i < sampleCount; i++) {
      sampleSizes.push(defaultSize);
    }
  }

  // Parse stsc (sample-to-chunk)
  const stsc = findBox(data, stbl.offset, stbl.size, "stsc");
  if (!stsc) return null;
  const stscEntryCount = u32(data, stsc.offset + 4);
  const sampleToChunk: Array<{ firstChunk: number; samplesPerChunk: number; sampleDescIndex: number }> = [];
  for (let i = 0; i < stscEntryCount; i++) {
    const eOff = stsc.offset + 8 + i * 12;
    sampleToChunk.push({
      firstChunk: u32(data, eOff),
      samplesPerChunk: u32(data, eOff + 4),
      sampleDescIndex: u32(data, eOff + 8),
    });
  }

  // Parse stco (chunk offsets) or co64 (64-bit chunk offsets)
  let chunkOffsets: number[] = [];
  const stco = findBox(data, stbl.offset, stbl.size, "stco");
  const co64 = findBox(data, stbl.offset, stbl.size, "co64");
  if (stco) {
    const coCount = u32(data, stco.offset + 4);
    for (let i = 0; i < coCount; i++) {
      chunkOffsets.push(u32(data, stco.offset + 8 + i * 4));
    }
  } else if (co64) {
    const coCount = u32(data, co64.offset + 4);
    for (let i = 0; i < coCount; i++) {
      const o = co64.offset + 8 + i * 8;
      chunkOffsets.push(u32(data, o) * 0x100000000 + u32(data, o + 4));
    }
  }

  // Parse stss (sync sample table) if present — marks keyframes
  const stss = findBox(data, stbl.offset, stbl.size, "stss");
  const syncSamples = new Set<number>();
  if (stss) {
    const syncCount = u32(data, stss.offset + 4);
    for (let i = 0; i < syncCount; i++) {
      syncSamples.add(u32(data, stss.offset + 8 + i * 4));
    }
  }

  // Parse tkhd for track-level width/height (more reliable)
  const tkhd = findBox(data, trakStart, trakSize, "tkhd");
  if (tkhd) {
    const version = data[tkhd.offset];
    const wOff = version === 0 ? tkhd.offset + 12 : tkhd.offset + 20;
    width = Math.round(s32(data, wOff) / 0x10000);
    height = Math.round(s32(data, wOff + 4) / 0x10000);
  }

  // Build the sample table
  const timescale = (() => {
    const mdhd = findBox(data, mdia.offset, mdia.size, "mdhd");
    if (!mdhd) return 30;
    const v = data[mdhd.offset];
    return v === 0 ? u32(data, mdhd.offset + 4) : u32(data, mdhd.offset + 8);
  })();

  const samples: MP4Sample[] = [];
  let sampleIndex = 0;
  let dts = 0;

  for (const tts of timeToSamples) {
    for (let i = 0; i < tts.count; i++) {
      if (sampleIndex >= sampleCount) break;
      samples.push({
        offset: 0, // computed below
        size: sampleSizes[sampleIndex] || 0,
        dts,
        cts: dts, // simplified: assume no B-frames unless stss says otherwise
        isSync: syncSamples.size === 0 ? true : syncSamples.has(sampleIndex + 1),
      });
      dts += tts.delta;
      sampleIndex++;
    }
  }

  // Compute byte offsets for each sample
  // We need to map sample index -> chunk -> byte offset
  // Build chunk-to-sample mapping from stsc
  const chunkSampleMap: Array<{ startSample: number; samplesPerChunk: number }> = [];
  for (let c = 0; c < chunkOffsets.length; c++) {
    let samplesPerChunk = 1;
    // Find the stsc entry for this chunk
    for (let s = sampleToChunk.length - 1; s >= 0; s--) {
      if (c + 1 >= sampleToChunk[s].firstChunk) {
        samplesPerChunk = sampleToChunk[s].samplesPerChunk;
        break;
      }
    }
    chunkSampleMap.push({ startSample: c === 0 ? 0 : chunkSampleMap[c - 1].startSample + chunkSampleMap[c - 1].samplesPerChunk, samplesPerChunk });
  }

  // Assign byte offsets
  let currentSample = 0;
  for (let c = 0; c < chunkOffsets.length; c++) {
    let byteOffset = chunkOffsets[c];
    const spc = chunkSampleMap[c].samplesPerChunk;
    for (let s = 0; s < spc && currentSample < samples.length; s++) {
      samples[currentSample].offset = byteOffset;
      byteOffset += samples[currentSample].size;
      currentSample++;
    }
  }

  return { timescale, width, height, codec, samples };
}

function hex(b: number): string { return b.toString(16).padStart(2, "0"); }

// ---- WebCodecs VideoDecoder wrapper ----

interface DecodedFrame {
  timestamp: number; // in seconds
  frame: VideoFrame;
}

/**
 * Decode a range of frames from a parsed MP4 track using WebCodecs VideoDecoder.
 * Returns decoded frames as VideoFrame objects.
 */
async function decodeFrames(
  track: MP4Track,
  mdatPayload: Uint8Array,
  startMs: number,
  endMs: number,
  onProgress?: (decoded: number, total: number) => void,
): Promise<DecodedFrame[]> {
  const frames: DecodedFrame[] = [];
  const startDts = Math.floor((startMs / 1000) * track.timescale);
  const endDts = Math.floor((endMs / 1000) * track.timescale);

  // Find sample range
  const startIdx = track.samples.findIndex(s => s.dts >= startDts) || 0;
  let endIdx = track.samples.length;
  for (let i = startIdx; i < track.samples.length; i++) {
    if (track.samples[i].dts > endDts) { endIdx = i; break; }
  }

  const totalSamples = endIdx - startIdx;
  if (totalSamples <= 0) return frames;

  return new Promise((resolve, reject) => {
    const outputQueue: DecodedFrame[] = [];
    let decoded = 0;
    let feeding = true;
    let feedIndex = startIdx;
    let resolveTimeout: ReturnType<typeof setTimeout> | null = null;

    const decoder = new VideoDecoder({
      output: (frame: VideoFrame) => {
        const sample = track.samples[Math.min(decoded + startIdx, track.samples.length - 1)];
        outputQueue.push({ timestamp: sample ? sample.dts / track.timescale : 0, frame });
        decoded++;
        onProgress?.(decoded, totalSamples);
        if (!feeding && decoded >= totalSamples) {
          resolve(outputQueue);
        }
      },
      error: (e) => {
        if (resolveTimeout) clearTimeout(resolveTimeout);
        reject(e);
      },
    });

    decoder.configure({
      codec: track.codec,
      codedWidth: track.width,
      codedHeight: track.height,
    });

    // Feed encoded chunks asynchronously
    async function feedNext() {
      if (feedIndex >= endIdx) {
        feeding = false;
        decoder.flush().catch(() => {});
        // Safety timeout: resolve even if flush doesn't fire output
        resolveTimeout = setTimeout(() => resolve(outputQueue), 5000);
        return;
      }

      const sample = track.samples[feedIndex];
      const data = mdatPayload.slice(sample.offset, sample.offset + sample.size);
      const type = sample.isSync ? "key" : "delta";

      try {
        const chunk = new EncodedVideoChunk({
          type: type as "key" | "delta",
          timestamp: (sample.dts / track.timescale) * 1_000_000, // microseconds
          data,
        });
        decoder.decode(chunk);
      } catch (e) {
        // Skip bad samples
      }

      feedIndex++;
      // Yield to event loop periodically
      if ((feedIndex - startIdx) % 10 === 0) {
        await new Promise<void>(r => setTimeout(r, 0));
      }
      if (feeding) feedNext();
    }

    feedNext();

    // Overall timeout
    setTimeout(() => {
      if (frames.length === 0 && outputQueue.length === 0) {
        decoder.close();
        reject(new Error("WebCodecs decode timed out"));
      }
    }, 30000);
  });
}

// ---- Frame fetch cache ----

const frameCache = new Map<string, { track: MP4Track; mdatPayload: Uint8Array }>();

async function fetchAndParseVideo(src: string): Promise<{ track: MP4Track; mdatPayload: Uint8Array }> {
  const cached = frameCache.get(src);
  if (cached) return cached;

  const resp = await fetch(src);
  if (!resp.ok) throw new Error(`Failed to fetch ${src}: ${resp.status}`);
  const buffer = await resp.arrayBuffer();
  const mp4 = parseMP4(buffer);
  if (mp4.tracks.length === 0) throw new Error(`No video tracks found in ${src}`);
  const track = mp4.tracks[0]; // Use first video track
  const result = { track, mdatPayload: mp4.mdatPayload };
  frameCache.set(src, result);
  return result;
}

// ---- Frame compositing ----

let abortController: AbortController | null = null;

function pickMime(): string {
  const candidates = [
    "video/webm;codecs=vp9",
    "video/webm;codecs=vp8",
    "video/webm",
  ];
  for (const m of candidates) {
    if (typeof MediaRecorder !== "undefined" && MediaRecorder.isTypeSupported(m)) return m;
  }
  return "video/webm";
}

function waitUntil(targetMs: number): Promise<void> {
  return new Promise((resolve) => {
    const delay = targetMs - performance.now();
    if (delay <= 0) { resolve(); return; }
    setTimeout(resolve, delay);
  });
}

function yieldToMain(): Promise<void> {
  return new Promise<void>((resolve) => {
    if (typeof globalThis.requestIdleCallback === "function") {
      globalThis.requestIdleCallback(() => resolve());
    } else {
      setTimeout(resolve, 0);
    }
  });
}

// ---- Simple hash (FNV-1a) for segment identity ----

function fnv1a32(input: string): string {
  let h = 0x811c9dc5;
  for (let i = 0; i < input.length; i++) {
    h ^= input.charCodeAt(i);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h.toString(16).padStart(8, "0");
}

function computeCompositionHash(job: BakeSegmentJob): string {
  const parts = [
    job.startMs,
    job.endMs,
    job.width,
    job.height,
    job.fps,
    job.clips.map(c => c.id).sort().join(","),
    job.transitions.map(t => t.id).sort().join(","),
  ];
  return fnv1a32(JSON.stringify(parts));
}

// ---- Bake ----

async function bakeSegment(job: BakeSegmentJob): Promise<BakeResult> {
  const { startMs, endMs, width, height, fps, clips } = job;
  abortController = new AbortController();

  const canvas = new OffscreenCanvas(width, height);
  const ctx = canvas.getContext("2d", { alpha: false });
  if (!ctx) throw new Error("OffscreenCanvas 2D context not available");

  const mime = pickMime();
  const totalFrames = Math.max(1, Math.round(((endMs - startMs) / 1000) * fps));
  const stepMs = 1000 / fps;

  // Try to create a MediaRecorder stream from OffscreenCanvas.
  let stream: MediaStream | null = null;
  try {
    stream = (canvas as any).captureStream(0) as MediaStream;
  } catch {
    // captureStream not available — we'll use toBlob fallback
  }

  if (stream) {
    // ---- MediaRecorder path (produces WebM) ----
    const videoTrack = stream.getVideoTracks()[0] as
      | (MediaStreamTrack & { requestFrame?: () => void })
      | undefined;

    const recorder = new MediaRecorder(stream, {
      mimeType: mime,
      videoBitsPerSecond: 5_000_000,
    });
    const chunks: Blob[] = [];
    recorder.ondataavailable = (e) => {
      if (e.data && e.data.size > 0) chunks.push(e.data);
    };

    const stopped = new Promise<Blob>((resolve) => {
      recorder.onstop = () => resolve(new Blob(chunks, { type: mime }));
    });

    recorder.start(50);
    const bakeStart = performance.now();

    // Pre-fetch and parse all clip sources in parallel
    const clipData = await Promise.all(
      clips.filter(c => c.type === "video").map(async (clip) => {
        try {
          const data = await fetchAndParseVideo(clip.src);
          return { clip, ...data };
        } catch (e) {
          console.warn(`[render.worker] Failed to fetch/parse ${clip.src}:`, e);
          return null;
        }
      }),
    );

    for (let f = 0; f < totalFrames; f++) {
      if (abortController.signal.aborted) break;

      const tMs = startMs + f * stepMs;
      ctx.fillStyle = "#000";
      ctx.fillRect(0, 0, width, height);

      for (const cd of clipData) {
        if (!cd) continue;
        const { clip, track, mdatPayload } = cd;
        if (tMs < clip.display.from || tMs >= clip.display.to) continue;

        const trimFrom = clip.trim?.from ?? 0;
        const localMs = tMs - clip.display.from;
        const srcMs = trimFrom + localMs;
        const srcDts = Math.floor((srcMs / 1000) * track.timescale);

        // Find the nearest sync sample at or before the requested time
        let sampleIdx = -1;
        for (let i = 0; i < track.samples.length; i++) {
          if (track.samples[i].dts > srcDts) break;
          if (track.samples[i].isSync) sampleIdx = i;
        }
        if (sampleIdx < 0) continue;

        // Decode a small window of frames around the target
        const windowStartMs = srcMs - 100; // 100ms before
        const windowEndMs = srcMs + stepMs + 100; // 100ms after
        let decodedFrames: DecodedFrame[] = [];
        try {
          decodedFrames = await decodeFrames(
            track,
            mdatPayload,
            Math.max(0, windowStartMs),
            windowEndMs,
          );
        } catch (e) {
          // Skip frame on decode error
          continue;
        }

        // Find the frame closest to our target timestamp
        const targetSec = srcMs / 1000;
        let bestFrame: VideoFrame | null = null;
        let bestDrift = Infinity;
        for (const df of decodedFrames) {
          const drift = Math.abs(df.timestamp - targetSec);
          if (drift < bestDrift) {
            bestDrift = drift;
            bestFrame = df.frame;
          }
        }

        if (bestFrame) {
          try {
            ctx.drawImage(bestFrame as any, 0, 0, width, height);
          } catch {}
          bestFrame.close();
        }

        // Close all frames to free memory
        for (const df of decodedFrames) {
          try { df.frame.close(); } catch {}
        }
      }

      if (videoTrack?.requestFrame) videoTrack.requestFrame();

      const frameStart = bakeStart + f * stepMs;
      if (performance.now() < frameStart) {
        await waitUntil(frameStart);
      }

      if ((f & 3) === 3) await yieldToMain();

      if (f % 10 === 0) {
        self.postMessage({
          type: "progress",
          jobId: job.id,
          progress: (f + 1) / totalFrames,
        });
      }
    }

    recorder.stop();
    const blob = await stopped;
    const compositionHash = computeCompositionHash(job);

    self.postMessage(
      {
        type: "done",
        jobId: job.id,
        result: {
          compositionHash,
          clipIds: clips.map((c) => c.id),
          transitionIds: job.transitions.map((t) => t.id),
          mimeType: mime,
        },
      },
      { transfer: [blob as any] },
    );
    return {
      compositionHash,
      clipIds: clips.map((c) => c.id),
      transitionIds: job.transitions.map((t) => t.id),
      mimeType: mime,
    };
  }

  // ---- Fallback: toBlob per frame, then concatenate ----
  const bakeStart = performance.now();
  const frameBlobs: Blob[] = [];

  // Pre-fetch and parse all clip sources in parallel
  const clipData = await Promise.all(
    clips.filter(c => c.type === "video").map(async (clip) => {
      try {
        const data = await fetchAndParseVideo(clip.src);
        return { clip, ...data };
      } catch (e) {
        console.warn(`[render.worker] Failed to fetch/parse ${clip.src}:`, e);
        return null;
      }
    }),
  );

  for (let f = 0; f < totalFrames; f++) {
    if (abortController.signal.aborted) break;

    const tMs = startMs + f * stepMs;
    ctx.fillStyle = "#000";
    ctx.fillRect(0, 0, width, height);

    for (const cd of clipData) {
      if (!cd) continue;
      const { clip, track, mdatPayload } = cd;
      if (tMs < clip.display.from || tMs >= clip.display.to) continue;

      const trimFrom = clip.trim?.from ?? 0;
      const localMs = tMs - clip.display.from;
      const srcMs = trimFrom + localMs;

      const windowStartMs = srcMs - 100;
      const windowEndMs = srcMs + stepMs + 100;
      let decodedFrames: DecodedFrame[] = [];
      try {
        decodedFrames = await decodeFrames(track, mdatPayload, Math.max(0, windowStartMs), windowEndMs);
      } catch { continue; }

      const targetSec = srcMs / 1000;
      let bestFrame: VideoFrame | null = null;
      let bestDrift = Infinity;
      for (const df of decodedFrames) {
        const drift = Math.abs(df.timestamp - targetSec);
        if (drift < bestDrift) { bestDrift = drift; bestFrame = df.frame; }
      }

      if (bestFrame) {
        try { ctx.drawImage(bestFrame as any, 0, 0, width, height); } catch {}
        bestFrame.close();
      }
      for (const df of decodedFrames) { try { df.frame.close(); } catch {} }
    }

    const frameBlob = await canvas.convertToBlob({ type: "image/png" });
    frameBlobs.push(frameBlob);

    const frameStart = bakeStart + f * stepMs;
    if (performance.now() < frameStart) {
      await waitUntil(frameStart);
    }

    if ((f & 3) === 3) await yieldToMain();

    if (f % 10 === 0) {
      self.postMessage({
        type: "progress",
        jobId: job.id,
        progress: (f + 1) / totalFrames,
      });
    }
  }

  const blob = new Blob(frameBlobs, { type: "image/png" });
  const compositionHash = computeCompositionHash(job);

  self.postMessage({
    type: "done",
    jobId: job.id,
    result: {
      compositionHash,
      clipIds: clips.map((c) => c.id),
      transitionIds: job.transitions.map((t) => t.id),
      mimeType: "image/png",
    },
  });

  return {
    compositionHash,
    clipIds: clips.map((c) => c.id),
    transitionIds: job.transitions.map((t) => t.id),
    mimeType: "image/png",
  };
}

// ---- Message handler ----

self.onmessage = async (e: MessageEvent) => {
  const { type, job, jobId } = e.data;

  switch (type) {
    case "bake-segment": {
      try {
        await bakeSegment(job);
      } catch (err) {
        self.postMessage({
          type: "error",
          jobId: job.id,
          error: err instanceof Error ? err.message : String(err),
        });
      }
      break;
    }

    case "cancel": {
      if (abortController) {
        abortController.abort();
        abortController = null;
      }
      break;
    }

    case "ping": {
      self.postMessage({ type: "pong" });
      break;
    }

    default:
      break;
  }
};
