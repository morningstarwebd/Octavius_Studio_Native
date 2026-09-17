/**
 * native-export/config.ts — Native export feature configuration
 *
 * Controls rollout stages:
 *   enabled=false          → No native UI at all, browser export only
 *   enabled=true, installersAvailable=false  → Phase 1: detection active, "Coming Soon" modal
 *   enabled=true, installersAvailable=true   → Phase 2+: download buttons, full installer flow
 *
 * To enable installer downloads: change installersAvailable to true
 * and update installerAssetNames to match your release file names.
 */

export const nativeExportConfig = {
  /** Master switch. Set to false to hide all native export UI. */
  enabled: true,

  /** Whether installer downloads are available. Flip to true when first release is published. */
  installersAvailable: false,

  /** Developer mode. Show local testing instructions alongside installer flow. */
  devMode: true,

  /** Minimum protocol version this editor supports. */
  minimumProtocolVersion: "1.0",

  /** GitHub releases URL (fallback for unsupported platforms). */
  githubReleasesUrl:
    "https://github.com/samm329-ui/AutoCaptionSoftware/releases/latest",

  /** Installer asset names per platform (used when installersAvailable=true). */
  installerAssetNames: {
    windows: "native-export-runtime-windows-x64.exe",
    macos: "native-export-runtime-macos.pkg",
    linux: "native-export-runtime-linux-amd64.deb",
  } as Record<string, string>,
};
