/**
 * native-export-setup-modal.tsx — Modal for enabling native export
 *
 * Pure UI component — emits callbacks, contains no business logic.
 * Shows installation instructions when native runtime is not available.
 * Auto-closes when runtime becomes available.
 *
 * Phase 1 (installersAvailable=false): Shows "Coming Soon" message.
 * Phase 2 (installersAvailable=true): Shows download buttons.
 */

import { useEffect, useRef, useState } from "react";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { DialogDescription, DialogTitle } from "@radix-ui/react-dialog";
import { Zap, RefreshCw, Monitor, ExternalLink } from "lucide-react";
import type { RuntimeState } from "./hooks/use-native-runtime";
import { nativeExportConfig } from "./native-export/config";

// ─── Platform detection ─────────────────────────────────────────────────────

type Platform = "windows" | "macos" | "linux" | "unsupported";

function detectPlatform(): Platform {
  const nav = navigator as Navigator & { userAgentData?: { platform?: string } };
  const platform = (nav.userAgentData?.platform ?? navigator.platform).toLowerCase();

  if (platform.includes("win")) return "windows";
  if (platform.includes("mac")) return "macos";
  if (platform.includes("linux")) return "linux";
  return "unsupported";
}

function getPlatformLabel(p: Platform): string {
  switch (p) {
    case "windows": return "Download for Windows";
    case "macos": return "Download for macOS";
    case "linux": return "Download for Linux";
    default: return "Download Native Export Runtime";
  }
}

// ─── Props ──────────────────────────────────────────────────────────────────

interface NativeExportSetupModalProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  state: RuntimeState;
  onDetect: () => Promise<RuntimeState>;
  onBrowserExport: () => void;
  onReady: () => void;
}

// ─── Component ──────────────────────────────────────────────────────────────

export function NativeExportSetupModal({
  open,
  onOpenChange,
  state,
  onDetect,
  onBrowserExport,
  onReady,
}: NativeExportSetupModalProps) {
  const hasCalledReady = useRef(false);
  const platform = detectPlatform();

  // Auto-close when runtime becomes available
  useEffect(() => {
    if (
      state.connection === "connected" &&
      state.compatibility === "compatible" &&
      open &&
      !hasCalledReady.current
    ) {
      hasCalledReady.current = true;

      // Brief delay so user sees "✓ Native Export Ready"
      const timer = setTimeout(() => {
        onOpenChange(false);
        onReady();
      }, 1200);

      return () => clearTimeout(timer);
    }
  }, [state, open, onOpenChange, onReady]);

  // Reset guard when modal closes
  useEffect(() => {
    if (!open) {
      hasCalledReady.current = false;
    }
  }, [open]);

  const handleDetect = async () => {
    await onDetect();
  };

  const handleDownload = () => {
    const assetName =
      nativeExportConfig.installerAssetNames[platform] ?? null;
    if (assetName) {
      const url = `https://github.com/samm329-ui/AutoCaptionSoftware/releases/latest/download/${assetName}`;
      window.open(url, "_blank", "noopener,noreferrer");
    } else {
      window.open(
        nativeExportConfig.githubReleasesUrl,
        "_blank",
        "noopener,noreferrer",
      );
    }
  };

  // ── Render: checking / connecting ──────────────────────────────────────
  if (state.connection === "idle" || state.connection === "connecting") {
    return (
      <Dialog open={open} onOpenChange={onOpenChange}>
        <DialogContent showCloseButton={false} className="flex flex-col gap-0 bg-background p-0 sm:max-w-[480px]">
          <DialogTitle className="hidden" />
          <DialogDescription className="hidden" />
          <div className="flex h-16 items-center border-b px-4 font-medium">
            Native Export
          </div>
          <div className="flex flex-1 flex-col items-center justify-center gap-4 py-12">
            <RefreshCw className="h-8 w-8 animate-spin text-muted-foreground" />
            <div className="text-sm text-muted-foreground">
              Detecting Native Export Runtime...
            </div>
          </div>
        </DialogContent>
      </Dialog>
    );
  }

  // ── Render: connected + compatible (auto-close in progress) ────────────
  if (state.connection === "connected" && state.compatibility === "compatible") {
    return (
      <Dialog open={open} onOpenChange={onOpenChange}>
        <DialogContent showCloseButton={false} className="flex flex-col gap-0 bg-background p-0 sm:max-w-[480px]">
          <DialogTitle className="hidden" />
          <DialogDescription className="hidden" />
          <div className="flex h-16 items-center border-b px-4 font-medium">
            Native Export
          </div>
          <div className="flex flex-1 flex-col items-center justify-center gap-4 py-12">
            <div className="flex h-12 w-12 items-center justify-center rounded-full bg-green-500/10">
              <Zap className="h-6 w-6 text-green-500" />
            </div>
            <div className="text-sm font-medium">Native Export Ready</div>
            <div className="text-sm text-muted-foreground">
              Preparing export...
            </div>
          </div>
        </DialogContent>
      </Dialog>
    );
  }

  // ── Render: unsupported platform ───────────────────────────────────────
  if (platform === "unsupported") {
    return (
      <Dialog open={open} onOpenChange={onOpenChange}>
        <DialogContent showCloseButton={false} className="flex flex-col gap-0 bg-background p-0 sm:max-w-[480px]">
          <DialogTitle className="hidden" />
          <DialogDescription className="hidden" />
          <div className="flex h-16 items-center border-b px-4 font-medium">
            Native Export
          </div>
          <div className="flex flex-1 flex-col items-center justify-center gap-4 py-12 px-6">
            <div className="flex h-12 w-12 items-center justify-center rounded-full bg-muted">
              <Monitor className="h-6 w-6 text-muted-foreground" />
            </div>
            <div className="text-center">
              <div className="text-sm font-medium">
                Native Export isn&apos;t available on this platform
              </div>
              <div className="mt-1 text-sm text-muted-foreground">
                You can still export using the browser pipeline.
              </div>
            </div>
            <Button variant="outline" onClick={onBrowserExport}>
              Use Browser Export
            </Button>
          </div>
        </DialogContent>
      </Dialog>
    );
  }

  // ── Render: disconnected (main install flow) ───────────────────────────
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent showCloseButton={false} className="flex flex-col gap-0 bg-background p-0 sm:max-w-[480px]">
        <DialogTitle className="hidden" />
        <DialogDescription className="hidden" />
        <div className="flex h-16 items-center border-b px-4 font-medium">
          {nativeExportConfig.installersAvailable
            ? "Enable Native Export"
            : "Native Export"}
        </div>
        <div className="flex flex-1 flex-col gap-5 py-6 px-6">
          <div className="flex items-start gap-3">
            <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-primary/10">
              <Zap className="h-5 w-5 text-primary" />
            </div>
            <div>
              <div className="flex items-center gap-2">
                <div className="text-sm font-medium">
                  {nativeExportConfig.installersAvailable
                    ? "Enable Native Export"
                    : "Native Export"}
                </div>
                {!nativeExportConfig.installersAvailable && (
                  <span className="inline-flex items-center rounded-full bg-primary/10 px-2 py-0.5 text-[10px] font-medium text-primary">
                    Coming Soon
                  </span>
                )}
              </div>
              <div className="mt-1 text-sm text-muted-foreground">
                {nativeExportConfig.installersAvailable ? (
                  <>
                    Uses your computer&apos;s GPU and native media pipeline for
                    significantly faster exports.
                  </>
                ) : (
                  <>
                    Native Export is currently under development.
                    <br />
                    Installers will be available in a future release.
                  </>
                )}
              </div>
            </div>
          </div>

          {nativeExportConfig.installersAvailable && (
            <div className="rounded-lg border bg-muted/30 px-4 py-3">
              <div className="text-xs font-medium text-muted-foreground mb-2">
                How it works:
              </div>
              <ol className="text-sm space-y-1.5 list-decimal list-inside text-muted-foreground">
                <li>Download and run the installer</li>
                <li>Return to the editor — detection is automatic</li>
              </ol>
            </div>
          )}

          {nativeExportConfig.installersAvailable ? (
            <div className="flex flex-col gap-2">
              <Button onClick={handleDownload} className="w-full gap-2">
                <ExternalLink className="h-4 w-4" />
                {getPlatformLabel(platform)}
              </Button>
            </div>
          ) : (
            <div className="text-sm text-muted-foreground">
              You can continue using Browser Export in the meantime.
            </div>
          )}

          {nativeExportConfig.devMode && (
            <div className="rounded-lg border border-dashed bg-muted/20 px-4 py-3">
              <div className="text-xs font-medium text-muted-foreground mb-2 flex items-center gap-1.5">
                <span className="inline-flex items-center rounded-full bg-primary/10 px-1.5 py-0.5 text-[9px] font-medium text-primary">
                  DEV
                </span>
                Local Testing
              </div>
              <div className="text-xs text-muted-foreground space-y-2">
                <div>
                  <div className="mb-1">1. Start the runtime (from native-export-runtime folder):</div>
                  <code className="block rounded bg-background px-2 py-1 text-foreground text-[11px]">
                    cargo run -- --port 9876
                  </code>
                </div>
                <div>
                  <div className="mb-1">2. Detection is automatic — no URL parameters needed!</div>
                </div>
              </div>
            </div>
          )}

          <div className="flex items-center justify-between border-t pt-4">
            <button
              onClick={handleDetect}
              className="text-xs text-muted-foreground hover:text-foreground transition-colors"
            >
              Detect Again
            </button>
            <Button variant="ghost" size="sm" onClick={onBrowserExport}>
              Use Browser Export
            </Button>
          </div>
        </div>
      </DialogContent>
    </Dialog>
  );
}
