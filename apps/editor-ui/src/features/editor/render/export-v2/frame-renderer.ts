/**
 * export-v2/frame-renderer.ts
 *
 * Abstraction over the rendering backend.
 * The export system depends on "something that renders frames",
 * not on Remotion specifically.
 *
 * If one day you move to headless WebGL, native renderer, WebGPU,
 * or Electron renderer — you only replace RemotionPlayerRenderer.
 * Everything else remains untouched.
 */

import type { RenderTarget } from "./render-target";
import type { CaptureStrategy } from "./capture-strategy";

export interface FrameRenderer {
  /** Seek to a specific frame. Resolves when the frame is ready. */
  seek(frame: number): Promise<void>;

  /** Capture the current frame into the target. */
  capture(target: RenderTarget): void;

  /** Release all resources (DOM nodes, React roots, etc.) */
  dispose(): void;
}

/**
 * Remotion-based frame renderer.
 * Mounts a hidden Remotion Player and captures frames from its DOM output.
 */
export class RemotionPlayerRenderer implements FrameRenderer {
  private playerRef: any; // PlayerRef from @remotion/player
  private host: HTMLDivElement;
  private root: any; // Root from react-dom/client
  private captureStrategy: CaptureStrategy;
  private width: number;
  private height: number;
  private waitUntilReady: () => Promise<void>;

  constructor(options: {
    playerRef: any;
    host: HTMLDivElement;
    root: any;
    captureStrategy: CaptureStrategy;
    width: number;
    height: number;
    waitUntilReady: () => Promise<void>;
  }) {
    this.playerRef = options.playerRef;
    this.host = options.host;
    this.root = options.root;
    this.captureStrategy = options.captureStrategy;
    this.width = options.width;
    this.height = options.height;
    this.waitUntilReady = options.waitUntilReady;
  }

  async seek(frame: number): Promise<void> {
    this.playerRef.seekTo(frame);
    await this.waitUntilReady();
  }

  capture(target: RenderTarget): void {
    this.captureStrategy.capture(this.host, target, this.width, this.height);
  }

  dispose(): void {
    try {
      this.root?.unmount();
    } catch {
      // Ignore unmount errors
    }
    if (this.host.parentNode) {
      this.host.parentNode.removeChild(this.host);
    }
  }
}
