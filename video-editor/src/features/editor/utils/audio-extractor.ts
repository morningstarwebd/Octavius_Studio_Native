/**
 * FFmpeg-based Audio Extractor
 *
 * Extracts audio from video files using @ffmpeg/ffmpeg (already installed).
 * Returns a blob URL pointing to a WAV file containing the full audio track.
 */

import { FFmpeg } from "@ffmpeg/ffmpeg";
import { toBlobURL, fetchFile } from "@ffmpeg/util";

let ffmpegInstance: FFmpeg | null = null;
let ffmpegLoadPromise: Promise<void> | null = null;

// Load WASM from local public/ffmpeg/ directory (copied from @ffmpeg/core during setup)
const BASE_URL = "/ffmpeg";

async function ensureFFmpegLoaded(): Promise<FFmpeg> {
  if (ffmpegInstance && ffmpegInstance.loaded) return ffmpegInstance;

  if (!ffmpegInstance) {
    ffmpegInstance = new FFmpeg();
    ffmpegInstance.on("log", ({ message }) => {
      // Only log errors, suppress noisy decode warnings
      if (message.includes("Error") || message.includes("error")) {
        console.warn("[audio-extractor]", message);
      }
    });
  }

  if (!ffmpegLoadPromise) {
    ffmpegLoadPromise = (async () => {
      try {
        const coreURL = await toBlobURL(`${BASE_URL}/ffmpeg-core.js`, "text/javascript");
        const wasmURL = await toBlobURL(`${BASE_URL}/ffmpeg-core.wasm`, "application/wasm");

        await ffmpegInstance!.load({ coreURL, wasmURL });
      } catch (err) {
        // Reset so next call retries
        ffmpegInstance = null;
        ffmpegLoadPromise = null;
        throw new Error(`Failed to load FFmpeg: ${err}`);
      }
    })();
  }

  await ffmpegLoadPromise;
  return ffmpegInstance!;
}

/**
 * Extract the full audio track from a video file.
 *
 * @param videoUrl  Blob URL or object URL of the source video
 * @returns         Blob URL of the extracted WAV audio
 */
export async function extractAudioFromVideo(videoUrl: string): Promise<string> {
  const ffmpeg = await ensureFFmpegLoaded();

  // Write the video file into FFmpeg's virtual filesystem
  const videoData = await fetchFile(videoUrl);
  await ffmpeg.writeFile("input", videoData);

  // Extract audio to WAV (PCM 16-bit, original sample rate, original channels)
  await ffmpeg.exec([
    "-i", "input",
    "-vn",              // no video
    "-acodec", "pcm_s16le",  // uncompressed WAV
    "-y",               // overwrite output
    "output.wav",
  ]);

  // Read the output file
  const outputData = await ffmpeg.readFile("output.wav");
  if (!(outputData instanceof Uint8Array) || outputData.length < 44) {
    throw new Error("FFmpeg produced no audio output — video may have no audio track");
  }

  // Clean up virtual filesystem
  await ffmpeg.deleteFile("input");
  await ffmpeg.deleteFile("output.wav");

  // Create a blob URL (copy into a plain ArrayBuffer-backed view so the
  // BlobPart type accepts it regardless of the source buffer branding)
  const blob = new Blob([new Uint8Array(outputData)], { type: "audio/wav" });
  return URL.createObjectURL(blob);
}
