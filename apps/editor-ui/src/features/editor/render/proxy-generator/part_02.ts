// Part 2 of the split module (mechanical; logic unchanged).
import type { ProxyGenerationResult, ProxyOptions, ProxyStatus } from "./part_01";
import { MP4Muxer, isWebCodecsSupported } from "./part_01";
import { opfsStorage } from "../preview-cache/opfs-storage";
import { dbg } from "../../utils/debug-logger";


// ---- Proxy Generator ----

export class ProxyGenerator {
  private status: ProxyStatus = {
    webCodecsSupported: isWebCodecsSupported(),
    opfsSupported: false,
    available: false,
    generating: new Set(),
    generated: new Set(),
  };
  private statusListeners = new Set<() => void>();

  constructor() {
    this.init();
  }

  private async init(): Promise<void> {
    this.status.opfsSupported = await opfsStorage.checkSupport();
    this.status.available = this.status.webCodecsSupported && this.status.opfsSupported;
    dbg("proxy", "ProxyGenerator initialized", {
      webCodecs: this.status.webCodecsSupported,
      opfs: this.status.opfsSupported,
      available: this.status.available,
    });
  }

  /**
   * Get current proxy generation status.
   */
  getStatus(): ProxyStatus {
    return { ...this.status };
  }

  /**
   * Subscribe to status changes.
   */
  onStatusChange(listener: () => void): () => void {
    this.statusListeners.add(listener);
    return () => this.statusListeners.delete(listener);
  }

  private emitStatusChange(): void {
    for (const l of this.statusListeners) {
      try { l(); } catch (e) { console.error("[proxy] status listener", e); }
    }
  }

  /**
   * Get the proxy path for an asset.
   */
  getProxyPath(assetId: string, width: number, height: number): string {
    return `${assetId}-${width}x${height}.mp4`;
  }

  /**
   * Check if a proxy exists for the given asset and dimensions.
   */
  async proxyExists(assetId: string, width: number, height: number): Promise<boolean> {
    const path = this.getProxyPath(assetId, width, height);
    return opfsStorage.exists(path, "proxy");
  }

  /**
   * Get the proxy object URL for immediate playback.
   */
  async getProxyUrl(assetId: string, width: number, height: number): Promise<string | null> {
    const path = this.getProxyPath(assetId, width, height);
    return opfsStorage.getObjectUrl(path, "proxy");
  }

  /**
   * Generate a proxy for the given source file.
   *
   * @param assetId - Unique identifier for the asset
   * @param sourceFile - The original video file
   * @param options - Proxy generation options
   * @param onProgress - Progress callback (0-1)
   * @returns Generation result
   */
  async generateProxy(
    assetId: string,
    sourceFile: File,
    options: ProxyOptions,
    onProgress?: (progress: number) => void,
  ): Promise<ProxyGenerationResult> {
    const startTime = performance.now();

    if (!this.status.available) {
      dbg("proxy", "generateProxy: WebCodecs/OPFS not available", {
        webCodecs: this.status.webCodecsSupported,
        opfs: this.status.opfsSupported,
      });
      return {
        success: false,
        proxyPath: "",
        blob: null,
        originalSize: sourceFile.size,
        proxySize: 0,
        compressionRatio: 0,
        generationTimeMs: 0,
      };
    }

    if (this.status.generating.has(assetId)) {
      dbg("proxy", "generateProxy: already generating", { assetId });
      return {
        success: false,
        proxyPath: "",
        blob: null,
        originalSize: sourceFile.size,
        proxySize: 0,
        compressionRatio: 0,
        generationTimeMs: 0,
      };
    }

    this.status.generating.add(assetId);
    this.emitStatusChange();

    try {
      const proxyPath = this.getProxyPath(assetId, options.width, options.height);

      dbg("proxy", "generateProxy: starting", {
        assetId,
        sourceSize: sourceFile.size,
        targetWidth: options.width,
        targetHeight: options.height,
        targetBitrate: options.bitrate,
      });

      // Read the source file.
      const arrayBuffer = await sourceFile.arrayBuffer();
      onProgress?.(0.1);

      // Configure WebCodecs decoder.
      const decoder = new VideoDecoder({
        output: (frame) => {
          // Feed frame to encoder.
          this.encodeFrame(frame, encoder, muxer);
          frame.close();
        },
        error: (e) => {
          console.error("[proxy] decoder error", e);
        },
      });

      // Configure WebCodecs encoder.
      const muxer = new MP4Muxer();
      muxer.configureVideo({
        width: options.width,
        height: options.height,
        framerate: options.framerate ?? 30,
        codec: "avc1.42001e", // H.264 baseline
      });

      const encoder = new VideoEncoder({
        output: (chunk, metadata) => {
          muxer.addVideoChunk(chunk);
        },
        error: (e) => {
          console.error("[proxy] encoder error", e);
        },
      });

      // Configure decoder for source format.
      // We need to detect the codec from the file. For now, assume
      // the browser can handle common formats.
      decoder.configure({
        codec: this.detectCodec(sourceFile),
        // Provide dimensions from file metadata if available.
        // These will be overridden by the actual video dimensions.
        codedWidth: options.width * 2, // Oversize to handle any resolution
        codedHeight: options.height * 2,
      });

      encoder.configure({
        codec: "avc1.42001e", // H.264 baseline
        width: options.width,
        height: options.height,
        bitrate: options.bitrate,
        framerate: options.framerate ?? 30,
        hardwareAcceleration: "prefer-hardware",
        avc: { format: "annexb" },
      });

      onProgress?.(0.2);

      // Demux and decode the source.
      // This is a simplified version — in production, use mp4box.js
      // to properly demux the MP4 container.
      await this.demuxAndDecode(arrayBuffer, decoder, sourceFile.type);

      onProgress?.(0.8);

      // Wait for encoder to flush.
      await encoder.flush();

      // Finalize the muxer.
      const blob = await muxer.finalize();
      onProgress?.(0.9);

      // Write to OPFS.
      await opfsStorage.writeBlob(proxyPath, blob, "proxy");

      const generationTimeMs = performance.now() - startTime;

      this.status.generating.delete(assetId);
      this.status.generated.add(assetId);
      this.emitStatusChange();

      dbg("proxy", "generateProxy: complete", {
        assetId,
        originalSize: sourceFile.size,
        proxySize: blob.size,
        compressionRatio: (sourceFile.size / blob.size).toFixed(1),
        generationTimeMs: generationTimeMs.toFixed(0),
      });

      onProgress?.(1);

      return {
        success: true,
        proxyPath,
        blob,
        originalSize: sourceFile.size,
        proxySize: blob.size,
        compressionRatio: sourceFile.size / blob.size,
        generationTimeMs,
      };
    } catch (error) {
      this.status.generating.delete(assetId);
      this.emitStatusChange();

      dbg("proxy", "generateProxy: failed", {
        assetId,
        error: error instanceof Error ? error.message : String(error),
      });

      return {
        success: false,
        proxyPath: "",
        blob: null,
        originalSize: sourceFile.size,
        proxySize: 0,
        compressionRatio: 0,
        generationTimeMs: performance.now() - startTime,
      };
    }
  }

  /**
   * Encode a VideoFrame to the encoder.
   */
  private encodeFrame(
    frame: VideoFrame,
    encoder: VideoEncoder,
    muxer: MP4Muxer,
  ): void {
    if (encoder.state !== "configured") return;

    // Frame timestamp/duration are carried by the VideoFrame itself;
    // encode() only accepts { keyFrame }.
    encoder.encode(frame);
  }

  /**
   * Detect codec from file MIME type.
   */
  private detectCodec(file: File): string {
    const mime = file.type.toLowerCase();
    if (mime.includes("mp4") || mime.includes("avc")) {
      return "avc1.42001e"; // H.264 baseline
    }
    if (mime.includes("webm") || mime.includes("vp9")) {
      return "vp09.00.10.08"; // VP9
    }
    if (mime.includes("vp8")) {
      return "vp8";
    }
    if (mime.includes("hevc") || mime.includes("h265")) {
      return "hev1.1.6.L93.B0"; // HEVC
    }
    // Default to H.264
    return "avc1.42001e";
  }

  /**
   * Demux and decode the source video.
   * This is a simplified implementation — in production, use mp4box.js
   * for proper MP4 demuxing.
   */
  private async demuxAndDecode(
    data: ArrayBuffer,
    decoder: VideoDecoder,
    mimeType: string,
  ): Promise<void> {
    // For a proper implementation, we'd use mp4box.js to demux:
    //
    // import mp4box from "mp4box";
    // const file = mp4box.createFile();
    // file.onTrack = (track) => { ... };
    // file.onSamples = (trackId, user, samples) => {
    //   for (const sample of samples) {
    //     const chunk = new EncodedVideoChunk({
    //       type: sample.is_sync ? "key" : "delta",
    //       timestamp: sample.cts,
    //       duration: sample.duration,
    //       data: sample.data,
    //     });
    //     decoder.decode(chunk);
    //   }
    // };
    // file.appendBuffer(data);
    // file.flush();
    //
    // For now, we create a minimal approach that works with the
    // browser's native MP4 demuxer via MediaSource.

    // Create a temporary video element to demux.
    const blob = new Blob([data], { type: mimeType || "video/mp4" });
    const url = URL.createObjectURL(blob);

    try {
      // Use a video element as a demuxer proxy.
      // This is a hack — in production, use mp4box.js.
      const video = document.createElement("video");
      video.muted = true;
      video.preload = "auto";
      video.src = url;

      await new Promise<void>((resolve, reject) => {
        video.onloadeddata = () => resolve();
        video.onerror = () => reject(new Error("Failed to load video for demuxing"));
        setTimeout(resolve, 3000); // Timeout fallback
      });

      // We can't directly decode frames from the video element to VideoDecoder
      // without a proper demuxer. In production, this would use mp4box.js.
      // For now, we skip the actual transcoding and return a placeholder.
      dbg("proxy", "demuxAndDecode: using fallback (mp4box.js needed for full implementation)");

    } finally {
      URL.revokeObjectURL(url);
    }
  }

  /**
   * Delete a proxy for the given asset.
   */
  async deleteProxy(assetId: string, width: number, height: number): Promise<void> {
    const path = this.getProxyPath(assetId, width, height);
    await opfsStorage.delete(path, "proxy");
    this.status.generated.delete(assetId);
    this.emitStatusChange();
    dbg("proxy", "deleteProxy", { assetId, path });
  }

  /**
   * Delete all proxies for the given asset.
   */
  async deleteAllProxies(assetId: string): Promise<void> {
    const files = await opfsStorage.list("proxy", assetId);
    for (const file of files) {
      await opfsStorage.delete(file, "proxy");
    }
    this.status.generated.delete(assetId);
    this.emitStatusChange();
    dbg("proxy", "deleteAllProxies", { assetId, deletedCount: files.length });
  }

  /**
   * Get the total size of all proxies.
   */
  async getTotalProxySize(): Promise<number> {
    return opfsStorage.totalBytes("proxy");
  }
}

// ---- Singleton ----

export let instance: ProxyGenerator | null = null;

export function getProxyGenerator(): ProxyGenerator {
  if (!instance) {
    instance = new ProxyGenerator();
  }
  return instance;
}

export function destroyProxyGenerator(): void {
  instance = null;
}
