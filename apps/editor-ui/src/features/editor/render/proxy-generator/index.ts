// Split module entry point (mechanical restructure — public API unchanged).
/**
 * render/proxy-generator.ts
 *
 * Client-side proxy media generator using WebCodecs.
 *
 * Transcodes original video files to lower-resolution proxy MP4s
 * for faster preview playback.  Uses:
 *   - VideoDecoder (HW-accelerated decode) for source frames
 *   - VideoEncoder (HW-accelerated encode) for proxy output
 *   - MP4Box.js for MP4 muxing
 *   - OPFS for proxy storage
 *
 * Fallback: If WebCodecs unavailable, proxy generation is skipped
 * and the original file is used directly (with quality tier downscale).
 *
 * Proxy files are stored in OPFS at:
 *   /proxies/{assetId}-{width}x{height}.mp4
 *
 * Keyframe interval is 1s for efficient seeking in the player.
 */

// ---- Types ----
export { isWebCodecsSupported } from "./part_01";
export type {
	ProxyOptions,
	ProxyGenerationResult,
	ProxyStatus,
} from "./part_01";
export {
	ProxyGenerator,
	getProxyGenerator,
	destroyProxyGenerator,
} from "./part_02";
