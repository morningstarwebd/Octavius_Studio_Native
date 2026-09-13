/**
 * hooks/use-proxy-generator.ts
 *
 * React hook for proxy media generation status and control.
 *
 * Provides:
 *   - Current proxy generation status (available, generating, generated)
 *   - Function to generate proxies for assets
 *   - Function to delete proxies
 *   - Auto-generation of proxies when assets are added
 *
 * Usage:
 *   const { status, generateProxy, deleteProxy, generateAllProxies } = useProxyGenerator();
 */

import { useState, useEffect, useCallback, useRef } from "react";
import {
  getProxyGenerator,
  isWebCodecsSupported,
  type ProxyOptions,
  type ProxyStatus,
  type ProxyGenerationResult,
} from "../render/proxy-generator";
import { opfsStorage } from "../render/preview-cache/opfs-storage";
import { getCurrentTier } from "../render/preview-cache/manager";
import { TIER_CONFIG, type PreviewTier } from "../render/preview-cache/preview-tiers";
import { dbg } from "../utils/debug-logger";

export interface UseProxyGeneratorResult {
  /** Whether WebCodecs proxy generation is available */
  available: boolean;
  /** Current proxy status */
  status: ProxyStatus;
  /** Asset IDs currently being generated */
  generating: Set<string>;
  /** Asset IDs that have proxies generated */
  generated: Set<string>;
  /** Generate a proxy for a single asset */
  generateProxy: (
    assetId: string,
    sourceFile: File,
    intrinsicWidth?: number,
    intrinsicHeight?: number,
  ) => Promise<ProxyGenerationResult>;
  /** Delete a proxy for an asset */
  deleteProxy: (assetId: string) => Promise<void>;
  /** Generate proxies for all video assets */
  generateAllProxies: (
    assets: Array<{
      id: string;
      file: File;
      width?: number;
      height?: number;
    }>,
  ) => Promise<void>;
  /** Check if a proxy exists for an asset */
  proxyExists: (assetId: string) => Promise<boolean>;
  /** Get the proxy URL for an asset */
  getProxyUrl: (assetId: string) => Promise<string | null>;
  /** Total size of all proxies in bytes */
  totalProxySize: number;
}

export function useProxyGenerator(): UseProxyGeneratorResult {
  const [status, setStatus] = useState<ProxyStatus>(() =>
    getProxyGenerator().getStatus()
  );
  const [generating, setGenerating] = useState<Set<string>>(new Set());
  const [generated, setGenerated] = useState<Set<string>>(new Set());
  const [totalProxySize, setTotalProxySize] = useState(0);
  const generatorRef = useRef(getProxyGenerator());

  // Subscribe to status changes.
  useEffect(() => {
    const generator = generatorRef.current;
    const unsubscribe = generator.onStatusChange(() => {
      const newStatus = generator.getStatus();
      setStatus(newStatus);
      setGenerating(new Set(newStatus.generating));
      setGenerated(new Set(newStatus.generated));
    });

    // Initial load of generated proxies.
    loadGeneratedProxies();

    return unsubscribe;
  }, []);

  // Update total proxy size periodically.
  useEffect(() => {
    const interval = setInterval(async () => {
      const size = await opfsStorage.totalBytes("proxy");
      setTotalProxySize(size);
    }, 5000);

    return () => clearInterval(interval);
  }, []);

  const loadGeneratedProxies = async () => {
    const files = await opfsStorage.list("proxy");
    const ids = new Set(
      files.map((f) => f.split("-").slice(0, -1).join("-")) // Extract asset ID from filename
    );
    setGenerated(ids);
  };

  const getProxyOptions = useCallback(
    (
      intrinsicWidth: number,
      intrinsicHeight: number,
      tier: PreviewTier,
    ): ProxyOptions | null => {
      const config = TIER_CONFIG[tier];
      if (!config) return null;

      // Scale down to tier dimensions while maintaining aspect ratio.
      const aspect = intrinsicWidth / intrinsicHeight;
      let width = config.width;
      let height = Math.round(width / aspect);
      if (height > config.height) {
        height = config.height;
        width = Math.round(height * aspect);
      }

      return {
        width,
        height,
        bitrate: config.bitrate,
        keyframeInterval: 1,
        framerate: 30,
      };
    },
    []
  );

  const generateProxy = useCallback(
    async (
      assetId: string,
      sourceFile: File,
      intrinsicWidth = 1920,
      intrinsicHeight = 1080,
    ): Promise<ProxyGenerationResult> => {
      const generator = generatorRef.current;
      const tier = getCurrentTier();
      const options = getProxyOptions(intrinsicWidth, intrinsicHeight, tier);

      if (!options) {
        dbg("proxy", "useProxyGenerator: no options for tier", { tier });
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

      return generator.generateProxy(assetId, sourceFile, options);
    },
    [getProxyOptions]
  );

  const deleteProxy = useCallback(async (assetId: string) => {
    const generator = generatorRef.current;
    const tier = getCurrentTier();
    const config = TIER_CONFIG[tier];
    if (config) {
      await generator.deleteProxy(assetId, config.width, config.height);
    }
    await loadGeneratedProxies();
  }, []);

  const generateAllProxies = useCallback(
    async (
      assets: Array<{
        id: string;
        file: File;
        width?: number;
        height?: number;
      }>,
    ) => {
      const generator = generatorRef.current;
      const tier = getCurrentTier();

      for (const asset of assets) {
        // Skip if already generated or generating.
        if (generated.has(asset.id) || generating.has(asset.id)) {
          continue;
        }

        const options = getProxyOptions(
          asset.width ?? 1920,
          asset.height ?? 1080,
          tier
        );

        if (options) {
          await generator.generateProxy(asset.id, asset.file, options);
        }
      }

      await loadGeneratedProxies();
    },
    [generated, generating, getProxyOptions]
  );

  const proxyExists = useCallback(
    async (assetId: string): Promise<boolean> => {
      const generator = generatorRef.current;
      const tier = getCurrentTier();
      const config = TIER_CONFIG[tier];
      if (!config) return false;
      return generator.proxyExists(assetId, config.width, config.height);
    },
    []
  );

  const getProxyUrl = useCallback(
    async (assetId: string): Promise<string | null> => {
      const generator = generatorRef.current;
      const tier = getCurrentTier();
      const config = TIER_CONFIG[tier];
      if (!config) return null;
      return generator.getProxyUrl(assetId, config.width, config.height);
    },
    []
  );

  return {
    available: status.available,
    status,
    generating,
    generated,
    generateProxy,
    deleteProxy,
    generateAllProxies,
    proxyExists,
    getProxyUrl,
    totalProxySize,
  };
}
