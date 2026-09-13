/**
 * export-v2/render-session.ts
 *
 * Persistent render session that mounts the Remotion Composition once
 * and seeks frame-by-frame for the duration of the export.
 *
 * Lifecycle:
 *   createRenderSession()  — mount, load fonts, initialize
 *   renderFrame(index)     — seek + wait + capture (called per frame)
 *   dispose()              — unmount, cleanup
 *
 * This is the core of Export V2. The session owns:
 *   - The hidden Remotion Player (via FrameRenderer)
 *   - The RenderTargetPool (3 reusable targets)
 *   - The readiness signal (whenRendered)
 */

import { createRoot, type Root } from "react-dom/client";
import { Player as RemotionPlayer, type PlayerRef } from "@remotion/player";

import Composition from "../../player/composition";
import { EngineProvider } from "../../engine/engine-provider";
import { PanelVisibilityProvider } from "../../panel-visibility-context";
import { MaskDrawingProvider } from "../../panels/mask-drawing-context";
import { HSLEyedropperProvider } from "../../panels/hsl-eyedropper-context";
import {
  BakePlayheadProvider,
} from "../preview-cache/bake-playhead-context";
import type { ExportSnapshot } from "../export/types";

import { RenderTargetPool } from "./render-target-pool";
import { RenderTarget } from "./render-target";
import { createReadinessSignal } from "./when-rendered";
import { DomCaptureStrategy } from "./capture-strategy";
import type { CaptureStrategy } from "./capture-strategy";

// ─── Helpers ──────────────────────────────────────────────────────────────

function createOffscreenHost(width: number, height: number): HTMLDivElement {
  const host = document.createElement("div");
  host.setAttribute("data-export-session", "true");
  host.style.position = "fixed";
  host.style.left = "-10000px";
  host.style.top = "0";
  host.style.width = `${width}px`;
  host.style.height = `${height}px`;
  host.style.pointerEvents = "none";
  host.style.zIndex = "-1";
  document.body.appendChild(host);
  return host;
}

async function loadFontsForExport(
  fonts: { name: string; postScriptName: string; url?: string }[],
): Promise<void> {
  const fontPromises = fonts
    .filter((f) => f.url)
    .map(async (f) => {
      try {
        const response = await fetch(f.url!);
        if (!response.ok) return;
        const buffer = await response.arrayBuffer();
        const fontFace = new FontFace(f.postScriptName, buffer);
        await fontFace.load();
        document.fonts.add(fontFace);
      } catch {
        // Font load failure is non-fatal
      }
    });

  await Promise.allSettled(fontPromises);
}

// ─── RenderSession ────────────────────────────────────────────────────────

export interface RenderSession {
  pool: RenderTargetPool;
  renderFrame(frameIndex: number, target: RenderTarget): Promise<void>;
  dispose(): void;
}

export async function createRenderSession(
  snapshot: ExportSnapshot,
  options?: {
    captureStrategy?: CaptureStrategy;
  },
): Promise<RenderSession> {
  const { width, height, fps, totalFrames } = snapshot;
  const captureStrategy = options?.captureStrategy ?? new DomCaptureStrategy();

  // 1. Create hidden host DOM node
  const host = createOffscreenHost(width, height);

  // 2. Create React root and mount isolated Composition tree
  const root: Root = createRoot(host);
  let playerRef: PlayerRef | null = null;

  await new Promise<void>((resolve) => {
    root.render(
      <EngineProvider>
        <PanelVisibilityProvider>
          <MaskDrawingProvider>
            <HSLEyedropperProvider>
              <BakePlayheadProvider initialMs={0}>
                <RemotionPlayer
                  ref={(ref) => {
                    if (ref) {
                      playerRef = ref;
                      resolve();
                    }
                  }}
                  component={Composition as any}
                  durationInFrames={Math.max(1, totalFrames)}
                  compositionWidth={width}
                  compositionHeight={height}
                  fps={fps}
                  autoPlay={false}
                  acknowledgeRemotionLicense
                  style={{ width, height }}
                />
              </BakePlayheadProvider>
            </HSLEyedropperProvider>
          </MaskDrawingProvider>
        </PanelVisibilityProvider>
      </EngineProvider>,
    );
  });

  if (!playerRef) {
    root.unmount();
    if (host.parentNode) host.parentNode.removeChild(host);
    throw new Error("Failed to initialize Remotion Player");
  }

  // 3. Load fonts
  await loadFontsForExport(snapshot.fonts);

  // 4. Create readiness signal
  const waitUntilReady = createReadinessSignal(playerRef);

  // 5. Create target pool
  const pool = new RenderTargetPool(3, width, height);

  // 6. Wait for initial render
  await waitUntilReady();

  return {
    pool,

    async renderFrame(frameIndex: number, target: RenderTarget): Promise<void> {
      // Clamp to valid range
      const clamped = Math.max(0, Math.min(frameIndex, totalFrames - 1));

      // Seek Remotion Player
      playerRef!.seekTo(clamped);

      // Wait for render completion (encapsulated policy)
      await waitUntilReady();

      // Capture via strategy
      captureStrategy.capture(host, target, width, height);
    },

    dispose() {
      pool.dispose();
      try {
        root.unmount();
      } catch {
        // Ignore
      }
      if (host.parentNode) {
        host.parentNode.removeChild(host);
      }
    },
  };
}
